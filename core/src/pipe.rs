//! Messages with the app: read an ask, answer it, one line each way. Sending wakes the worker
//! (`task.rs`); Stop goes straight to the reply, without waiting for it. The side thread tells the
//! app about memory every 2 s, for the RAM card (F4), and unloads an idle model.

use crate::db::Db;
use crate::llama;
use crate::mac;
use crate::models::Slot;
use crate::proto::{self, Answer, Ask, Event, MAX_LINE, Problem, Refusal, Reply, Request};
use crate::task::{self, Shared};
use std::io::{self, BufRead, Write};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, MutexGuard, mpsc};
use std::time::{Duration, Instant};

/// The way to the app, shared by the threads. Each line is written whole.
pub type Out = Arc<Mutex<dyn Write + Send>>;

fn send(out: &Out, line: &str) -> io::Result<()> {
    let mut o = out.lock().unwrap_or_else(|e| e.into_inner());
    writeln!(o, "{line}")?;
    o.flush()
}

pub fn say(out: &Out, e: Event) {
    let _ = proto::line(&e).map(|l| send(out, &l));
}

fn lock(slot: &Mutex<Slot>) -> MutexGuard<'_, Slot> {
    slot.lock().unwrap_or_else(|e| e.into_inner())
}

/// Reads asks until the app closes the pipe, or asks to delete everything. Then stops the
/// worker and unloads the model Localsmith loaded, and only that one.
pub fn serve<R: BufRead>(db: &Db, dir: &Path, input: &mut R, out: &Out) -> io::Result<()> {
    let shared = Arc::new(Shared::default());
    let (quit, side) = (mpsc::channel::<()>(), (shared.clone(), out.clone()));
    let side = std::thread::spawn(move || {
        let mut last = (0, None);
        loop {
            side_tick(&side.0, &side.1, &mut last);
            if quit.1.recv_timeout(Duration::from_secs(2)) != Err(mpsc::RecvTimeoutError::Timeout) {
                break;
            }
        }
    });
    let (work, worker) = (db.another().map_err(io::Error::other)?, (shared.clone(), out.clone()));
    let worker = std::thread::spawn(move || task::worker(&work, &worker.0, &worker.1));
    shared.poke(); // nothing is queued after a restart, but look once
    let result = read_asks(db, dir, input, out, &shared);
    shared.halt();
    let _ = worker.join();
    drop(quit.0);
    let _ = side.join();
    let _ = lock(&shared.slot).unload(&mut |e| say(out, e));
    result
}

/// Unloads an idle model, then, unless the window is hidden, tells the app about memory.
/// `last` is the engine's last reading (kept while it is busy) and the swap before.
fn side_tick(sh: &Shared, out: &Out, last: &mut (u64, Option<u64>)) {
    let hidden = sh.hidden.load(Ordering::Relaxed);
    if let Ok(mut s) = sh.slot.try_lock() {
        s.unload_if_idle(Instant::now(), &mut |e| say(out, e)); // busy means in use: skipped
        if !hidden {
            last.0 = s.memory();
        }
    }
    if let Some(m) = mac::memory().filter(|_| !hidden) {
        say(out, memory_event(&m, last.0, last.1));
        last.1 = Some(m.swap_used);
    }
}

/// The RAM card's numbers. Swap counts as growing when it rose since the last reading.
fn memory_event(m: &mac::Memory, engine: u64, last_swap: Option<u64>) -> Event {
    let swap_growing = last_swap.is_some_and(|s| m.swap_used > s);
    Event::Memory { pressure: m.pressure, free: m.can_free, swap: m.swap_used, engine, swap_growing }
}

fn read_asks<R: BufRead>(db: &Db, dir: &Path, input: &mut R, out: &Out, sh: &Shared) -> io::Result<()> {
    loop {
        let reply = match read_line(input)? {
            Line::End => return Ok(()),
            Line::TooBig => refused(None, "too_big", "line over 1 MB"),
            Line::Whole(l) => match proto::decode(&l) {
                Err(f) => proto::refusal_line(&f),
                Ok(Request { id, ask: Ask::DataDelete(_) }) => {
                    sh.halt();
                    lock(&sh.slot).unload(&mut |e| say(out, e)).map_err(io::Error::other)?;
                    return send(out, &answer(id, crate::delete_everything(dir).map(|_| Reply::Done {})));
                }
                Ok(Request { id, ask: Ask::ModelUnload(_) }) if sh.running().is_some() => {
                    answer(id, Err("a reply is running; stop it first".into()))
                }
                Ok(Request { id, ask: Ask::ModelUnload(_) }) => {
                    answer(id, lock(&sh.slot).unload(&mut |e| say(out, e)).map(|_| Reply::Done {}))
                }
                Ok(Request { id, ask: Ask::ModelList(_) }) => {
                    let loaded = match sh.slot.try_lock() {
                        Ok(s) => s.loaded().map(String::from),
                        Err(_) => sh.running().map(|r| r.1), // busy with a reply: its model
                    };
                    answer(id, task::model_list(db, loaded.as_deref()).map(|models| Reply::Models { models }))
                }
                Ok(req) => answer(req.id, handle(db, req.ask, sh)),
            },
        };
        send(out, &reply)?;
    }
}

