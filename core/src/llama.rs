//! llama.cpp's `llama-server` (Backend 3 sections 5 and 10): on a private socket with a key file,
//! in its own sandbox (engine.sb), under the keeper. Its whole folder is fingerprinted, because
//! the program is a small starter and the code is in the libraries beside it.

use crate::engine::{Called, ChatAsk, Ended, Engine, Loaded, Piece, Said, Stop, THINKING};
use crate::http::{self, Addr};
use crate::keeper::{self, Kept};
use crate::proto::Effort;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const PROFILE: &str = include_str!("engine.sb");
const READY_WITHIN: Duration = Duration::from_secs(180);
const QUICK: Duration = Duration::from_secs(10);
/// The sandbox names each part of a split model; engine.sb has this many slots.
pub const MOST_PARTS: usize = 8;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// sha256 over every file in the folder, by name: name, a zero byte, the file's own sha256.
pub fn fingerprint(folder: &Path) -> Result<String, String> {
    let mut names: Vec<_> = fs::read_dir(folder)
        .map_err(|e| format!("{}: {e}", folder.display()))?
        .flatten()
        .filter(|e| fs::metadata(e.path()).is_ok_and(|m| m.is_file()))
        .map(|e| e.file_name())
        .collect();
    names.sort();
    let mut all = Sha256::new();
    for n in names {
        let data = fs::read(folder.join(&n)).map_err(|e| format!("{}: {e}", n.display()))?;
        all.update(n.as_encoded_bytes());
        all.update([0]);
        all.update(Sha256::digest(&data));
    }
    Ok(hex(&all.finalize()))
}

/// Localsmith's own copy of the engine you trusted, in the data folder: an update of the folder
/// you chose (Unsloth's app updates its own) then can't stop it (18 Dec). Copies the folder's
/// files, checks the copy's fingerprint, and removes older copies. Gives the copy's program and
/// the fingerprint, which is what you trust.
pub fn keep_copy(program: &Path, data: &Path) -> Result<(PathBuf, String), String> {
    let (source, name) = (program.parent().ok_or("no folder")?, program.file_name().ok_or("no program")?);
    let print = fingerprint(source)?;
    let root = data.join("engine");
    let dest = root.join(&print[..16]);
    if fingerprint(&dest).ok().as_deref() != Some(print.as_str()) {
        let _ = fs::remove_dir_all(&dest);
        DirBuilder::new().recursive(true).mode(0o700).create(&dest).map_err(|e| e.to_string())?;
        for e in fs::read_dir(source).map_err(|e| e.to_string())?.flatten() {
            if fs::metadata(e.path()).is_ok_and(|m| m.is_file()) {
                fs::copy(e.path(), dest.join(e.file_name())).map_err(|x| format!("{}: {x}", e.path().display()))?;
            }
        }
        if fingerprint(&dest)? != print {
            let _ = fs::remove_dir_all(&dest);
            return Err("the engine changed while it was copied; choose it again".into());
        }
    }
    for old in fs::read_dir(&root).map_err(|e| e.to_string())?.flatten().filter(|e| e.path() != dest) {
        let _ = fs::remove_dir_all(old.path());
    }
    Ok((dest.join(name), print))
}

/// The fingerprint of the folder you chose, when it's changed since you trusted it and isn't the
/// version you said Not now to; else "". An update is offered, never taken by itself.
pub fn newer(chosen: &str, trusted: &str, skipped: &str) -> String {
    let now = Path::new(chosen).parent().and_then(|f| fingerprint(f).ok()).unwrap_or_default();
    if chosen.is_empty() || now.is_empty() || now == trusted || now == skipped { String::new() } else { now }
}

