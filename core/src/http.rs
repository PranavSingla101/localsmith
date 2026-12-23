//! A small HTTP/1.1 client for this Mac only: an engine's private socket, or a port on 127.0.0.1.
//! There is no way to name another host, no proxy, and a redirect is an error, never followed
//! (GUARDRAILS section 14). One request per connection. A `Stopper` closes the connection from
//! another thread, which is how Stop ends a reply.

use crate::engine::Stop;
use serde_json::Value;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, Shutdown, TcpStream, ToSocketAddrs};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const MAX_HEAD: usize = 64 << 10;
/// The most a whole answer may be, such as Ollama's model details with their template.
pub const MAX_BODY: u64 = 16 << 20;

#[derive(Debug, Clone, PartialEq)]
pub enum Addr {
    /// A private socket file.
    Socket(PathBuf),
    /// A port on 127.0.0.1.
    Local(u16),
}

/// A connection, over a socket file or TCP.
trait Conn: Read + Write + Send {
    /// How long a read or write may wait before it fails.
    fn wait(&self, t: Duration) -> io::Result<()>;
    fn copy(&self) -> io::Result<Stream>;
    fn close(&self);
}

macro_rules! conn {
    ($($t:ty),+) => {$(
        impl Conn for $t {
            fn wait(&self, t: Duration) -> io::Result<()> {
                self.set_read_timeout(Some(t)).and(self.set_write_timeout(Some(t)))
            }
            fn copy(&self) -> io::Result<Stream> {
                Ok(Box::new(self.try_clone()?))
            }
            fn close(&self) {
                let _ = self.shutdown(Shutdown::Both);
            }
        }
    )+};
}
conn!(UnixStream, TcpStream);

type Stream = Box<dyn Conn>;

fn open(addr: &Addr, timeout: Duration) -> io::Result<Stream> {
    let s: Stream = match addr {
        Addr::Socket(p) => Box::new(UnixStream::connect(p)?),
        Addr::Local(port) => Box::new(TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, *port).into(), timeout)?),
    };
    s.wait(timeout)?;
    Ok(s)
}

/// An answer's body, ready to read, and the way to close it from elsewhere.
pub type Answer = Result<(Body, Stopper), String>;

/// Closes a connection from another thread: a read waiting on it returns at once.
pub struct Stopper(Stream);

impl Stopper {
    pub fn stop(&self) {
        self.0.close();
    }
}

enum Framing {
    Length(u64),
    Chunked { left: u64, done: bool },
    UntilClose,
}

/// An answer's body, with chunks already joined. Read it whole with `json`, or line by line.
pub struct Body {
    r: BufReader<Stream>,
    framing: Framing,
}

/// A streamed answer, one line at a time, each at most `MAX_LINE`.
pub struct Lines(BufReader<Body>);

pub const MAX_LINE: u64 = 1 << 20;

impl Lines {
    /// The next line without its end, or None at the end of the answer.
    pub fn next(&mut self) -> Result<Option<String>, String> {
        let mut line = Vec::new();
        let n = self.0.by_ref().take(MAX_LINE).read_until(b'\n', &mut line).map_err(broke)?;
        if n == 0 {
            return Ok(None);
        }
        if line.last() != Some(&b'\n') && n as u64 == MAX_LINE {
            return Err("a reply line is over 1 MB".into());
        }
        Ok(Some(String::from_utf8_lossy(&line).trim_end().to_string()))
    }

    /// The silence allowed from now on, such as 60 seconds mid-reply.
    pub fn wait(&self, t: Duration) {
        let _ = self.0.get_ref().r.get_ref().wait(t);
    }
}

/// A read error in words: a timeout is the engine going quiet, not a broken pipe.
fn broke(e: io::Error) -> String {
    match e.kind() {
        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut => {
            "the engine stopped answering: no words mid-reply for longer than the whole reply should take".into()
        }
        _ => format!("the reply broke: {e}"),
    }
}