fn refused(id: Option<u64>, code: &'static str, text: &str) -> String {
    proto::refusal_line(&Refusal { id, code, text: text.into() })
}

/// The answer line; one too big to send becomes a `too_big` refusal instead.
fn answer(id: u64, result: Result<Reply, String>) -> String {
    let a = match result {
        Ok(r) => Answer { id, ok: Some(r), err: None },
        Err(text) => Answer { id, ok: None, err: Some(Problem { code: "failed".into(), text }) },
    };
    proto::line(&a).unwrap_or_else(|f| refused(Some(id), f.code, &f.text))
}

fn handle(db: &Db, ask: Ask, sh: &Shared) -> Result<Reply, String> {
    Ok(match ask {
        Ask::ChatList(_) => Reply::Chats { chats: db.chats()? },
        Ask::ChatCreate(a) => {
            let (chat, message) = db.create_chat(&a.text, a.model.as_deref(), a.effort)?;
            sh.poke();
            Reply::Created { chat, message }
        }
        Ask::ChatSend(a) => {
            let message = db.send(a.chat, &a.text)?;
            sh.poke();
            Reply::Sent { message }
        }
        Ask::ChatOpen(a) => {
            let (messages, more) = db.messages(a.chat, a.before)?;
            Reply::Messages { messages, more }
        }
        Ask::ChatSet(a) => done(db.set_chat(a.chat, a.title.as_deref(), a.model.as_deref(), a.effort))?,
        Ask::ChatDelete(a) => done(db.delete_chat(a.chat))?,
        Ask::ChatExport(a) => {
            if !Path::new(&a.path).is_absolute() {
                return Err("export needs a full path".into());
            }
            std::fs::write(&a.path, db.export(a.chat)?).map_err(|e| e.to_string())?;
            done(db.log("export", &format!("chat {} exported", a.chat)))?
        }
        Ask::TaskStop(a) => {
            db.stop(a.message)?; // first, so a task about to start sees it
            sh.stop(a.message);
            Reply::Done {}
        }
        Ask::SettingsGet(_) => Reply::Settings { settings: db.settings()?.into_iter().collect() },
        Ask::SettingsSet(a) if a.key == "engine_program" => {
            let p = Path::new(&a.value);
            if p.file_name().is_none_or(|n| n != "llama-server") {
                return Err("choose llama.cpp's llama-server program".into());
            }
            let fingerprint = llama::fingerprint(p.parent().ok_or("no folder")?)?;
            db.set_setting(&a.key, &a.value)?;
            done(db.trust_engine(&fingerprint))?
        }
        Ask::SettingsSet(a) => done(db.set_setting(&a.key, &a.value))?,
        Ask::MemoryWatch(a) => {
            sh.hidden.store(!a.on, Ordering::Relaxed);
            Reply::Done {}
        }
        Ask::LogGet(a) => {
            let (entries, more) = db.log_page(a.before)?;
            Reply::Log { entries, more }
        }
        Ask::DataDelete(_) | Ask::ModelList(_) | Ask::ModelUnload(_) => return Err("handled by serve".into()),
    })
}

fn done(r: Result<(), String>) -> Result<Reply, String> {
    r.map(|_| Reply::Done {})
}

#[derive(Debug, PartialEq)]
pub enum Line {
    /// A whole line, without its newline. A last line with no newline counts.
    Whole(Vec<u8>),
    /// Over MAX_LINE: everything up to the next newline was thrown away unread.
    TooBig,
    /// The app closed the pipe.
    End,
}