/// What the engine is told to load. A split model gets links in its private folder, named as
/// the parts are, since the engine finds the rest by name beside the first and the real files
/// may be named by their hashes (Hugging Face's cache). The sandbox names each real file.
fn link_parts(first: &Path, real: &[PathBuf], work: &Path) -> Result<PathBuf, String> {
    if real.len() == 1 {
        return Ok(real[0].clone());
    }
    let dir = work.join("model");
    fs::create_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for (name, to) in crate::models::parts(first).iter().zip(real) {
        let link = dir.join(name.file_name().ok_or("a part has no name")?);
        std::os::unix::fs::symlink(to, &link).map_err(|e| format!("{}: {e}", link.display()))?;
    }
    Ok(dir.join(first.file_name().ok_or("the model has no name")?))
}

/// The engine's options, in order. Every one is in this build's own help text (Stage 0).
pub fn arguments(model: &Path, draft: Option<&Path>, sock: &Path, key: &Path, ctx: u32) -> Vec<String> {
    let mut a = vec!["--model".into(), model.display().to_string(), "--alias".into(), "localsmith".into()];
    a.extend(["--host".into(), sock.display().to_string(), "--api-key-file".into(), key.display().to_string()]);
    let rest = format!(
        "--ctx-size {ctx} --parallel 1 --batch-size 512 --n-gpu-layers all --fit off --cache-ram 0 \
         --ctx-checkpoints 2 --cache-type-k q8_0 --cache-type-v q8_0 --jinja --reasoning-format deepseek \
         --reasoning-budget {THINKING}"
    );
    a.extend(rest.split_whitespace().map(String::from));
    if let Some(d) = draft {
        a.extend(["--spec-type".into(), "draft-dspark".into(), "--spec-draft-model".into(), d.display().to_string()]);
    }
    a.extend("--offline --no-ui --no-slots --sse-ping-interval 10 --log-verbosity 1".split(' ').map(String::from));
    a
}

/// Removes engine folders left by a core that's gone (it crashed; its keeper ended the engine).
pub fn tidy() -> usize {
    let Ok(all) = fs::read_dir("/private/tmp") else { return 0 };
    let gone = |name: &str| {
        let pid = name.strip_prefix("lsm-eng-").and_then(|r| r.split('-').next()).and_then(|p| p.parse().ok());
        pid.is_some_and(|p| crate::mac::footprint(p).is_none())
    };
    let left = all.flatten().filter(|d| gone(&d.file_name().to_string_lossy()));
    left.filter(|d| fs::remove_dir_all(d.path()).is_ok()).count()
}

struct Run {
    kept: Kept,
    root: PathBuf,
    addr: Addr,
    key: String,
}

pub struct Llama {
    program: PathBuf,
    trusted: String,
    model: PathBuf,
    draft: Option<PathBuf>,
    context: u32,
    run: Option<Run>,
}

impl Llama {
    /// `trusted` is the folder's fingerprint from when you chose the engine.
    pub fn new(program: &Path, trusted: &str, model: &Path, draft: Option<&Path>, context: u32) -> Llama {
        let (program, model, trusted) = (program.into(), model.into(), trusted.into());
        Llama { program, trusted, model, draft: draft.map(Into::into), context, run: None }
    }

    /// A private folder in /private/tmp (socket paths must be short), with a random key file.
    fn prepare(&self) -> Result<(PathBuf, String), String> {
        let mut r = [0u8; 32];
        getrandom::fill(&mut r).map_err(|e| e.to_string())?;
        let root = PathBuf::from(format!("/private/tmp/lsm-eng-{}-{}", std::process::id(), hex(&r[..6])));
        let mut d = DirBuilder::new();
        d.mode(0o700).create(&root).map_err(|e| format!("{}: {e}", root.display()))?;
        for sub in ["work", "home"] {
            d.create(root.join(sub)).map_err(|e| e.to_string())?;
        }
        let key = hex(&r[8..]);
        let mut f = OpenOptions::new().write(true).create_new(true).mode(0o600).open(root.join("work/key"));
        f.as_mut().map_err(|e| e.to_string())?.write_all(format!("{key}\n").as_bytes()).map_err(|e| e.to_string())?;
        Ok((root, key))
    }

