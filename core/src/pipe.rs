//! Messages with the app: read an ask, answer it, one line each way. The side thread unloads
//! an idle model and tells the app; the worker thread comes with conversations (Stage 1.5).

use crate::db::Db;
use crate::engine::{Engine, Measured};
use crate::http::Addr;
use crate::llama::{self, Llama};
use crate::models::Facts;
use crate::models::{self, Slot};
use crate::ollama::{self, Ollama};
use crate::proto::{
    self, Answer, Ask, Effort, EngineKind, Event, MAX_LINE, ModelInfo, Problem, Refusal, Reply, Request,
};
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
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

/// Reads asks until the app closes the pipe, or asks to delete everything. Then unloads the
/// model Localsmith loaded, and only that one.
pub fn serve<R: BufRead>(db: &Db, dir: &Path, input: &mut R, out: &Out) -> io::Result<()> {
    let slot = Arc::new(Mutex::new(Slot::default()));
    let (quit, side) = (mpsc::channel::<()>(), (slot.clone(), out.clone()));
    let side = std::thread::spawn(move || {
        while quit.1.recv_timeout(Duration::from_secs(30)) == Err(mpsc::RecvTimeoutError::Timeout) {
            if let Ok(mut s) = side.0.try_lock() {
                s.unload_if_idle(Instant::now(), &mut |e| say(&side.1, e)); // busy means in use: skipped
            }
        }
    });
    let result = read_asks(db, dir, input, out, &slot);
    drop(quit.0);
    let _ = side.join();
    let _ = lock(&slot).unload(&mut |e| say(out, e));
    result
}

