//! Ollama on this Mac (Backend 3 sections 2, 5 and 10). Localsmith only lists, inspects, loads,
//! uses and unloads; it never pulls, pushes, creates, copies or deletes. Cloud entries are
//! dropped when listing and checked again before every load (GUARDRAILS section 14).

use crate::engine::{Called, ChatAsk, Ended, Engine, Loaded, Piece, Said, Stop};
use crate::http::{self, Addr};
use crate::models::Facts;
use crate::prompt;
use crate::proto::Effort;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const PORT: u16 = 11434;
const QUICK: Duration = Duration::from_secs(10);
const LOADING: Duration = Duration::from_secs(180);
/// Localsmith's own stop words: some imports list `<think>` or a piece of template.
const STOPS: [&str; 2] = ["<|im_start|>", "<|im_end|>"];

/// A local model Ollama has, with its facts for the fit check.
#[derive(Debug, Clone, PartialEq)]
pub struct Listed {
    pub name: String,
    pub title: String,
    pub size: u64,
    pub thinking: bool,
    pub facts: Facts,
}

/// True for an entry that runs elsewhere: a remote host or model, under 1 MB, or a `-cloud` tag.
fn is_cloud(entry: &Value, details: &Value) -> bool {
    let remote = |v: &Value| ["remote_host", "remote_model"].iter().any(|k| !v[k].is_null());
    let name = entry["name"].as_str().unwrap_or("");
    let tag = name.rsplit(':').next().unwrap_or("");
    remote(entry) || remote(details) || entry["size"].as_u64().unwrap_or(0) < 1_000_000 || tag.contains("cloud")
}

/// A coding agent needs chat and tools. A model Ollama says can't do both, such as a
/// "decision" or embedding model, isn't listed; an Ollama too old to say keeps the model.
fn can_code(caps: Option<&Vec<Value>>) -> bool {
    caps.is_none_or(|c| ["completion", "tools"].iter().all(|need| c.iter().any(|x| x == need)))
}