    fn start(&mut self) -> Result<(), String> {
        let found = |p: &Path| fs::canonicalize(p).map_err(|e| format!("{}: {e}", p.display()));
        let program = found(&self.program)?;
        let folder = program.parent().ok_or("the engine has no folder")?.to_path_buf();
        let now = fingerprint(&folder)?;
        if now != self.trusted {
            return Err(format!(
                "the model engine changed since you trusted it, perhaps an update (now {:.12}). To use it, \
                 choose it again in Settings → Models",
                now
            ));
        }
        let parts: Vec<PathBuf> =
            crate::models::parts(&self.model).iter().map(|p| found(p)).collect::<Result<_, _>>()?;
        if parts.len() > MOST_PARTS {
            return Err(format!("a model in more than {MOST_PARTS} parts can't load"));
        }
        let draft = self.draft.as_deref().map(found).transpose()?;
        let (root, key) = self.prepare()?;
        let (work, sock) = (root.join("work"), root.join("work/e.sock"));
        let model = link_parts(&self.model, &parts, &work).inspect_err(|_| drop(fs::remove_dir_all(&root)))?;
        let args = arguments(&model, draft.as_deref(), &sock, &work.join("key"), self.context);
        let param = |k: &str, v: &Path| ["-D".to_string(), format!("{k}={}", v.display())];
        let mut boxed: Vec<String> = [("PROGRAM", &program), ("ENGINE", &folder), ("MODEL", &parts[0])]
            .iter()
            .flat_map(|(k, v)| param(k, v))
            .collect();
        for k in 2..=MOST_PARTS {
            boxed.extend(param(&format!("PART{k}"), parts.get(k - 1).unwrap_or(&parts[0]))); // unused: the first
        }
        boxed.extend(param("DRAFT", draft.as_deref().unwrap_or(&parts[0])));
        boxed.extend([param("WORK", &work), param("FAKEHOME", &root.join("home")), param("SOCK", &sock)].concat());
        boxed.extend(["-p".into(), PROFILE.into(), program.display().to_string()]);
        boxed.extend(args);
        let env = [("HOME", &*root.join("home")), ("TMPDIR", &work), ("LLAMA_CACHE", &work)];
        let kept = keeper::start("/usr/bin/sandbox-exec", &boxed, &env, &work, &root.join("engine.log"));
        let kept = kept.inspect_err(|_| drop(fs::remove_dir_all(&root)))?;
        self.run = Some(Run { kept, root, addr: Addr::Socket(sock), key });
        Ok(())
    }

    fn ask(&self, path: &str, body: Option<&Value>, timeout: Duration) -> Result<Value, String> {
        let r = self.run.as_ref().ok_or("the engine isn't running")?;
        http::json(&r.addr, path, Some(&r.key), body, timeout)
    }

    /// Asks /health every 0.2 s until it's ready, then removes the key file and checks /props.
    fn ready(&mut self) -> Result<u32, String> {
        let end = Instant::now() + READY_WITHIN;
        loop {
            let r = self.run.as_mut().ok_or("the engine isn't running")?;
            if !r.kept.running() {
                return Err(format!("the engine stopped: {}", r.kept.tail()));
            }
            match self.ask("/health", None, Duration::from_secs(2)) {
                Ok(h) if h["status"] == "ok" => break,
                Err(e) if e.contains("redirect") => return Err(e),
                _ if Instant::now() > end => return Err("the engine wasn't ready in 3 minutes".into()),
                _ => std::thread::sleep(Duration::from_millis(200)),
            }
        }
        let r = self.run.as_ref().ok_or("the engine isn't running")?;
        fs::remove_file(r.root.join("work/key")).map_err(|e| format!("the key file: {e}"))?;
        let props = self.ask("/props", None, QUICK)?;
        let ctx = props["default_generation_settings"]["n_ctx"].as_u64().unwrap_or(0);
        if ctx != self.context as u64 {
            return Err(format!("the context is {ctx}, not {}", self.context));
        }
        let path = props["model_path"].as_str().map(PathBuf::from);
        if path.is_some_and(|p| fs::canonicalize(&p).ok() != fs::canonicalize(&self.model).ok()) {
            return Err("the engine loaded a different model".into());
        }
        Ok(self.context)
    }
}