impl Body {
    pub fn lines(self) -> Lines {
        Lines(BufReader::new(self))
    }

    pub fn json(self) -> Result<Value, String> {
        let mut all = Vec::new();
        self.take(MAX_BODY + 1).read_to_end(&mut all).map_err(|e| format!("the answer broke: {e}"))?;
        if all.len() as u64 > MAX_BODY {
            return Err("the answer is too big".into());
        }
        serde_json::from_slice(&all).map_err(|e| format!("the answer isn't JSON: {e}"))
    }
}

impl Read for Body {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let left = match &mut self.framing {
            Framing::UntilClose => return self.r.read(out),
            Framing::Length(left) => left,
            Framing::Chunked { done: true, .. } => return Ok(0),
            Framing::Chunked { left, done } => {
                if *left == 0 {
                    *left = chunk_size(&mut self.r)?;
                    if *left == 0 {
                        *done = true;
                        return Ok(0);
                    }
                }
                left
            }
        };
        if *left == 0 {
            return Ok(0);
        }
        let n = (*left).min(out.len() as u64) as usize;
        let got = self.r.read(&mut out[..n])?;
        if got == 0 {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "the answer ended early"));
        }
        *left -= got as u64;
        Ok(got)
    }
}

/// Reads the line before a chunk (after the last chunk's line end), and the trailer after the last.
fn chunk_size(r: &mut BufReader<Stream>) -> io::Result<u64> {
    let bad = |what: &str| io::Error::new(io::ErrorKind::InvalidData, format!("bad chunk: {what}"));
    let mut line = head_line(r)?;
    if line.is_empty() {
        line = head_line(r)?; // the line end after the previous chunk
    }
    let hex = line.split(';').next().unwrap_or("").trim();
    let size = u64::from_str_radix(hex, 16).map_err(|_| bad(hex))?;
    if size == 0 {
        while !head_line(r)?.is_empty() {} // trailer
    }
    Ok(size)
}

fn head_line(r: &mut BufReader<Stream>) -> io::Result<String> {
    let mut line = Vec::new();
    r.by_ref().take(MAX_HEAD as u64).read_until(b'\n', &mut line)?;
    if line.last() != Some(&b'\n') {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "header line too long or cut"));
    }
    Ok(String::from_utf8_lossy(&line).trim_end().to_string())
}

/// Sends one request and reads the answer's head. Anything but 200 is an error, so a redirect
/// is never followed. `key` is sent as a bearer token. `t` is how long it may wait.
pub fn request(addr: &Addr, path: &str, key: Option<&str>, body: Option<&Value>, t: Duration) -> Answer {
    let key = key.map(|k| format!("Authorization: Bearer {k}\r\n")).unwrap_or_default();
    let method = if body.is_some() { "POST" } else { "GET" };
    exchange(addr, (method, path), &key, body, (t, None)).map(|(_, body, stopper)| (body, stopper))
}

/// What the head said, apart from how long the body is.
struct Head {
    status: u16,
    /// neo's id for this connection's session.
    session: Option<String>,
    /// The body is a stream of events, not one JSON value.
    events: bool,
}

/// One request and its answer. `extra` is whole header lines. Only 200 and 202 pass. `stop`, if
/// given, can end it while it waits.
fn exchange(
    addr: &Addr,
    (method, path): (&str, &str),
    extra: &str,
    body: Option<&Value>,
    (t, stop): (Duration, Option<&Stop>),
) -> Result<(Head, Body, Stopper), String> {
    let fail = |e: io::Error| format!("{path}: {e}");
    let mut s = open(addr, t).map_err(fail)?;
    let stopper = Stopper(s.copy().map_err(fail)?);
    if let Some(stop) = stop {
        stop.watch(Stopper(s.copy().map_err(fail)?)); // Stop needn't wait for a slow page
    }
    let data = body.map(|b| b.to_string()).unwrap_or_default();
    let mut head = format!("{method} {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n{extra}");
    if body.is_some() {
        head += &format!("Content-Type: application/json\r\nContent-Length: {}\r\n", data.len());
    }
    s.write_all(format!("{head}\r\n{data}").as_bytes()).map_err(fail)?;
    let mut r = BufReader::new(s);
    let (head, framing) = read_head(&mut r).map_err(fail)?;
    let (status, mut body) = (head.status, Body { r, framing });
    if (300..400).contains(&status) {
        return Err(format!("{path}: redirect refused ({status})"));
    }
    if status != 200 && status != 202 {
        let mut why = Vec::new();
        let _ = body.by_ref().take(300).read_to_end(&mut why);
        return Err(format!("{path}: {status} {}", String::from_utf8_lossy(&why).trim()));
    }
    Ok((head, body, stopper))
}