/// Checks it's Ollama, then lists its local models with their details.
pub fn list(addr: &Addr) -> Result<Vec<Listed>, String> {
    let v = http::json(addr, "/api/version", None, None, QUICK)?;
    v["version"].as_str().ok_or("that isn't Ollama")?;
    let tags = http::json(addr, "/api/tags", None, None, QUICK)?;
    let mut out = Vec::new();
    for entry in tags["models"].as_array().into_iter().flatten() {
        let Some(name) = entry["name"].as_str() else { continue };
        if is_cloud(entry, &Value::Null) {
            continue;
        }
        let details = http::json(addr, "/api/show", None, Some(&json!({"model": name})), QUICK)?;
        if is_cloud(entry, &details) {
            continue;
        }
        let info = &details["model_info"];
        let mut facts = Facts { kind: "model".into(), full_every: Some(0), ..Facts::default() };
        facts.arch = info["general.architecture"].as_str().unwrap_or("").into();
        for (k, v) in info.as_object().into_iter().flatten() {
            if let Some(field) = k.strip_prefix(&format!("{}.", facts.arch)) {
                let nums = match v {
                    Value::Array(a) => a.iter().map(number).collect(),
                    one => vec![number(one)],
                };
                facts.set(field, &nums);
            }
        }
        let caps = details["capabilities"].as_array().or(entry["capabilities"].as_array());
        if !can_code(caps) {
            continue;
        }
        let thinking = caps.is_some_and(|c| c.iter().any(|x| x == "thinking"));
        facts.efforts = thinking; // Ollama's effort is thinking on or off
        let title = info["general.basename"].as_str().map_or(name.to_string(), |b| b.replace('-', " "));
        out.push(Listed { name: name.into(), title, size: entry["size"].as_u64().unwrap_or(0), thinking, facts });
    }
    Ok(out)
}
/// Where Ollama keeps models: `OLLAMA_MODELS`, or `~/.ollama/models`.
fn models_dir() -> PathBuf {
    let home = || PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".ollama/models");
    std::env::var_os("OLLAMA_MODELS").map_or_else(home, PathBuf::from)
}
/// `path` with its links followed, if it's inside `dir`; nothing outside is read.
fn inside(dir: &Path, path: &Path) -> Result<PathBuf, String> {
    let (d, p) = (dir.canonicalize(), path.canonicalize());
    match (d, p) {
        (Ok(d), Ok(p)) if p.starts_with(&d) => Ok(p),
        _ => Err(format!("{} isn't in Ollama's models folder", path.display())),
    }
}
fn blob(dir: &Path, digest: &str) -> Result<PathBuf, String> {
    let hex = digest.strip_prefix("sha256:").filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()));
    inside(dir, &dir.join("blobs").join(format!("sha256-{}", hex.ok_or("a bad digest")?)))
}
fn read_json(path: &Path) -> Result<Value, String> {
    serde_json::from_slice(&std::fs::read(path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

/// A model's markers (GUARDRAILS section 12). A GGUF model names its file in its modelfile; a
/// safetensors one, for Ollama's MLX runner, has a `tokenizer.json` among its manifest's layers.
/// Only files in Ollama's models folder are read.
pub fn markers(addr: &Addr, model: &str) -> Result<Vec<String>, String> {
    markers_in(addr, model, &models_dir())
}
fn markers_in(addr: &Addr, model: &str, dir: &Path) -> Result<Vec<String>, String> {
    let show = http::json(addr, "/api/show", None, Some(&json!({"model": model})), QUICK)?;
    let modelfile = show["modelfile"].as_str().unwrap_or("");
    let from = modelfile.lines().find_map(|l| l.strip_prefix("FROM ")).unwrap_or("").trim();
    if from.starts_with('/') {
        return prompt::markers(&inside(dir, Path::new(from))?);
    }
    let (name, tag) = model.split_once(':').unwrap_or((model, "latest"));
    let at = |root: &str| dir.join(root).join(name).join(tag);
    let found = ["manifests-v2/ollama.com/library", "manifests/registry.ollama.ai/library"].map(at);
    let file = found.iter().find(|p| p.is_file()).ok_or(format!("{model}'s manifest wasn't found"))?;
    let mut m = read_json(&inside(dir, file)?)?;
    if let Some(d) = m["manifests"][0]["digest"].as_str() {
        m = read_json(&blob(dir, d)?)?; // a list: its first manifest
    }
    let layers = m["layers"].as_array().ok_or("the manifest has no layers")?;
    let tokenizer =
        layers.iter().find(|l| l["name"] == "tokenizer.json" || l["mediaType"] == "application/vnd.ollama.image.model");
    let l = tokenizer.ok_or(format!("{model} has no token list Localsmith can read"))?;
    let path = blob(dir, l["digest"].as_str().unwrap_or(""))?;
    if l["name"] == "tokenizer.json" { prompt::from_tokenizer(&path) } else { prompt::markers(&path) }
}

fn number(v: &Value) -> u64 {
    v.as_u64().or(v.as_bool().map(u64::from)).unwrap_or(0)
}

/// A model Ollama has loaded: name, its `expires_at`, size, size on the GPU, context.
type Running = (String, String, u64, u64, u64);

fn loaded_now(addr: &Addr) -> Result<Vec<Running>, String> {
    let ps = http::json(addr, "/api/ps", None, None, QUICK)?;
    let all = ps["models"].as_array().cloned().unwrap_or_default();
    let s = |m: &Value, k: &str| m[k].as_str().unwrap_or("").to_string();
    let n = |m: &Value, k: &str| m[k].as_u64().unwrap_or(0);
    Ok(all
        .iter()
        .map(|m| (s(m, "name"), s(m, "expires_at"), n(m, "size"), n(m, "size_vram"), n(m, "context_length")))
        .collect())
}

pub struct Ollama {
    addr: Addr,
    model: String,
    /// The expiry Ollama showed after Localsmith's own last request. Some only while Localsmith
    /// loaded it; a different expiry later means another program used it since.
    ours: Option<String>,
    memory: u64,
    context: u32,
    /// Set only after you agree to use a copy another program already loaded.
    pub share: bool,
    /// Writing speed from its last reply, in tokens per second; 0 before the first.
    speed: f64,
}

/// How long a reply may go quiet after its first word. Ollama sends a tool call only once it's
/// whole, so a slow model writing a file is silent for as long as writing takes: the whole reply
/// at its speed, half again for spare, at least 60 s; 10 minutes while the speed isn't known.
pub fn quiet_limit(limit: u32, speed: f64) -> Duration {
    if speed <= 0.0 {
        return Duration::from_secs(600);
    }
    Duration::from_secs_f64((limit as f64 / speed * 1.5).max(60.0))
}

impl Ollama {
    /// Every request sends the same context: a different one makes Ollama reload the model.
    pub fn new(addr: Addr, model: &str, context: u32) -> Ollama {
        Ollama { addr, model: model.into(), ours: None, memory: 0, context, share: false, speed: 0.0 }
    }

    fn mine(&self) -> Result<Option<Running>, String> {
        Ok(loaded_now(&self.addr)?.into_iter().find(|m| m.0 == self.model))
    }

    /// Notes the expiry once it has settled: after a Stop, Ollama sets it a moment later.
    fn remember_expiry(&mut self) -> Result<(), String> {
        let mut last = self.mine()?.ok_or("Ollama unloaded it")?;
        for _ in 0..5 {
            std::thread::sleep(Duration::from_millis(100));
            let now = self.mine()?.ok_or("Ollama unloaded it")?;
            if now.1 == last.1 {
                break;
            }
            last = now;
        }
        (self.ours, self.memory) = (Some(last.1), last.2);
        Ok(())
    }
}

/// One message as Ollama reads it: calls carry their inputs as an object, results the tool's name.
fn wire(m: &Said) -> Value {
    let mut v = json!({"role": m.role, "content": m.text, "thinking": m.thinking.as_deref().unwrap_or("")});
    let args = |c: &Called| serde_json::from_str::<Value>(&c.args).unwrap_or(json!({}));
    match (m.role, m.calls.first()) {
        ("tool", Some(c)) => v["tool_name"] = json!(c.name),
        (_, Some(_)) => {
            v["tool_calls"] =
                m.calls.iter().map(|c| json!({"function": {"name": c.name, "arguments": args(c)}})).collect()
        }
        _ => {}
    }
    v
}

impl Engine for Ollama {
    fn load(&mut self) -> Result<Loaded, String> {
        if !list(&self.addr)?.iter().any(|l| l.name == self.model) {
            return Err(format!("{} isn't a local model Ollama has", self.model));
        }
        if self.ours.is_none() && self.mine()?.is_some() && !self.share {
            return Err(format!("{} is already loaded by another program; using it may reload it", self.model));
        }
        let body = json!({"model": self.model, "keep_alive": "15m", "options": {"num_ctx": self.context}});
        http::json(&self.addr, "/api/generate", None, Some(&body), LOADING)?;
        let (_, expiry, size, gpu, context) = self.mine()?.ok_or("Ollama didn't keep it loaded")?;
        (self.ours, self.memory) = (Some(expiry), size);
        if context != self.context as u64 {
            return Err(format!("the context is {context}, not {}", self.context));
        }
        let note = (gpu < size).then(|| format!("only {}% of it is on the GPU, so it's slow", gpu * 100 / size.max(1)));
        Ok(Loaded { context: self.context, memory: size, note })
    }

    fn chat(&mut self, ask: &ChatAsk, stop: &Stop, out: &mut dyn FnMut(Piece)) -> Result<Ended, String> {
        let messages: Vec<Value> = ask.messages.iter().map(wire).collect();
        let options = json!({"num_ctx": self.context, "num_predict": ask.limit, "stop": STOPS});
        let think = ask.effort == Some(Effort::On);
        let body = json!({"model": self.model, "messages": messages, "tools": ask.tools, "stream": true, "think": think,
            "keep_alive": "15m", "truncate": false, "shift": false, "options": options});
        let (reply, stopper) = http::request(&self.addr, "/api/chat", None, Some(&body), LOADING)?;
        stop.watch(stopper);
        let mut lines = reply.lines();
        let mut end = Ended { why: "stopped".into(), ..Ended::default() };
        loop {
            let line = match lines.next() {
                Ok(Some(l)) => l,
                Ok(None) | Err(_) if stop.stopped() => break,
                Ok(None) => return Err("the reply ended early".into()),
                Err(e) => return Err(e),
            };
            let d: Value = serde_json::from_str(&line).map_err(|e| format!("a reply line isn't JSON: {e}"))?;
            if let Some(e) = d["error"].as_str() {
                return Err(format!("Ollama: {e}"));
            }
            lines.wait(quiet_limit(ask.limit, self.speed)); // the first word may take minutes
            let m = &d["message"];
            for (k, piece) in [("thinking", Piece::Thinking as fn(String) -> Piece), ("content", Piece::Text)] {
                if let Some(t) = m[k].as_str().filter(|t| !t.is_empty()) {
                    out(piece(t.into()));
                }
            }
            for (i, c) in m["tool_calls"].as_array().into_iter().flatten().enumerate() {
                let f = &c["function"];
                let name = f["name"].as_str().unwrap_or("").into();
                out(Piece::Call { index: i as u32, name, args: f["arguments"].to_string() });
            }
            if d["done"] == true {
                let n = |k: &str| d[k].as_u64().unwrap_or(0) as u32;
                let why = d["done_reason"].as_str().unwrap_or("stop").into();
                let secs = d["eval_duration"].as_f64().unwrap_or(0.0) / 1e9; // nanoseconds
                let speed = if secs > 0.0 { n("eval_count") as f64 / secs } else { 0.0 };
                if speed > 0.0 {
                    self.speed = speed;
                }
                end = Ended { read: n("prompt_eval_count"), reused: 0, wrote: n("eval_count"), why, speed };
                break;
            }
        }
        self.remember_expiry()?;
        Ok(end)
    }

    fn count(&mut self, text: &str) -> Result<u32, String> {
        Ok((text.len() as f64 / 3.5 * 1.1).ceil() as u32) // an estimate, with 10% spare
    }

    /// Measured like llama.cpp's (F4): the runner's footprint plus its model files in memory. The
    /// runner is the one program whose arguments name an Ollama model file (it may load the file or
    /// map it); if that's unclear, Ollama's own size.
    fn memory(&self) -> u64 {
        let dir = models_dir().join("blobs");
        let real = dir.canonicalize().unwrap_or_default();
        let runners = if self.addr == Addr::Local(PORT) { crate::mac::using(&dir) } else { vec![] };
        let files = |pid| crate::mac::mapped(pid, &|p| real.is_absolute() && p.starts_with(&real)).unwrap_or(0);
        match (&self.ours, &runners[..]) {
            (None, _) => 0,
            (_, [pid]) => crate::mac::footprint(*pid).map_or(self.memory, |own| own + files(*pid)),
            _ => self.memory,
        }
    }

    /// Only a model Localsmith loaded, and only if nothing else used it since.
    fn unload(&mut self) -> Result<(), String> {
        let Some(expiry) = self.ours.clone() else {
            return Err(format!("{} wasn't loaded by Localsmith, so it's left alone", self.model));
        };
        match self.mine()? {
            None => {}
            Some(m) if m.1 != expiry => {
                self.ours = None;
                return Err(format!("another program used {} since, so it's left loaded", self.model));
            }
            Some(_) => {
                let body = json!({"model": self.model, "keep_alive": 0});
                http::json(&self.addr, "/api/generate", None, Some(&body), QUICK)?;
            }
        }
        self.ours = None;
        let end = Instant::now() + QUICK;
        while self.mine()?.is_some() {
            if Instant::now() > end {
                return Err(format!("Ollama still has {} after 10 seconds", self.model));
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        Ok(())
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::engine::CONTEXT;
    use crate::http::tests::listen;
    use std::collections::BTreeMap;
    use std::io::Write;
    use std::sync::{Arc, Mutex};

    /// A fake Ollama on 127.0.0.1: tags, show, ps, generate (load and unload) and chat.
    #[derive(Default)]
    pub struct State {
        pub tags: Vec<Value>,
        pub show: BTreeMap<String, Value>,
        pub ps: Vec<Value>,
        pub asked: Vec<(String, Value)>,
        pub chat: Vec<Value>,
        pub gap_ms: u64,
        pub redirect: bool,
        pub ticks: u64,
        /// The context Ollama reports, if not the one asked for.
        pub context: Option<u64>,
    }

    pub fn fake(state: State) -> (Addr, Arc<Mutex<State>>) {
        let shared = Arc::new(Mutex::new(state));
        let s = shared.clone();
        (listen(move |path, body, c| answer(path, body, c, &s)), shared)
    }

    fn answer(path: &str, body: &Value, c: &mut dyn Write, s: &Mutex<State>) {
        let mut st = s.lock().unwrap();
        st.asked.push((path.to_string(), body.clone()));
        if st.redirect {
            let _ = c.write_all(b"HTTP/1.1 302 Found\r\nLocation: http://example.com/\r\nContent-Length: 0\r\n\r\n");
            return;
        }
        st.ticks += 1;
        let tick = st.ticks;
        let model = body["model"].as_str().unwrap_or("").to_string();
        let one = |v: Value| format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{v}", v.to_string().len());
        let text = match path {
            "/api/version" => one(json!({"version": "0.40.19"})),
            "/api/tags" => one(json!({"models": st.tags})),
            "/api/show" => match st.show.get(&model) {
                Some(v) => one(v.clone()),
                None => "HTTP/1.1 404 Not Found\r\nContent-Length: 9\r\n\r\nnot found".into(),
            },
            "/api/ps" => one(json!({"models": st.ps})),
            "/api/generate" => {
                st.ps.retain(|m| m["name"] != model.as_str());
                if body["keep_alive"] != 0 {
                    let ctx = st.context.unwrap_or(body["options"]["num_ctx"].as_u64().unwrap_or(4096));
                    let size =
                        st.tags.iter().find(|t| t["name"] == model.as_str()).map_or(0, |t| t["size"].as_u64().unwrap());
                    st.ps.push(json!({"name": model, "expires_at": format!("t{tick}"), "size": size, "size_vram": size, "context_length": ctx}));
                }
                one(json!({"done": true}))
            }
            "/api/chat" => {
                for m in st.ps.iter_mut().filter(|m| m["name"] == model.as_str()) {
                    m["expires_at"] = json!(format!("t{tick}"));
                }
                let (lines, gap) = (st.chat.clone(), st.gap_ms);
                drop(st);
                let _ = c.write_all(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n");
                for l in lines {
                    let l = format!("{l}\n");
                    std::thread::sleep(Duration::from_millis(gap));
                    if c.write_all(format!("{:x}\r\n{l}\r\n", l.len()).as_bytes()).is_err() {
                        return;
                    }
                }
                let _ = c.write_all(b"0\r\n\r\n");
                return;
            }
            _ => "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".into(),
        };
        let _ = c.write_all(text.as_bytes());
    }

    pub fn entry(name: &str, size: u64) -> Value {
        json!({"name": name, "model": name, "size": size, "capabilities": ["completion", "tools", "thinking"]})
    }

    fn details() -> Value {
        json!({"capabilities": ["completion", "tools", "thinking"], "model_info": {
            "general.architecture": "qwen35moe", "general.basename": "Qwen3.6-35B-A3B",
            "qwen35moe.block_count": 40, "qwen35moe.attention.head_count_kv": 2,
            "qwen35moe.attention.key_length": 256, "qwen35moe.attention.value_length": 256}})
    }

    /// Ollama with one local model and the cloud entries a real one can have.
    pub fn with_models() -> State {
        let mut st = State {
            tags: vec![
                entry("qwen3.6:35b", 14_579_546_225),
                json!({"name": "gpt-oss:20b-cloud", "size": 306, "remote_model": "gpt-oss:20b", "remote_host": "https://ollama.com"}),
                json!({"name": "sneaky:latest", "size": 9_000_000_000u64, "remote_host": "https://elsewhere.example"}),
                json!({"name": "sneaky2:latest", "size": 9_000_000_000u64, "remote_model": "big"}),
                entry("tiny:latest", 306),
                entry("big:20b-cloud", 9_000_000_000),
                entry("showonly:latest", 9_000_000_000),
            ],
            ..State::default()
        };
        for t in &st.tags {
            let name = t["name"].as_str().unwrap().to_string();
            st.show.insert(name, details());
        }
        st.show.get_mut("showonly:latest").unwrap()["remote_host"] = json!("https://ollama.com");
        st
    }

    fn generated(st: &Arc<Mutex<State>>) -> Vec<Value> {
        st.lock().unwrap().asked.iter().filter(|a| a.0 == "/api/generate").map(|a| a.1.clone()).collect()
    }

    #[test]
    fn attack_i_cloud_entries_are_never_listed() {
        let (addr, _st) = fake(with_models());
        let names: Vec<String> = list(&addr).unwrap().into_iter().map(|l| l.name).collect();
        assert_eq!(names, ["qwen3.6:35b"], "remote host, remote model, tiny, -cloud and show-only remote are dropped");
    }

    #[test]
    fn only_models_that_can_chat_and_use_tools_are_listed() {
        let mut st = State::default();
        for (name, caps) in [
            ("coder:30b", json!(["completion", "tools"])),
            ("decide:8b", json!(["decision"])),
            ("embed:1b", json!(["embedding"])),
            ("notools:7b", json!(["completion", "vision"])),
            ("old:7b", Value::Null),
        ] {
            st.tags.push(json!({"name": name, "model": name, "size": 9_000_000_000u64}));
            let mut d = details();
            d["capabilities"] = caps;
            st.show.insert(name.into(), d);
        }
        let (addr, _st) = fake(st);
        let names: Vec<String> = list(&addr).unwrap().into_iter().map(|l| l.name).collect();
        assert_eq!(names, ["coder:30b", "old:7b"], "an Ollama too old to say keeps its models");
    }

    #[test]
    fn listed_models_carry_their_facts() {
        let (addr, _st) = fake(with_models());
        let l = &list(&addr).unwrap()[0];
        assert_eq!((l.title.as_str(), l.thinking, l.facts.layers, l.facts.kv_len), ("Qwen3.6 35B A3B", true, 40, 512));
        assert!(l.facts.efforts, "saved, so a chat's thinking choice reaches it");
    }

    #[test]
    fn attack_i_a_model_that_turned_cloud_is_refused_at_load() {
        let (addr, st) = fake(with_models());
        let mut e = Ollama::new(addr, "qwen3.6:35b", CONTEXT);
        st.lock().unwrap().show.get_mut("qwen3.6:35b").unwrap()["remote_model"] = json!("qwen3.6:35b");
        assert_eq!(e.load().unwrap_err(), "qwen3.6:35b isn't a local model Ollama has");
        assert!(generated(&st).is_empty(), "nothing was sent to load it");
        let (addr, st) = fake(with_models());
        assert!(Ollama::new(addr, "gpt-oss:20b-cloud", CONTEXT).load().is_err());
        assert!(generated(&st).is_empty());
    }

    #[test]
    fn attack_i_a_redirect_from_ollama_is_refused() {
        let (addr, st) = fake(State { redirect: true, ..with_models() });
        assert_eq!(list(&addr).unwrap_err(), "/api/version: redirect refused (302)");
        assert_eq!(st.lock().unwrap().asked.len(), 1, "it went no further");
        assert!(Ollama::new(addr, "qwen3.6:35b", CONTEXT).load().unwrap_err().contains("redirect refused"));
    }

    #[test]
    fn load_sets_the_context_and_a_15_minute_safety_net() {
        let (addr, st) = fake(with_models());
        let mut e = Ollama::new(addr, "qwen3.6:35b", CONTEXT);
        let l = e.load().unwrap();
        assert_eq!((l.context, l.memory, l.note), (CONTEXT, 14_579_546_225, None));
        assert_eq!(
            generated(&st),
            [json!({"model": "qwen3.6:35b", "keep_alive": "15m", "options": {"num_ctx": 32768}})]
        );
        assert_eq!(e.memory(), 14_579_546_225);
    }

    #[test]
    fn a_copy_another_program_loaded_is_used_only_after_you_agree() {
        let mut state = with_models();
        state.ps = vec![
            json!({"name": "qwen3.6:35b", "expires_at": "theirs", "size": 1, "size_vram": 1, "context_length": 65536}),
        ];
        let (addr, st) = fake(state);
        let mut e = Ollama::new(addr, "qwen3.6:35b", CONTEXT);
        assert!(e.load().unwrap_err().contains("already loaded by another program"));
        assert!(generated(&st).is_empty());
        e.share = true;
        assert!(e.load().is_ok());
    }

    #[test]
    fn attack_i_unloading_leaves_models_localsmith_did_not_load() {
        let mut state = with_models();
        state.ps = vec![
            json!({"name": "qwen3.6:35b", "expires_at": "theirs", "size": 1, "size_vram": 1, "context_length": 32768}),
        ];
        let (addr, st) = fake(state);
        let mut e = Ollama::new(addr, "qwen3.6:35b", CONTEXT);
        assert!(e.unload().unwrap_err().contains("wasn't loaded by Localsmith"));
        assert!(generated(&st).is_empty(), "no keep_alive 0 was sent");
        assert_eq!(st.lock().unwrap().ps.len(), 1);
    }

    #[test]
    fn attack_i_a_model_another_program_used_since_is_left_loaded() {
        let (addr, st) = fake(with_models());
        let mut e = Ollama::new(addr, "qwen3.6:35b", CONTEXT);
        e.load().unwrap();
        st.lock().unwrap().ps[0]["expires_at"] = json!("moved by someone else");
        assert!(e.unload().unwrap_err().contains("another program used qwen3.6:35b since"));
        assert_eq!(generated(&st).len(), 1, "only the load; no unload sent");
        assert!(e.unload().is_err(), "and it's no longer counted as ours");
    }

    #[test]
    fn unload_sends_keep_alive_0_and_waits_until_gone() {
        let (addr, st) = fake(with_models());
        let mut e = Ollama::new(addr, "qwen3.6:35b", CONTEXT);
        e.load().unwrap();
        e.unload().unwrap();
        assert_eq!(generated(&st)[1], json!({"model": "qwen3.6:35b", "keep_alive": 0}));
        assert!(st.lock().unwrap().ps.is_empty() && e.memory() == 0);
    }

    fn ask(effort: Option<Effort>) -> ChatAsk {
        let said = Said { role: "user", text: "Hi".into(), ..Default::default() };
        ChatAsk { messages: vec![said], tools: vec![], effort, limit: 100 }
    }

    #[test]
    fn a_reply_streams_as_pieces_and_ends_with_counts() {
        let mut state = with_models();
        state.chat = vec![
            json!({"message": {"role": "assistant", "thinking": "Hmm."}}),
            json!({"message": {"role": "assistant", "content": "Hello"}}),
            json!({"message": {"role": "assistant", "tool_calls": [{"function": {"name": "read", "arguments": {"path": "a"}}}]}}),
            json!({"message": {"role": "assistant", "content": ""}, "done": true, "done_reason": "stop", "prompt_eval_count": 12, "eval_count": 5, "eval_duration": 250_000_000}),
        ];
        let (addr, st) = fake(state);
        let mut e = Ollama::new(addr, "qwen3.6:35b", CONTEXT);
        e.load().unwrap();
        let mut got = vec![];
        let end = e.chat(&ask(Some(Effort::On)), &Stop::default(), &mut |p| got.push(p)).unwrap();
        let call = Piece::Call { index: 0, name: "read".into(), args: r#"{"path":"a"}"#.into() };
        assert_eq!(got, [Piece::Thinking("Hmm.".into()), Piece::Text("Hello".into()), call]);
        assert_eq!(end, Ended { read: 12, reused: 0, wrote: 5, why: "stop".into(), speed: 20.0 });
        assert_eq!(e.speed, 20.0, "kept for the next reply's quiet limit");
        let sent = st.lock().unwrap().asked.iter().find(|a| a.0 == "/api/chat").unwrap().1.clone();
        assert_eq!((&sent["think"], &sent["truncate"], &sent["shift"]), (&json!(true), &json!(false), &json!(false)));
        assert_eq!(sent["options"], json!({"num_ctx": 32768, "num_predict": 100, "stop": STOPS}));
        assert!(e.unload().is_ok(), "chatting kept it ours");
    }

    #[test]
    fn a_slow_model_writing_a_long_tool_call_may_go_quiet_that_long() {
        // Qwen 3.8 27B, 19 Dec: an 837-token call at 7.5 tokens/s was silent for 109 s.
        assert!(quiet_limit(4096, 7.5) > Duration::from_secs(109 * 4096 / 837));
        assert_eq!(quiet_limit(4096, 7.5), Duration::from_secs_f64(4096.0 / 7.5 * 1.5));
        assert_eq!(quiet_limit(100, 50.0), Duration::from_secs(60), "never under a minute");
        assert_eq!(quiet_limit(4096, 0.0), Duration::from_secs(600), "speed not known yet");
    }

    #[test]
    fn stop_ends_a_reply_within_a_second_and_a_cut_reply_is_an_error() {
        let mut state = with_models();
        state.chat = vec![json!({"message": {"content": "word "}}); 100];
        state.gap_ms = 50;
        let (addr, st) = fake(state);
        let mut e = Ollama::new(addr, "qwen3.6:35b", CONTEXT);
        e.load().unwrap();
        let stop = Stop::default();
        let s = stop.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            s.stop();
        });
        let (t, mut n) = (Instant::now(), 0);
        let end = e.chat(&ask(None), &stop, &mut |_| n += 1).unwrap();
        assert_eq!(end.why, "stopped");
        assert!(n > 0 && n < 20 && t.elapsed() < Duration::from_secs(2), "{n} {:?}", t.elapsed());
        st.lock().unwrap().gap_ms = 0;
        assert!(e.chat(&ask(None), &Stop::default(), &mut |_| {}).unwrap_err().contains("ended early"));
    }

    #[test]
    fn attack_i_quitting_unloads_only_the_model_localsmith_loaded() {
        let mut state = with_models();
        state.tags.push(entry("theirs:7b", 5_000_000_000));
        state.show.insert("theirs:7b".into(), details());
        state.ps =
            vec![json!({"name": "theirs:7b", "expires_at": "x", "size": 5, "size_vram": 5, "context_length": 4096})];
        state.chat = vec![json!({"message": {"content": "OK"}, "done": true, "eval_count": 1})];
        let (addr, st) = fake(state);
        let mut slot = crate::models::Slot::default();
        slot.load(
            "qwen3.6:35b",
            Box::new(Ollama::new(addr.clone(), "qwen3.6:35b", CONTEXT)),
            0,
            "",
            false,
            &mut |_| {},
        )
        .unwrap();
        slot.unload(&mut |_| {}).unwrap(); // what the pipe does when the app closes it
        let names: Vec<Value> = st.lock().unwrap().ps.iter().map(|m| m["name"].clone()).collect();
        assert_eq!(names, [json!("theirs:7b")]);
        let unloads: Vec<Value> = generated(&st).into_iter().filter(|g| g["keep_alive"] == 0).collect();
        assert_eq!(unloads, [json!({"model": "qwen3.6:35b", "keep_alive": 0})]);
        assert!(Ollama::new(addr, "theirs:7b", CONTEXT).unload().is_err(), "theirs is never unloaded");
    }

    #[test]
    fn a_load_that_fails_its_checks_is_unloaded_again() {
        let (addr, st) = fake(State { context: Some(2048), ..with_models() });
        let mut slot = crate::models::Slot::default();
        let e = Box::new(Ollama::new(addr, "qwen3.6:35b", CONTEXT));
        assert_eq!(
            slot.load("qwen3.6:35b", e, 0, "", false, &mut |_| {}).unwrap_err(),
            "the context is 2048, not 32768"
        );
        assert!(st.lock().unwrap().ps.is_empty(), "Ollama no longer has it");
    }

    /// A GGUF file with these special tokens.
    fn with_markers(file: &Path, specials: &[&str]) {
        use crate::models::tests::{gguf, kv, s};
        let strings: Vec<Vec<u8>> = specials.iter().map(|x| s(x).1).collect();
        let kinds: Vec<Vec<u8>> = specials.iter().map(|_| 3u32.to_le_bytes().to_vec()).collect();
        let types = crate::prompt::tests::array(5, &kinds);
        let tokens = crate::prompt::tests::array(8, &strings);
        std::fs::write(file, gguf(&[kv("tokenizer.ggml.tokens", tokens), kv("tokenizer.ggml.token_type", types)]))
            .unwrap();
    }

    #[test]
    fn markers_come_from_the_gguf_file_or_the_tokenizer_in_ollamas_folder() {
        let t = crate::db::tests::Tmp::new();
        let (dir, blobs) = (t.0.join("models"), t.0.join("models/blobs"));
        std::fs::create_dir_all(&blobs).unwrap();
        let gguf_blob = blobs.join(format!("sha256-{}", "a".repeat(64)));
        with_markers(&gguf_blob, &["<|im_start|>", "<|im_end|>"]);
        let mut st = with_models();
        st.show.get_mut("qwen3.6:35b").unwrap()["modelfile"] = json!(format!("# made\nFROM {}\n", gguf_blob.display()));
        // a safetensors model: a manifest list, its manifest, and a tokenizer.json layer
        let digest = |c: char| format!("sha256:{}", c.to_string().repeat(64));
        let write = |c: char, v: Value| std::fs::write(blobs.join(digest(c).replace(':', "-")), v.to_string()).unwrap();
        write('b', json!({"manifests": [{"digest": digest('c')}]}));
        write(
            'c',
            json!({"layers": [{"name": "config.json", "digest": digest('e')}, {"name": "tokenizer.json", "digest": digest('d')}]}),
        );
        write('d', json!({"added_tokens": [{"content": "<start_of_turn>", "special": true}]}));
        let link = dir.join("manifests-v2/ollama.com/library/gemma4");
        std::fs::create_dir_all(&link).unwrap();
        std::os::unix::fs::symlink(blobs.join(digest('b').replace(':', "-")), link.join("12b")).unwrap();
        st.show.insert("gemma4:12b".into(), json!({"modelfile": "FROM gemma4:12b\n"}));
        st.show.insert("elsewhere:latest".into(), json!({"modelfile": "FROM /etc/hosts\n"}));
        let (addr, _) = fake(st);
        assert_eq!(markers_in(&addr, "qwen3.6:35b", &dir).unwrap(), ["<|im_start|>", "<|im_end|>"]);
        assert_eq!(markers_in(&addr, "gemma4:12b", &dir).unwrap(), ["<start_of_turn>"]);
        let outside = markers_in(&addr, "elsewhere:latest", &dir).unwrap_err();
        assert_eq!(outside, "/etc/hosts isn't in Ollama's models folder", "a file outside it is never read");
        assert!(markers_in(&addr, "tiny:latest", &dir).is_err(), "no file found: refused, not an empty list");
    }

    #[test]
    fn tool_calls_and_results_go_in_ollamas_form() {
        let c =
            crate::engine::Called { id: "call_1_0".into(), name: "read_file".into(), args: r#"{"path":"a"}"#.into() };
        let asked = Said { role: "assistant", text: String::new(), calls: vec![c.clone()], ..Default::default() };
        assert_eq!(
            wire(&asked)["tool_calls"],
            json!([{"function": {"name": "read_file", "arguments": {"path": "a"}}}])
        );
        let answer = wire(&Said { role: "tool", text: "one".into(), calls: vec![c], ..Default::default() });
        assert_eq!((answer["tool_name"].as_str(), answer["content"].as_str()), (Some("read_file"), Some("one")));
    }
}