/// The effort as the chat template's word. Inkling's template maps these to 0.2, 0.7 and 0.9;
/// Qwen 4's takes only words (xhigh, high, low, off) and has no medium, so it isn't offered there.
pub fn effort(e: Option<Effort>) -> &'static str {
    match e {
        Some(Effort::High) => "high",
        Some(Effort::Medium) => "medium",
        _ => "low",
    }
}

/// One server-sent event's pieces, and the counts when it carries them.
fn read_event(d: &Value, out: &mut dyn FnMut(Piece), end: &mut Ended) {
    if let Some(u) = d.get("usage").filter(|u| u.is_object()) {
        end.read = u["prompt_tokens"].as_u64().unwrap_or(0) as u32;
        end.wrote = u["completion_tokens"].as_u64().unwrap_or(0) as u32;
    }
    if let Some(n) = d["timings"]["cache_n"].as_u64() {
        end.reused = n as u32;
    }
    end.speed = d["timings"]["predicted_per_second"].as_f64().unwrap_or(end.speed);
    for ch in d["choices"].as_array().into_iter().flatten() {
        let m = &ch["delta"];
        for (k, piece) in [("reasoning_content", Piece::Thinking as fn(String) -> Piece), ("content", Piece::Text)] {
            if let Some(t) = m[k].as_str().filter(|t| !t.is_empty()) {
                out(piece(t.into()));
            }
        }
        for c in m["tool_calls"].as_array().into_iter().flatten() {
            let f = &c["function"];
            let s = |k: &str| f[k].as_str().unwrap_or("").to_string();
            out(Piece::Call { index: c["index"].as_u64().unwrap_or(0) as u32, name: s("name"), args: s("arguments") });
        }
        if let Some(why) = ch["finish_reason"].as_str() {
            end.why = if why == "tool_calls" { "stop".into() } else { why.into() };
        }
    }
}

/// One message as llama.cpp reads it, with its tool calls or the call it answers.
fn wire(m: &Said) -> Value {
    let mut v = json!({"role": m.role, "content": m.text});
    if let Some(t) = &m.thinking {
        v["reasoning_content"] = json!(t);
    }
    let call = |c: &Called| json!({"id": c.id, "type": "function", "function": {"name": c.name, "arguments": c.args}});
    match (m.role, m.calls.first()) {
        ("tool", Some(c)) => v["tool_call_id"] = json!(c.id),
        (_, Some(_)) => v["tool_calls"] = Value::Array(m.calls.iter().map(call).collect()),
        _ => {}
    }
    v
}

impl Engine for Llama {
    fn load(&mut self) -> Result<Loaded, String> {
        self.start()?;
        match self.ready() {
            Ok(context) => Ok(Loaded { context, memory: self.memory(), note: None }),
            Err(e) => {
                let _ = self.unload();
                Err(e)
            }
        }
    }