/// Reads the next line, holding at most MAX_LINE bytes however long the line is.
pub fn read_line<R: BufRead>(r: &mut R) -> io::Result<Line> {
    let mut buf = Vec::new();
    let mut too_big = false;
    loop {
        let chunk = match r.fill_buf() {
            Ok(c) => c,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        if chunk.is_empty() {
            return Ok(match (too_big, buf.is_empty()) {
                (true, _) => Line::TooBig,
                (false, true) => Line::End,
                (false, false) => Line::Whole(buf),
            });
        }
        let (part, done) = match chunk.iter().position(|&b| b == b'\n') {
            Some(i) => (&chunk[..i], i + 1),
            None => (chunk, chunk.len()),
        };
        let ends = done > part.len();
        if !too_big && buf.len() + part.len() > MAX_LINE {
            too_big = true;
            buf = Vec::new();
        }
        if !too_big {
            buf.extend_from_slice(part);
        }
        r.consume(done);
        if ends {
            return Ok(if too_big { Line::TooBig } else { Line::Whole(buf) });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proto::tests::Rng;
    use std::io::{BufReader, Read};

    /// Hands out its bytes in pieces of the given sizes, as a pipe might.
    struct Pieces {
        data: Vec<u8>,
        at: usize,
        sizes: Vec<usize>,
    }

    impl Read for Pieces {
        fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
            let want = self.sizes.get(self.at % self.sizes.len().max(1)).copied().unwrap_or(1);
            let n = want.max(1).min(out.len()).min(self.data.len());
            out[..n].copy_from_slice(&self.data[..n]);
            self.data.drain(..n);
            self.at += 1;
            Ok(n)
        }
    }

    fn all_lines(data: &[u8], sizes: Vec<usize>, buffer: usize) -> Vec<Line> {
        let mut r = BufReader::with_capacity(buffer, Pieces { data: data.to_vec(), at: 0, sizes });
        let mut out = Vec::new();
        loop {
            match read_line(&mut r).unwrap() {
                Line::End => return out,
                l => out.push(l),
            }
        }
    }

    /// What read_line should give, worked out the simple way.
    fn expected(data: &[u8]) -> Vec<Line> {
        let mut lines: Vec<&[u8]> = data.split(|&b| b == b'\n').collect();
        if lines.last().is_some_and(|l| l.is_empty()) {
            lines.pop();
        }
        lines.into_iter().map(|l| if l.len() > MAX_LINE { Line::TooBig } else { Line::Whole(l.to_vec()) }).collect()
    }

    #[test]
    fn f4_no_memory_readings_while_hidden() {
        let (sh, out) = (Shared::default(), Arc::new(Mutex::new(Vec::<u8>::new())));
        let o: Out = out.clone();
        let mut last = (0, None);
        let watch = |on| {
            handle(
                &Db::open(&crate::db::tests::Tmp::new().0).unwrap().0,
                Ask::MemoryWatch(proto::MemoryWatch { on }),
                &sh,
            )
        };
        watch(false).unwrap();
        side_tick(&sh, &o, &mut last);
        assert!(out.lock().unwrap().is_empty(), "hidden: nothing said");
        watch(true).unwrap();
        side_tick(&sh, &o, &mut last);
        assert!(
            String::from_utf8_lossy(&out.lock().unwrap()).contains(r#""event":"memory""#),
            "shown again: a reading"
        );
    }

    #[test]
    fn the_ram_card_hears_memory_and_whether_swap_is_growing() {
        let mut m = mac::memory().expect("this Mac's memory");
        let first = proto::line(&memory_event(&m, 7, None)).unwrap();
        let v: serde_json::Value = serde_json::from_str(&first).unwrap();
        assert_eq!((&v["event"], &v["engine"], &v["swap_growing"]), (&"memory".into(), &7.into(), &false.into()));
        assert_eq!(v["free"], m.can_free);
        let before = m.swap_used;
        m.swap_used = before + 1;
        assert!(matches!(memory_event(&m, 0, Some(before)), Event::Memory { swap_growing: true, .. }));
        assert!(matches!(memory_event(&m, 0, Some(before + 1)), Event::Memory { swap_growing: false, .. }));
    }

    #[test]
    fn exactly_the_limit_passes_and_one_more_byte_does_not() {
        let mut data = vec![b'a'; MAX_LINE];
        data.push(b'\n');
        data.extend(vec![b'b'; MAX_LINE + 1]);
        data.extend(b"\n{}\n");
        let got = all_lines(&data, vec![4096], 8192);
        assert_eq!(got.len(), 3);
        assert_eq!(got[0], Line::Whole(vec![b'a'; MAX_LINE]));
        assert_eq!(got[1], Line::TooBig);
        assert_eq!(got[2], Line::Whole(b"{}".to_vec()));
    }

    #[test]
    fn a_huge_line_is_not_held() {
        let mut data = vec![b'x'; 8 * MAX_LINE];
        data.extend(b"\nok\n");
        assert_eq!(all_lines(&data, vec![65536], 65536), vec![Line::TooBig, Line::Whole(b"ok".to_vec())]);
    }

    #[test]
    fn empty_lines_and_a_last_line_without_newline() {
        let got = all_lines(b"\n\nlast", vec![1], 1);
        assert_eq!(got, vec![Line::Whole(vec![]), Line::Whole(vec![]), Line::Whole(b"last".to_vec())]);
    }

    #[test]
    fn random_pieces_give_the_same_lines() {
        let mut rng = Rng(0x5eed_1e55);
        for _ in 0..200 {
            let mut data = Vec::new();
            for _ in 0..rng.below(6) {
                let len = match rng.below(4) {
                    0 => MAX_LINE + rng.below(3) as usize - 1,
                    1 => rng.below(70_000) as usize,
                    _ => rng.below(40) as usize,
                };
                data.extend((0..len).map(|_| b'a' + rng.below(26) as u8));
                data.push(b'\n');
            }
            let sizes = (0..5).map(|_| 1 + rng.below(100_000) as usize).collect();
            let buffer = 1 + rng.below(70_000) as usize;
            assert_eq!(all_lines(&data, sizes, buffer), expected(&data));
        }
    }
}