fn read_head(r: &mut BufReader<Stream>) -> io::Result<(Head, Framing)> {
    let bad = |what: String| io::Error::new(io::ErrorKind::InvalidData, what);
    let first = head_line(r)?;
    let status = match first.split(' ').collect::<Vec<_>>()[..] {
        [v, code, ..] if v.starts_with("HTTP/1.") => code.parse().map_err(|_| bad(first.clone()))?,
        _ => return Err(bad(format!("not HTTP: {first:.80}"))),
    };
    let mut head = Head { status, session: None, events: false };
    let (mut framing, mut size) = (Framing::UntilClose, first.len());
    loop {
        let line = head_line(r)?;
        size += line.len() + 2;
        if size > MAX_HEAD {
            return Err(bad("the head is too big".into()));
        }
        if line.is_empty() {
            return Ok((head, framing));
        }
        let (name, value) = line.split_once(':').ok_or_else(|| bad(format!("bad header: {line:.80}")))?;
        let value = value.trim();
        match name.trim().to_ascii_lowercase().as_str() {
            "transfer-encoding" if value.eq_ignore_ascii_case("chunked") => {
                framing = Framing::Chunked { left: 0, done: false }
            }
            "content-length" if !matches!(framing, Framing::Chunked { .. }) => {
                framing = Framing::Length(value.parse().map_err(|_| bad(format!("bad length: {value:.40}")))?)
            }
            "content-type" => head.events = value.starts_with("text/event-stream"),
            // It goes back in a header, so nothing that could start another one.
            "mcp-session-id" if (1..=200).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_graphic()) => {
                head.session = Some(value.into());
            }
            _ => {}
        }
    }
}

/// A request whose whole answer is JSON.
pub fn json(addr: &Addr, path: &str, key: Option<&str>, body: Option<&Value>, t: Duration) -> Result<Value, String> {
    request(addr, path, key, body, t)?.0.json()
}

/// One message to neo (MCP over HTTP), and its reply: the one whose `id` is ours, as JSON or
/// among events. A message with no `id` gets none, and no message at all ends the session.
pub fn mcp(
    addr: &Addr,
    path: &str,
    session: Option<&str>,
    body: Option<&Value>,
    (t, stop): (Duration, Option<&Stop>),
) -> Result<(Option<String>, Option<Value>), String> {
    let mut extra = "Accept: application/json, text/event-stream\r\n".to_string();
    if let Some(s) = session {
        extra += &format!("Mcp-Session-Id: {s}\r\n");
    }
    let method = if body.is_some() { "POST" } else { "DELETE" };
    let (head, answer, _) = exchange(addr, (method, path), &extra, body, (t, stop))?;
    let Some(id) = body.and_then(|b| b.get("id")) else { return Ok((head.session, None)) };
    let ours = |v: &Value| v.get("id") == Some(id);
    if !head.events {
        return Ok((head.session, Some(answer.json()?).filter(ours)));
    }
    let (mut lines, mut data, mut size, until) = (answer.lines(), String::new(), 0, Instant::now() + t);
    while let Some(line) = lines.next()? {
        size += line.len() as u64;
        if size > MAX_BODY || Instant::now() > until {
            return Err(format!("{path}: the answer is too big or too slow"));
        }
        match line.strip_prefix("data:") {
            Some(d) => data += d.trim_start(),
            None if line.is_empty() => {
                if let Some(v) = serde_json::from_str(&data).ok().filter(ours) {
                    return Ok((head.session, Some(v)));
                }
                data.clear();
            }
            None => {} // an event's id, name or retry time
        }
    }
    Ok((head.session, None))
}