    fn chat(&mut self, ask: &ChatAsk, stop: &Stop, out: &mut dyn FnMut(Piece)) -> Result<Ended, String> {
        let r = self.run.as_ref().ok_or("the engine isn't running")?;
        let mut body = json!({"model": "localsmith", "messages": ask.messages.iter().map(wire).collect::<Vec<_>>(),
            "stream": true, "stream_options": {"include_usage": true}, "max_tokens": ask.limit, "cache_prompt": true,
            "chat_template_kwargs": {"reasoning_effort": effort(ask.effort)}});
        if !ask.tools.is_empty() {
            body["tools"] = json!(ask.tools);
        }
        let (reply, stopper) = http::request(&r.addr, "/v1/chat/completions", Some(&r.key), Some(&body), READY_WITHIN)?;
        stop.watch(stopper);
        let (mut lines, mut end) = (reply.lines(), Ended { why: "stopped".into(), ..Ended::default() });
        loop {
            let line = match lines.next() {
                Ok(Some(l)) => l,
                Ok(None) | Err(_) if stop.stopped() => return Ok(Ended { why: "stopped".into(), ..end }),
                Ok(None) => return Err("the reply ended early".into()),
                Err(e) => return Err(e),
            };
            if let Some(e) = line.strip_prefix("error:") {
                return Err(format!("the engine: {}", e.trim()));
            }
            let Some(data) = line.strip_prefix("data:").map(str::trim) else { continue }; // pings, blank lines
            if data == "[DONE]" {
                return Ok(end);
            }
            let d: Value = serde_json::from_str(data).map_err(|e| format!("a reply line isn't JSON: {e}"))?;
            if !d["error"].is_null() {
                return Err(format!("the engine: {:.300}", d["error"].to_string()));
            }
            lines.wait(Duration::from_secs(60));
            read_event(&d, out, &mut end);
        }
    }

    fn count(&mut self, text: &str) -> Result<u32, String> {
        let t = self.ask("/tokenize", Some(&json!({"content": text})), QUICK)?;
        Ok(t["tokens"].as_array().map_or(0, Vec::len) as u32)
    }

    /// The engine's footprint plus the part of its model files in memory (F4, Backend 3 section 11).
    fn memory(&self) -> u64 {
        let Some(r) = self.run.as_ref() else { return 0 };
        let Some(own) = crate::mac::footprint(r.kept.pid) else { return 0 };
        let mut files = crate::models::parts(&self.model);
        files.extend(self.draft.clone());
        let files: Vec<PathBuf> = files.iter().filter_map(|p| p.canonicalize().ok()).collect();
        own + crate::mac::mapped(r.kept.pid, &|p| files.iter().any(|f| f == p)).unwrap_or(0)
    }

    /// Lets go of the keeper, which asks the engine to stop and forces it after 5 s. Then the
    /// engine must be gone, and its folder, socket included, is removed.
    fn unload(&mut self) -> Result<(), String> {
        let Some(r) = self.run.take() else { return Ok(()) };
        let pid = r.kept.pid;
        let ended = r.kept.end();
        let _ = fs::remove_dir_all(&r.root);
        ended?;
        if crate::mac::footprint(pid).is_some() {
            return Err(format!("the engine ({pid}) is still running"));
        }
        Ok(())
    }
}