fn read_asks<R: BufRead>(db: &Db, dir: &Path, input: &mut R, out: &Out, slot: &Mutex<Slot>) -> io::Result<()> {
    loop {
        let reply = match read_line(input)? {
            Line::End => return Ok(()),
            Line::TooBig => refused(None, "too_big", "line over 1 MB"),
            Line::Whole(l) => match proto::decode(&l) {
                Err(f) => proto::refusal_line(&f),
                Ok(Request { id, ask: Ask::DataDelete(_) }) => {
                    lock(slot).unload(&mut |e| say(out, e)).map_err(io::Error::other)?;
                    return send(out, &answer(id, crate::delete_everything(dir).map(|_| Reply::Done {})));
                }
                Ok(Request { id, ask: Ask::ModelUnload(_) }) => {
                    answer(id, lock(slot).unload(&mut |e| say(out, e)).map(|_| Reply::Done {}))
                }
                Ok(Request { id, ask: Ask::ModelList(_) }) => {
                    let loaded = lock(slot).loaded().map(String::from);
                    answer(id, model_list(db, loaded.as_deref()).map(|models| Reply::Models { models }))
                }
                Ok(req) => answer(req.id, handle(db, req.ask)),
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

fn handle(db: &Db, ask: Ask) -> Result<Reply, String> {
    Ok(match ask {
        Ask::ChatList(_) => Reply::Chats { chats: db.chats()? },
        Ask::ChatCreate(a) => {
            let (chat, message) = db.create_chat(&a.text, a.model.as_deref(), a.effort)?;
            Reply::Created { chat, message }
        }
        Ask::ChatSend(a) => Reply::Sent { message: db.send(a.chat, &a.text)? },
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
        Ask::TaskStop(a) => done(db.stop(a.message).map(drop))?,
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
        Ask::LogGet(a) => {
            let (entries, more) = db.log_page(a.before)?;
            Reply::Log { entries, more }
        }
        Ask::DataDelete(_) | Ask::ModelList(_) | Ask::ModelUnload(_) => return Err("handled by serve".into()),
    })
}

/// Loads a model by its key, as found by `model.list`: the right engine, the memory check, the
/// test, and the measured numbers saved. The worker calls this before a reply (Stage 1.5).
pub fn load(db: &Db, slot: &mut Slot, key: &str, anyway: bool, say: models::Say) -> Result<Measured, String> {
    let (engine, file, size, header, record) = db.model(key)?.ok_or(format!("{key} wasn't found on this Mac"))?;
    let facts: Facts = serde_json::from_str(&header).map_err(|e| e.to_string())?;
    let context =
        serde_json::from_str::<Value>(&record).map_err(|e| e.to_string())?["context"].as_u64().unwrap_or(8192);
    let (e, need): (Box<dyn Engine>, u64) = if engine == "llama" {
        let at: Value = serde_json::from_str(&file).map_err(|e| e.to_string())?;
        let (program, trusted) = (db.setting("engine_program")?, db.setting("engine_trusted")?);
        if program.is_empty() {
            return Err("choose llama.cpp's llama-server first".into());
        }
        let path = |k: &str| at[k].as_str().map(PathBuf::from);
        let (model, draft) = (path("file").ok_or("no file")?, path("draft"));
        let need = models::need(size, &facts, 0, 1.0625); // the size counts the draft
        (Box::new(Llama::new(Path::new(&program), &trusted, &model, draft.as_deref(), context as u32)), need)
    } else {
        let need = models::need(size, &facts, 0, 2.0); // Ollama keeps context memory in 16 bits
        (Box::new(Ollama::new(Addr::Local(ollama::PORT), &file, context as u32)), need)
    };
    let m = slot.load(key, e, need, &db.setting("busy_files")?, anyway, say)?;
    db.measured(key, m.load_ms, m.memory, m.speed)?;
    db.log("model", &format!("{key} loaded in {:.1} s", m.load_ms as f64 / 1000.0))?;
    Ok(m)
}

/// A new model's settings record (Backend 3 section 3). Models tried in Stage 0 get 32k context
/// and tools; others are safe until tested: 8k and no tools.
fn record(arch: &str) -> Value {
    let known = ["inkling2", "qwen35moe", "qwen35", "gemma4", "gemma4_unified"].contains(&arch);
    json!({"context": if known { 32768 } else { 8192 }, "reply": 4096, "thinking": 2048, "tools": known})
}

/// Models on this Mac: GGUF files in the Hugging Face cache, and Ollama's local models when it
/// runs. Each is saved with its record; the record's context is what's shown.
pub fn model_list(db: &Db, loaded: Option<&str>) -> Result<Vec<ModelInfo>, String> {
    let known =
        |f: &Path, size, modified| db.header(f, size, modified).ok()?.and_then(|h| serde_json::from_str(&h).ok());
    let mut found = vec![];
    for m in models::find(&[models::hf_cache()], &known) {
        let size = m.size + m.draft.as_ref().map_or(0, |d| d.1);
        let efforts = if m.facts.efforts { vec![Effort::Low, Effort::Medium, Effort::High] } else { vec![] };
        let file = json!({"file": m.file, "draft": m.draft.map(|d| d.0)}).to_string();
        found.push((m.key, m.facts.name.replace('-', " "), EngineKind::Llama, file, size, efforts, m.facts));
    }
    for l in ollama::list(&Addr::Local(ollama::PORT)).unwrap_or_default() {
        let efforts = if l.thinking { vec![Effort::Off, Effort::On] } else { vec![] };
        found.push((l.name.clone(), l.title, EngineKind::Ollama, l.name, l.size, efforts, l.facts));
    }
    let mut list = vec![];
    for (model, name, engine, file, size, efforts, facts) in found {
        let header = serde_json::to_string(&facts).map_err(|e| e.to_string())?;
        let kind = if engine == EngineKind::Llama { "llama" } else { "ollama" };
        db.found(&model, kind, &file, size, &header, &record(&facts.arch).to_string())?;
        let saved = db.model(&model)?.and_then(|r| serde_json::from_str::<Value>(&r.4).ok()).unwrap_or_default();
        let context = saved["context"].as_u64().unwrap_or(8192) as u32;
        let loaded = loaded == Some(model.as_str());
        list.push(ModelInfo { model, name, engine, size, context, efforts, loaded });
    }
    Ok(list)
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