/// How a port on this Mac treats the network, worst last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reach {
    /// Only this Mac can connect.
    Closed,
    /// It takes connections from the network, but drops them without answering.
    Listens,
    /// It answers them.
    Answers,
}

/// Tries `port` on each of this Mac's own network addresses, as another device would.
pub fn reach(port: u16) -> Reach {
    let own = crate::mac::addresses();
    own.iter().filter_map(|a| on_network(a)).map(|ip| reach_at(ip, port)).max().unwrap_or(Reach::Closed)
}

/// An address other devices can use: not `127.0.0.1` and the like, nor an IPv6 one that only
/// works with the name of its cable or Wi-Fi.
fn on_network(bytes: &[u8]) -> Option<IpAddr> {
    let ip = match bytes.len() {
        4 => IpAddr::from(<[u8; 4]>::try_from(bytes).ok()?),
        _ => IpAddr::from(<[u8; 16]>::try_from(bytes).ok()?),
    };
    let local = matches!(ip, IpAddr::V6(v6) if v6.is_unicast_link_local());
    (!ip.is_loopback() && !local).then_some(ip)
}

fn reach_at(ip: IpAddr, port: u16) -> Reach {
    let t = Duration::from_millis(500);
    let Ok(mut s) = TcpStream::connect_timeout(&(ip, port).into(), t) else { return Reach::Closed };
    let ask = b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n";
    let said = s.set_read_timeout(Some(t)).and_then(|_| s.write_all(ask)).and_then(|_| s.read(&mut [0; 1]));
    if said.is_ok_and(|n| n > 0) { Reach::Answers } else { Reach::Listens }
}

/// Last parts of names that stay on this Mac, a home or an office, never a public site.
const OWN_NAMES: [&str; 12] = [
    "localhost", "local", "localdomain", "internal", "intranet", "lan", "home", "corp", "private", "arpa", "test",
    "invalid",
];
const PRIVATE: &str = "it's on this Mac or a private network";

/// A web address's site name, in one plain form, if it may be opened (GUARDRAILS section 13):
/// never this Mac or a private network, however it's written. Looks nothing up.
pub fn public_host(host: &str) -> Result<String, String> {
    if let Some(six) = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
        let ip: Ipv6Addr = six.parse().map_err(|_| "its number address isn't valid")?;
        return if public(ip.into()) { Ok(format!("[{ip}]")) } else { Err(PRIVATE.into()) };
    }
    let host = host.strip_suffix('.').unwrap_or(host).to_ascii_lowercase();
    let labels: Vec<&str> = host.split('.').collect();
    let plain =
        |l: &&str| (1..=63).contains(&l.len()) && l.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b));
    if host.len() > 253 || !labels.iter().all(plain) {
        return Err("its site name isn't valid".into());
    }
    let last = labels.last().copied().unwrap_or_default();
    // Browsers read 2130706433, 0x7f.1 and 127.1 as 127.0.0.1, so only the usual four numbers pass.
    if last.bytes().all(|b| b.is_ascii_digit()) || last.starts_with("0x") {
        let ip: Ipv4Addr = host.parse().map_err(|_| "its number address is written in an unusual way")?;
        return if public(ip.into()) { Ok(host) } else { Err(PRIVATE.into()) };
    }
    if labels.len() == 1 || OWN_NAMES.contains(&last) { Err(PRIVATE.into()) } else { Ok(host) }
}