impl Drop for Llama {
    fn drop(&mut self) {
        let _ = self.unload();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::CONTEXT;

    /// Options never given (section 5): tools, agents, downloads, saving prompts, network ports, RPC.
    const NEVER: [&str; 9] = [
        "--tools", "--agent", "--connect", "--slot-save-path", "--media-path", "--log-prompts-dir", "--port",
        "--api-key", "--rpc",
    ];
    const NEVER_STARTS: [&str; 3] = ["--mcp", "--hf", "-hf"];

    fn never_used(args: &[String]) -> Option<&String> {
        args.iter().find(|a| NEVER.contains(&a.as_str()) || NEVER_STARTS.iter().any(|n| a.starts_with(n)))
    }

    /// An engine folder holding the fake llama-server (core/examples/fake_llama.rs), and a model.
    struct Setup {
        dir: PathBuf,
        program: PathBuf,
        model: PathBuf,
    }

    impl Setup {
        fn new(name: &str, fake: serde_json::Value) -> Setup {
            let t = std::env::temp_dir().join(format!("lsm-llama-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&t);
            fs::create_dir_all(t.join("engine")).unwrap();
            let dir = fs::canonicalize(&t).unwrap();
            let built = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/debug/examples/fake_llama");
            let program = dir.join("engine/llama-server");
            fs::copy(&built, &program).expect("cargo test builds examples/fake_llama first");
            fs::write(dir.join("engine/libggml.dylib"), b"library").unwrap();
            fs::write(dir.join("engine/fake.json"), fake.to_string()).unwrap();
            fs::write(dir.join("model.gguf"), b"GGUF").unwrap();
            Setup { model: dir.join("model.gguf"), program, dir }
        }
        fn engine(&self) -> Llama {
            let trusted = fingerprint(self.program.parent().unwrap()).unwrap();
            Llama::new(&self.program, &trusted, &self.model, None, CONTEXT)
        }
    }

    impl Drop for Setup {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    fn hi(text: &str) -> ChatAsk {
        ChatAsk {
            messages: vec![Said { role: "user", text: text.into(), ..Default::default() }],
            tools: vec![],
            effort: None,
            limit: 8,
        }
    }

    #[test]
    fn the_options_are_the_stage_0_ones_and_never_the_risky_ones() {
        let a = arguments(Path::new("/m.gguf"), Some(Path::new("/d.gguf")), Path::new("/s"), Path::new("/k"), CONTEXT);
        let a = a.join(" ");
        for want in [
            "--ctx-size 32768",
            "--fit off",
            "--cache-ram 0",
            "--ctx-checkpoints 2",
            "--cache-type-k q8_0",
            "--cache-type-v q8_0",
            "--batch-size 512",
            "--reasoning-budget 2048",
            "--offline",
            "--no-ui",
            "--no-slots",
            "--host /s",
            "--api-key-file /k",
            "--spec-draft-model /d.gguf",
        ] {
            assert!(a.contains(want), "{want} missing from {a}");
        }
        assert_eq!(never_used(&a.split(' ').map(String::from).collect::<Vec<_>>()), None);
        for bad in ["--tools", "--mcp-config", "--hf-repo", "-hf", "--port", "--api-key", "--rpc", "--slot-save-path"] {
            assert_eq!(never_used(&[bad.to_string()]).map(String::as_str), Some(bad));
        }
    }

    #[test]
    fn a_split_model_in_the_hugging_face_cache_loads_and_only_its_parts_are_read() {
        let peek = std::env::temp_dir().join(format!("lsm-llama-split-{}/blobs/other", std::process::id()));
        let mut s = Setup::new("split", json!({"peek": peek}));
        fs::create_dir_all(s.dir.join("blobs")).unwrap();
        fs::create_dir_all(s.dir.join("snap")).unwrap();
        for (blob, k) in [("aaa", 1), ("bbb", 2)] {
            fs::write(s.dir.join("blobs").join(blob), b"GGUF").unwrap();
            let link = s.dir.join(format!("snap/Big-{k:05}-of-00002.gguf"));
            std::os::unix::fs::symlink(format!("../blobs/{blob}"), link).unwrap();
        }
        fs::write(s.dir.join("blobs/other"), b"not a part").unwrap();
        s.model = s.dir.join("snap/Big-00001-of-00002.gguf");
        let mut e = s.engine();
        e.load().expect("both parts are read, by the names the engine looks for");
        let work = e.run.as_ref().unwrap().root.join("work");
        assert_eq!(fs::read_to_string(work.join("peek.txt")).unwrap(), "denied", "a file beside the parts isn't");
        let args: Vec<String> = serde_json::from_slice(&fs::read(work.join("args.json")).unwrap()).unwrap();
        assert_eq!(args[2], work.join("model/Big-00001-of-00002.gguf").display().to_string());
        e.unload().unwrap();
        fs::remove_file(s.dir.join("blobs/bbb")).unwrap();
        assert!(s.engine().load().unwrap_err().contains("Big-00002-of-00002"), "a missing part stops it first");
    }

    #[test]
    fn loads_tests_counts_and_unloads_in_the_sandbox() {
        let s = Setup::new("ok", json!({}));
        let mut e = s.engine();
        let t = Instant::now();
        let loaded = e.load().unwrap();
        println!("fake engine loaded in {:?}, footprint {} bytes", t.elapsed(), loaded.memory);
        assert_eq!(loaded.context, CONTEXT);
        assert!(loaded.memory > 4, "the footprint plus the 4-byte model file");
        let r = e.run.as_ref().unwrap();
        assert!(!r.root.join("work/key").exists(), "the key file is gone once it's ready");
        let args: Vec<String> = serde_json::from_slice(&fs::read(r.root.join("work/args.json")).unwrap()).unwrap();
        assert_eq!(
            args[1..],
            arguments(&s.model, None, &r.root.join("work/e.sock"), &r.root.join("work/key"), CONTEXT)[..]
        );
        assert!(crate::engine::test(&mut e).unwrap() > 0.0);
        let mut got = vec![];
        let end = e.chat(&hi("Reply with OK"), &Stop::default(), &mut |p| got.push(p)).unwrap();
        assert_eq!(got, [Piece::Thinking("Easy.".into()), Piece::Text("OK".into())]);
        assert_eq!(end, Ended { read: 9, reused: 4, wrote: 2, why: "stop".into(), speed: 31.5 });
        assert_eq!(e.count("three small words").unwrap(), 3);
        let (pid, root) = (e.run.as_ref().unwrap().kept.pid, e.run.as_ref().unwrap().root.clone());
        let t = Instant::now();
        e.unload().unwrap();
        println!("unloaded in {:?}", t.elapsed());
        assert!(crate::mac::footprint(pid).is_none() && !root.exists(), "engine gone, socket and folder removed");
        assert_eq!(e.memory(), 0);
    }

    #[test]
    fn a_wrong_key_is_refused_by_the_engine() {
        let s = Setup::new("key", json!({}));
        let mut e = s.engine();
        e.load().unwrap();
        e.run.as_mut().unwrap().key = "guess".into();
        assert!(e.count("x").unwrap_err().contains("401"));
    }

    #[test]
    fn stop_ends_a_reply_quickly() {
        let s = Setup::new("stop", json!({}));
        let mut e = s.engine();
        e.load().unwrap();
        use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
        let (stop, seen) = (Stop::default(), std::sync::Arc::new(AtomicUsize::new(0)));
        let (st, seen2) = (stop.clone(), seen.clone());
        // Stop once the reply is flowing, not at a set time: a slow CI runner may not have sent
        // a second piece by 200 ms (7 Dec).
        let stopper = std::thread::spawn(move || {
            let t = Instant::now();
            while seen2.load(SeqCst) < 3 && t.elapsed() < Duration::from_secs(10) {
                std::thread::sleep(Duration::from_millis(5));
            }
            st.stop();
            (Instant::now(), seen2.load(SeqCst))
        });
        let end = e.chat(&hi("talk"), &stop, &mut |_| _ = seen.fetch_add(1, SeqCst)).unwrap();
        let (stopped_at, at_stop) = stopper.join().unwrap();
        let (took, n) = (stopped_at.elapsed(), seen.load(SeqCst));
        assert_eq!(end.why, "stopped");
        assert!(at_stop >= 3 && n < at_stop + 100 && took < Duration::from_secs(1), "{at_stop} {n} {took:?}");
    }

    #[test]
    fn a_failing_engine_says_why_and_leaves_nothing_behind() {
        let s = Setup::new("die", json!({"die": true}));
        let e = s.engine().load().unwrap_err();
        assert!(e.contains("the model file is damaged"), "{e}");
        let s = Setup::new("ctx", json!({"ctx": 8192}));
        let mut eng = s.engine();
        assert_eq!(eng.load().unwrap_err(), "the context is 8192, not 32768");
        assert!(eng.run.is_none());
        let s = Setup::new("model", json!({"model_path": "/some/other.gguf"}));
        assert_eq!(s.engine().load().unwrap_err(), "the engine loaded a different model");
        let ours = |d: &fs::DirEntry| fs::read_to_string(d.path().join("work/args.json")).unwrap_or_default();
        let left = fs::read_dir("/private/tmp").unwrap().flatten().map(|d| ours(&d));
        let pid = std::process::id();
        assert!(
            left.filter(
                |a| a.contains(&format!("lsm-llama-ctx-{pid}")) || a.contains(&format!("lsm-llama-model-{pid}"))
            )
            .count()
                == 0
        );
    }

    #[test]
    fn folders_of_a_core_that_is_gone_are_tidied_and_others_kept() {
        let gone = PathBuf::from(format!("/private/tmp/lsm-eng-999999-test{}", std::process::id()));
        let alive = PathBuf::from(format!("/private/tmp/lsm-eng-{}-tidytest", std::process::id()));
        fs::create_dir(&gone).unwrap();
        let _ = fs::create_dir(gone.join("work")); // gone already, if another core's tests tidied it
        fs::create_dir_all(&alive).unwrap();
        tidy(); // another core running tests at the same time may tidy it first, so no count
        assert!(!gone.exists() && alive.exists());
        fs::remove_dir_all(&alive).unwrap();
    }

    #[test]
    fn attack_i_a_redirect_from_the_engine_is_refused() {
        let s = Setup::new("redirect", json!({"redirect": true}));
        let t = Instant::now();
        assert_eq!(s.engine().load().unwrap_err(), "/health: redirect refused (302)");
        assert!(t.elapsed() < Duration::from_secs(10), "refused at once, not retried for 3 minutes");
    }

    #[test]
    fn attack_i_a_changed_engine_library_is_refused_before_starting() {
        let s = Setup::new("changed", json!({}));
        let mut e = s.engine();
        fs::write(s.dir.join("engine/libggml.dylib"), b"library, changed").unwrap();
        let err = e.load().unwrap_err();
        assert!(err.starts_with("the model engine changed since you trusted it"), "{err}");
        assert!(e.run.is_none(), "nothing was started");
    }

    #[test]
    fn attack_i_a_new_file_beside_the_engine_is_refused() {
        let s = Setup::new("added", json!({}));
        let mut e = s.engine();
        fs::write(s.dir.join("engine/libextra.dylib"), b"new code").unwrap();
        assert!(e.load().unwrap_err().starts_with("the model engine changed since you trusted it"));
        fs::remove_file(s.dir.join("engine/libextra.dylib")).unwrap();
        assert!(e.load().is_ok(), "the same files as trusted load again");
    }

    #[test]
    fn attack_i_an_engine_swapped_for_a_link_elsewhere_is_refused() {
        let s = Setup::new("link", json!({}));
        let mut e = s.engine();
        fs::rename(&s.program, s.dir.join("real-server")).unwrap();
        std::os::unix::fs::symlink(s.dir.join("real-server"), &s.program).unwrap();
        assert!(
            e.load().unwrap_err().starts_with("the model engine changed since you trusted it"),
            "the link points the folder elsewhere"
        );
    }

    #[test]
    fn tool_calls_and_results_go_in_llama_cpps_form() {
        let c =
            crate::engine::Called { id: "call_1_0".into(), name: "read_file".into(), args: r#"{"path":"a"}"#.into() };
        let asked = Said { role: "assistant", text: "Reading.".into(), calls: vec![c.clone()], ..Default::default() };
        let v = wire(&asked);
        assert_eq!(v["tool_calls"][0]["function"]["arguments"], r#"{"path":"a"}"#, "inputs stay a string");
        assert_eq!(
            (v["tool_calls"][0]["id"].as_str(), v["tool_calls"][0]["type"].as_str()),
            (Some("call_1_0"), Some("function"))
        );
        let answer = wire(&Said { role: "tool", text: "one".into(), calls: vec![c], ..Default::default() });
        assert_eq!(answer, json!({"role": "tool", "content": "one", "tool_call_id": "call_1_0"}));
    }
}