/// An address on the open internet, not one kept for this Mac, private networks or special uses.
fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => !matches!(
            v4.octets(),
            [0 | 10 | 127 | 224..=255, ..]
                | [100, 64..=127, ..]
                | [169, 254, ..]
                | [172, 16..=31, ..]
                | [192, 168, ..]
                | [192, 0, 0 | 2, _]
                | [198, 18 | 19, ..]
                | [198, 51, 100, _]
                | [203, 0, 113, _]
        ),
        IpAddr::V6(v6) => match v6.segments() {
            // IPv6-only networks reach IPv4 sites through this prefix: judge the address inside.
            [0x64, 0xff9b, 0, 0, 0, 0, a, b] => public(Ipv4Addr::from(u32::from(a) << 16 | u32::from(b)).into()),
            // Tunnels (2002, 2001:0) can hide a private address; 2001:db8 is for examples.
            [0x2002, ..] | [0x2001, 0 | 0xdb8, ..] => false,
            [first, ..] => first & 0xe000 == 0x2000,
        },
    }
}

/// Looks a site's name up, as the browser is about to, and refuses one that leads to this Mac or
/// a private network. The browser looks it up again itself, so a name that changes its answer in
/// between gets past this.
pub fn leads_public(host: &str) -> Result<(), String> {
    let (tell, told) = std::sync::mpsc::channel();
    let name = host.trim_matches(['[', ']']).to_string();
    std::thread::spawn(move || {
        let found = (name.as_str(), 443).to_socket_addrs().map(|a| a.map(|a| a.ip()).collect::<Vec<_>>());
        let _ = tell.send(found);
    });
    match told.recv_timeout(Duration::from_secs(5)) {
        Ok(Ok(ips)) if !ips.is_empty() && ips.iter().all(|ip| public(*ip)) => Ok(()),
        Ok(Ok(ips)) if !ips.is_empty() => Err(PRIVATE.into()),
        _ => Err("its site can't be found".into()),
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use serde_json::json;
    use std::net::TcpListener;
    use std::os::unix::net::UnixListener;
    use std::thread;
    use std::time::Instant;

    /// A one-shot server on 127.0.0.1: returns its port, and the request it got through `seen`.
    pub fn serve(answer: Vec<u8>) -> (u16, thread::JoinHandle<String>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let t = thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let got = read_request(&mut s);
            let _ = s.write_all(&answer);
            got
        });
        (port, t)
    }

    /// A server on 127.0.0.1 for other files' tests: `answer` gets each request's path and JSON
    /// body, and writes the whole answer.
    pub fn listen(answer: impl Fn(&str, &Value, &mut dyn Write) + Send + Sync + 'static) -> Addr {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = Addr::Local(l.local_addr().unwrap().port());
        let answer = std::sync::Arc::new(answer);
        thread::spawn(move || {
            for mut c in l.incoming().flatten() {
                let answer = answer.clone();
                thread::spawn(move || {
                    let req = read_request(&mut c);
                    let path = req.split(' ').nth(1).unwrap_or("").to_string();
                    let body = req.split_once("\r\n\r\n").and_then(|(_, b)| serde_json::from_str(b).ok());
                    answer(&path, &body.unwrap_or(Value::Null), &mut c);
                });
            }
        });
        addr
    }

    /// A port nothing listens on.
    pub fn closed_port() -> u16 {
        TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
    }

    pub fn read_request(s: &mut impl Read) -> String {
        let mut got = Vec::new();
        let mut b = [0; 4096];
        while let Ok(n) = s.read(&mut b) {
            got.extend_from_slice(&b[..n]);
            let text = String::from_utf8_lossy(&got);
            if let Some((head, rest)) = text.split_once("\r\n\r\n") {
                let len =
                    head.lines().find_map(|l| l.strip_prefix("Content-Length: ")).map_or(0, |v| v.parse().unwrap());
                if rest.len() >= len {
                    break;
                }
            }
            if n == 0 {
                break;
            }
        }
        String::from_utf8_lossy(&got).into_owned()
    }

    const T: Duration = Duration::from_secs(5);

    #[test]
    fn reads_a_sized_answer_and_sends_the_key_and_body() {
        let (port, t) = serve(b"HTTP/1.1 200 OK\r\nContent-Length: 11\r\n\r\n{\"a\": true}extra".to_vec());
        let got = json(&Addr::Local(port), "/x", Some("k3y"), Some(&json!({"b": 1})), T).unwrap();
        assert_eq!(got, json!({"a": true}));
        let req = t.join().unwrap();
        assert!(req.starts_with("POST /x HTTP/1.1\r\n"), "{req}");
        assert!(req.contains("Authorization: Bearer k3y\r\n") && req.ends_with("\r\n\r\n{\"b\":1}"), "{req}");
    }

    #[test]
    fn a_silent_engine_is_named_not_os_error_35() {
        let quiet = broke(io::Error::from_raw_os_error(35));
        assert!(quiet.starts_with("the engine stopped answering"), "{quiet}");
        assert!(broke(io::ErrorKind::TimedOut.into()).starts_with("the engine stopped answering"));
        assert!(broke(io::ErrorKind::ConnectionReset.into()).starts_with("the reply broke"));
    }

    #[test]
    fn joins_chunks_even_when_lines_cross_them() {
        let answer = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n6;x=y\r\none\ntw\r\n7\r\no\nthree\r\n0\r\nTrailer: z\r\n\r\n";
        let (port, _t) = serve(answer.to_vec());
        let (body, _) = request(&Addr::Local(port), "/s", None, None, T).unwrap();
        let lines: Vec<String> = BufReader::new(body).lines().map(Result::unwrap).collect();
        assert_eq!(lines, ["one", "two", "three"]);
    }

    #[test]
    fn a_redirect_is_refused_not_followed() {
        for code in [301, 302, 307, 308] {
            let a = format!("HTTP/1.1 {code} Moved\r\nLocation: http://example.com/\r\nContent-Length: 0\r\n\r\n");
            let (port, _t) = serve(a.into_bytes());
            let e = json(&Addr::Local(port), "/api/tags", None, None, T).unwrap_err();
            assert_eq!(e, format!("/api/tags: redirect refused ({code})"));
        }
    }

    #[test]
    fn other_statuses_and_broken_answers_are_errors() {
        let (port, _t) = serve(b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 12\r\n\r\nInvalid key.".to_vec());
        assert_eq!(json(&Addr::Local(port), "/v", None, None, T).unwrap_err(), "/v: 401 Invalid key.");
        let (port, _t) = serve(b"SSH-2.0-OpenSSH\r\n\r\n".to_vec());
        assert!(json(&Addr::Local(port), "/v", None, None, T).unwrap_err().contains("not HTTP"));
        let (port, _t) = serve(b"HTTP/1.1 200 OK\r\nContent-Length: 50\r\n\r\n{\"cut".to_vec());
        assert!(json(&Addr::Local(port), "/v", None, None, T).unwrap_err().contains("ended early"));
        let mut big = b"HTTP/1.1 200 OK\r\n".to_vec();
        big.extend(b"X: y\r\n".repeat(12_000));
        let (port, _t) = serve(big);
        let e = json(&Addr::Local(port), "/v", None, None, T).unwrap_err();
        assert!(e.contains("too big"), "{e}");
    }

    #[test]
    fn nothing_listening_is_a_quick_error() {
        assert!(json(&Addr::Local(closed_port()), "/v", None, None, T).is_err());
    }

    #[test]
    fn works_over_a_private_socket_and_stop_ends_a_waiting_read() {
        let dir = std::env::temp_dir().join(format!("lsm-http-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let sock = dir.join("e.sock");
        let _ = std::fs::remove_file(&sock);
        let l = UnixListener::bind(&sock).unwrap();
        let t = thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            read_request(&mut s);
            s.write_all(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n6\r\nfirst\n\r\n").unwrap();
            let mut rest = [0; 1];
            let _ = s.read(&mut rest); // holds the connection open until the client closes it
        });
        let (body, stopper) = request(&Addr::Socket(sock), "/stream", None, None, T).unwrap();
        let mut lines = BufReader::new(body).lines();
        assert_eq!(lines.next().unwrap().unwrap(), "first");
        let started = Instant::now();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(100));
            stopper.stop();
        });
        assert!(!matches!(lines.next(), Some(Ok(_))), "nothing more after Stop");
        assert!(started.elapsed() < Duration::from_secs(1), "{:?}", started.elapsed());
        t.join().unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    const EVENTS: &str = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n";

    #[test]
    fn neos_reply_is_picked_out_of_its_events_and_the_session_goes_back() {
        let events = "data: \nid: 0/1\nretry: 3000\n\ndata: {\"id\":6,\"result\":\"other\"}\n\n\
                      : a comment\ndata: {\"id\":7,\ndata: \"result\":\"ours\"}\n\ndata: {\"id\":7}\n\n";
        let (port, t) = serve(format!("{EVENTS}Mcp-Session-Id: s-1\r\n\r\n{events}").into_bytes());
        let ask = json!({"id": 7, "method": "x"});
        let (session, reply) = mcp(&Addr::Local(port), "/mcp", Some("s-0"), Some(&ask), (T, None)).unwrap();
        assert_eq!((session.as_deref(), reply), (Some("s-1"), Some(json!({"id": 7, "result": "ours"}))));
        let req = t.join().unwrap();
        assert!(req.starts_with("POST /mcp ") && req.contains("\r\nMcp-Session-Id: s-0\r\n"), "{req}");
        assert!(req.contains("\r\nAccept: application/json, text/event-stream\r\n"), "{req}");
    }

    #[test]
    fn neos_other_answers_plain_json_none_and_the_end() {
        let one = |answer: &str, body: Option<Value>| {
            let (port, t) = serve(answer.as_bytes().to_vec());
            let got = mcp(&Addr::Local(port), "/mcp", Some("s"), body.as_ref(), (T, None));
            (got, t.join().unwrap())
        };
        let ask = Some(json!({"id": 1}));
        let json_answer = |id| format!("HTTP/1.1 200 OK\r\n\r\n{{\"id\":{id},\"result\":2}}");
        assert_eq!(one(&json_answer(1), ask.clone()).0.unwrap().1, Some(json!({"id": 1, "result": 2})));
        assert_eq!(one(&json_answer(3), ask.clone()).0.unwrap().1, None, "a reply to something else");
        assert_eq!(one(&format!("{EVENTS}\r\ndata: {{\"id\":3}}\n\n"), ask.clone()).0.unwrap().1, None);
        let accepted = "HTTP/1.1 202 Accepted\r\nContent-Length: 0\r\n\r\n";
        assert_eq!(one(accepted, Some(json!({"method": "n"}))).0.unwrap(), (None, None), "a note gets no reply");
        let (end, req) = one(accepted, None);
        assert!(end.is_ok() && req.starts_with("DELETE /mcp "), "{req}");
        let moved = "HTTP/1.1 307 Moved\r\nLocation: http://example.com/\r\n\r\n";
        assert!(one(moved, ask.clone()).0.unwrap_err().contains("redirect refused"));
        let long = format!("HTTP/1.1 200 OK\r\nMcp-Session-Id: {}\r\n\r\n{{\"id\":1}}", "a".repeat(201));
        assert_eq!(one(&long, ask.clone()).0.unwrap().0, None);
        let split = "HTTP/1.1 200 OK\r\nMcp-Session-Id: a\rX: y\r\n\r\n{\"id\":1}";
        assert_eq!(one(split, ask).0.unwrap().0, None, "an id that could add a header");
    }

    #[test]
    fn neo_dripping_events_forever_is_given_up_on() {
        let addr = listen(|_, _, out| {
            let _ = out.write_all(format!("{EVENTS}\r\n").as_bytes());
            while out.write_all(b": still here\n").is_ok() {
                thread::sleep(Duration::from_millis(20));
            }
        });
        let started = Instant::now();
        let e = mcp(&addr, "/mcp", None, Some(&json!({"id": 1})), (Duration::from_millis(300), None)).unwrap_err();
        assert!(e.contains("too big or too slow") && started.elapsed() < Duration::from_secs(3), "{e}");
    }

    #[test]
    fn attack_h_a_port_the_network_can_reach_is_told_from_one_it_cant() {
        let here = Ipv4Addr::LOCALHOST.into();
        let (port, _t) = serve(b"HTTP/1.1 406 No\r\n\r\n".to_vec());
        assert_eq!(reach(port), Reach::Closed, "open on this Mac only");
        assert_eq!(reach_at(here, port), Reach::Answers, "even with an error");
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let t = thread::spawn(move || drop(l.accept()));
        assert_eq!(reach_at(here, port), Reach::Listens, "taken, then dropped");
        t.join().unwrap();
        assert_eq!(reach_at(here, closed_port()), Reach::Closed);
        let used = |ip: &str| match ip.parse::<IpAddr>().unwrap() {
            IpAddr::V4(a) => on_network(&a.octets()).is_some(),
            IpAddr::V6(a) => on_network(&a.octets()).is_some(),
        };
        assert!(["192.168.1.4", "10.8.0.2", "2001:db8::4"].into_iter().all(used), "Wi-Fi, a VPN, IPv6");
        assert!(!["127.0.0.1", "::1", "fe80::4"].into_iter().any(used));
        assert!(Reach::Answers > Reach::Listens && Reach::Listens > Reach::Closed, "the worst address counts");
    }

    #[test]
    fn attack_h_this_mac_and_private_networks_are_refused_however_written() {
        let private = "localhost LOCALHOST localhost. a.localhost printer router.local nas.lan x.home.arpa db.internal \
            app.test 127.0.0.1 127.8.9.1 127.0.0.1. 0.0.0.0 10.0.0.1 172.16.0.1 172.31.255.1 192.168.1.1 169.254.169.254 \
            100.64.0.1 198.18.0.1 224.0.0.1 255.255.255.255 [::1] [::] [::ffff:127.0.0.1] [::ffff:8.8.8.8] [::127.0.0.1] \
            [fe80::1] [fc00::1] [fd12::1] [ff02::1] [2002:7f00:1::] [2001:0:1::1] [64:ff9b::7f00:1] [64:ff9b::a00:1]";
        for h in private.split_whitespace() {
            assert_eq!(public_host(h).unwrap_err(), PRIVATE, "{h}");
        }
        let odd = "2130706433 0x7f000001 0x7f.0.0.1 127.1 0177.0.0.1 127.0.0.01 1.2.3.4.5 8.8.8.999 a.0x1 a..b .com a%2eb \
            [::1 [::1%lo0] [1.2.3.4] a,b.com";
        for h in odd.split_whitespace().chain(["", ".", "a b.com", "\u{430}pple.com"]) {
            assert!(public_host(h).is_err(), "{h}");
        }
        let fine = "Example.COM. a-b.example.com xn--pple-43d.com 8.8.8.8 172.32.0.1 100.128.0.1 [2606:4700::1111] [64:ff9b::808:808]";
        let got: Vec<String> = fine.split_whitespace().map(|h| public_host(h).unwrap()).collect();
        assert_eq!((got[0].as_str(), got[5].as_str()), ("example.com", "100.128.0.1"));
    }

    #[test]
    fn attack_h_a_name_that_leads_to_this_mac_is_refused() {
        assert_eq!(leads_public("localhost").unwrap_err(), PRIVATE); // known without a network
        assert_eq!(leads_public("[::1]").unwrap_err(), PRIVATE);
        leads_public("8.8.8.8").unwrap();
        assert!(leads_public("no-such-site.invalid").unwrap_err().contains("can't be found"));
    }
}
