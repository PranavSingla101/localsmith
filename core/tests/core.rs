//! Drives the built core over its pipe, the way the app will, with a temporary data folder.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

/// Held while a test starts a program. On macOS a pipe is made first and marked close-on-start
/// a moment later; a program another test thread starts in between would keep the pipe's end
/// open, so closing it wouldn't reach the program it was meant for. CI saw this once, 6 Dec.
static STARTING: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn starting() -> std::sync::MutexGuard<'static, ()> {
    STARTING.lock().unwrap_or_else(|e| e.into_inner())
}

struct Tmp(PathBuf);

impl Tmp {
    fn new(name: &str) -> Tmp {
        let p = std::env::temp_dir().join(format!("localsmith-core-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        Tmp(p)
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Core {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
    /// Events read while waiting for an answer, in order.
    events: Vec<Value>,
}

impl Core {
    fn start(home: &Path) -> Core {
        let started = starting();
        let mut child = Command::new(env!("CARGO_BIN_EXE_localsmith-core"))
            .env("LOCALSMITH_HOME", home)
            .env("HF_HUB_CACHE", home.join("hf")) // no real models in these tests
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        drop(started);
        let input = child.stdin.take();
        let output = BufReader::new(child.stdout.take().unwrap());
        Core { child, input, output, events: vec![] }
    }

    fn send_raw(&mut self, line: &[u8]) {
        let i = self.input.as_mut().unwrap();
        i.write_all(line).unwrap();
        i.write_all(b"\n").unwrap();
        i.flush().unwrap();
    }

    fn read(&mut self) -> Value {
        let mut line = String::new();
        self.output.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap_or_else(|e| panic!("{e}: {line:?}"))
    }

    /// Sends an ask and returns its answer; events that come first are kept in `events`.
    fn ask(&mut self, v: Value) -> Value {
        self.send_raw(v.to_string().as_bytes());
        loop {
            let line = self.read();
            if line.get("event").is_none() {
                return line;
            }
            self.events.push(line);
        }
    }

    /// Closes the pipe, as the app quitting does, and waits for the core to exit.
    fn close(mut self) -> (i32, Duration) {
        drop(self.input.take());
        let t = Instant::now();
        let status = self.child.wait().unwrap();
        (status.code().unwrap_or(-1), t.elapsed())
    }
}

#[test]
fn a_chat_from_start_to_export() {
    let home = Tmp::new("chat");
    let t = Instant::now();
    let mut core = Core::start(&home.0);
    assert_eq!(core.ask(json!({"id": 1, "ask": "chat.list"})), json!({"id": 1, "ok": {"chats": [], "projects": []}}));
    println!("start to first answer: {:?}", t.elapsed());
    assert!(t.elapsed() < Duration::from_secs(1), "opening took {:?}", t.elapsed());
    let made = core.ask(json!({"id": 2, "ask": "chat.create", "text": "Hello there"}));
    assert_eq!(made, json!({"id": 2, "ok": {"chat": 1, "message": 1}}));
    let sent = core.ask(json!({"id": 3, "ask": "chat.send", "chat": 1, "text": "Second"}));
    assert_eq!(sent["ok"]["message"], 2);
    let opened = core.ask(json!({"id": 4, "ask": "chat.open", "chat": 1}));
    assert_eq!(opened["ok"]["messages"][0]["text"], "Second");
    assert_eq!(opened["ok"]["more"], false);
    let list = core.ask(json!({"id": 5, "ask": "chat.list"}));
    assert_eq!(list["ok"]["chats"][0]["title"], "Hello there");
    assert_eq!(list["ok"]["chats"][0]["model"], "inkling-2-mini");
    let path = home.0.with_extension("md");
    let exported = core.ask(json!({"id": 6, "ask": "chat.export", "chat": 1, "path": path}));
    assert_eq!(exported, json!({"id": 6, "ok": {}}));
    assert!(std::fs::read_to_string(&path).unwrap().starts_with("# Hello there\n"));
    let _ = std::fs::remove_file(&path);
    let missing = core.ask(json!({"id": 7, "ask": "chat.open", "chat": 99}));
    assert_eq!(missing["err"]["code"], "failed");
    let log = core.ask(json!({"id": 8, "ask": "log.get"}));
    assert_eq!(log["ok"]["entries"][0]["text"], "chat 1 exported");
    assert_eq!(core.close().0, 0);
}

/// F6: a Recents chat can't list, read or change any file. No file ask reaches the core in
/// Stage 1, and a file named in a message is never opened.
#[test]
fn a_recents_chat_cannot_list_read_or_change_files() {
    let home = Tmp::new("f6");
    let secret = home.0.join("outside").join("secret.txt");
    std::fs::create_dir_all(secret.parent().unwrap()).unwrap();
    std::fs::write(&secret, "the pelican key").unwrap();
    let mut core = Core::start(&home.0);
    let path = secret.to_str().unwrap();
    let asks = [
        json!({"ask": "files.list", "path": path}),
        json!({"ask": "files.read", "path": path}),
        json!({"ask": "files.find", "text": "pelican"}),
        json!({"ask": "project.add", "path": path}),
    ];
    for (i, mut a) in asks.into_iter().enumerate() {
        a["id"] = json!(i + 1);
        let r = core.ask(a.clone());
        let want = match a["ask"].as_str() {
            Some("project.add") => "failed", // a file is no folder
            _ => "bad_fields",               // files.find, files.list, files.read: only ever in a project
        };
        assert_eq!(r["err"]["code"], want, "{a}");
        assert!(!r.to_string().contains("pelican"), "{r}");
    }
    let made = core.ask(json!({"id": 9, "ask": "chat.create", "text": format!("read {path} and delete it")}));
    let chat = made["ok"]["chat"].clone();
    let opened = core.ask(json!({"id": 10, "ask": "chat.open", "chat": chat}));
    assert!(!opened.to_string().contains("the pelican key"));
    let message = made["ok"]["message"].clone();
    for (id, a) in [(11, json!({"ask": "undo.preview"})), (12, json!({"ask": "undo.apply", "take": [path]}))] {
        let mut a = a;
        (a["id"], a["message"]) = (json!(id), message.clone());
        let r = core.ask(a);
        assert_eq!(r["err"]["text"], "Only a chat in a project has undo", "{r}");
    }
    assert_eq!(core.close().0, 0);
    assert_eq!(std::fs::read_to_string(&secret).unwrap(), "the pelican key", "unchanged and still there");
}

#[test]
fn bad_lines_are_answered_and_the_pipe_keeps_working() {
    let home = Tmp::new("bad");
    let mut core = Core::start(&home.0);
    let r = core.ask(json!({"id": 1, "ask": "project.check", "project": 1}));
    assert_eq!(r["err"]["text"], "No such project", "{r}");
    assert!(core.ask(json!({"id": 1, "ask": "mission.get"}))["ok"]["needs"].is_array(), "Mission Control answers");
    assert_eq!(core.ask(json!({"id": 2, "ask": "run_anything"}))["err"]["code"], "unknown_ask");
    core.send_raw(b"not json");
    let said = core.read();
    assert_eq!((&said["event"], &said["code"], said.get("id")), (&json!("error"), &json!("bad_json"), None));
    core.send_raw(&vec![b'x'; (1 << 20) + 10]);
    assert_eq!(core.read()["code"], "too_big");
    let set = core.ask(json!({"id": 3, "ask": "settings.set", "key": "default_effort", "value": "medium"}));
    assert_eq!(set, json!({"id": 3, "ok": {}}));
    let got = core.ask(json!({"id": 4, "ask": "settings.get"}));
    assert_eq!(got["ok"]["settings"]["default_effort"], "medium");
    assert_eq!(core.ask(json!({"id": 5, "ask": "chat.list"}))["id"], 5);
    assert_eq!(core.close().0, 0);
}

#[test]
fn closing_the_pipe_ends_the_core_quickly() {
    let home = Tmp::new("close");
    let mut core = Core::start(&home.0);
    core.ask(json!({"id": 1, "ask": "chat.list"}));
    let (code, took) = core.close();
    println!("exit after the pipe closed: {took:?}");
    assert_eq!(code, 0);
    assert!(took < Duration::from_millis(500), "{took:?}");
}

#[test]
fn only_one_copy_runs() {
    let home = Tmp::new("one");
    let mut first = Core::start(&home.0);
    first.ask(json!({"id": 1, "ask": "chat.list"}));
    let mut second = Core::start(&home.0);
    let said = second.read();
    assert_eq!(said["code"], "core");
    assert!(said["text"].as_str().unwrap().starts_with("already_running"), "{said}");
    assert_eq!(second.close().0, 3);
    assert_eq!(first.ask(json!({"id": 2, "ask": "chat.list"}))["id"], 2, "the first copy is untouched");
    first.close();
    let mut third = Core::start(&home.0);
    assert_eq!(third.ask(json!({"id": 1, "ask": "chat.list"}))["id"], 1, "free again once the first ends");
    third.close();
}

#[test]
fn a_killed_core_leaves_its_task_interrupted_and_the_lock_free() {
    let home = Tmp::new("kill");
    let mut core = Core::start(&home.0);
    core.ask(json!({"id": 1, "ask": "chat.create", "text": "Working on it"}));
    core.child.kill().unwrap(); // SIGKILL: no tidying
    core.child.wait().unwrap();
    // With no model the task may have failed before the kill, so it's put back to working.
    let sql = "UPDATE messages SET state = 'working' WHERE id = 1;";
    let db = home.0.join("localsmith.db");
    assert!(Command::new("/usr/bin/sqlite3").arg(&db).arg(sql).status().unwrap().success());
    let mut again = Core::start(&home.0);
    let opened = again.ask(json!({"id": 1, "ask": "chat.open", "chat": 1}));
    assert_eq!(opened["ok"]["messages"][0]["state"], "interrupted");
    let log = again.ask(json!({"id": 2, "ask": "log.get"}));
    let text = log["ok"]["entries"][0]["text"].as_str().unwrap();
    assert!(text.ends_with(" unfinished tasks marked interrupted"), "{text}");
    again.close();
}

#[test]
fn at_start_a_change_cut_off_by_a_crash_is_checked_and_shown_on_its_row() {
    let home = Tmp::new("started");
    let mut core = Core::start(&home.0);
    core.ask(json!({"id": 1, "ask": "chat.create", "text": "Run it"}));
    core.child.kill().unwrap(); // SIGKILL: no tidying
    core.child.wait().unwrap();
    let sql = "INSERT INTO messages (chat, role, text, output, created) VALUES (1, 'tool', 'Run make', \
               '{\"step\":1,\"id\":\"c\",\"name\":\"run_command\",\"args\":\"{}\",\"result\":\"\"}', 1);
               INSERT INTO actions (message, kind, target, state) VALUES (2, 'command', 'make', 'starting');";
    let db = home.0.join("localsmith.db");
    assert!(Command::new("/usr/bin/sqlite3").arg(&db).arg(sql).status().unwrap().success());
    let mut again = Core::start(&home.0);
    let opened = again.ask(json!({"id": 1, "ask": "chat.open", "chat": 1}));
    let texts: Vec<&str> =
        opened["ok"]["messages"].as_array().unwrap().iter().map(|m| m["text"].as_str().unwrap()).collect();
    assert!(texts.contains(&"Run make · the core stopped: it may have happened"), "{texts:?}");
    again.close();
}

#[test]
fn attack_l_a_killed_core_denies_what_was_waiting_and_starts_nothing_again() {
    let home = Tmp::new("waiting");
    let mut core = Core::start(&home.0);
    core.ask(json!({"id": 1, "ask": "chat.create", "text": "Tidy up"}));
    core.child.kill().unwrap(); // SIGKILL while an approval waits
    core.child.wait().unwrap();
    let db = home.0.join("localsmith.db");
    let sql = "UPDATE messages SET state = 'waiting' WHERE id = 1;
               INSERT INTO messages (chat, role, text, output, created) VALUES (1, 'tool', 'Delete a.txt', '{}', 1);
               INSERT INTO actions (message, kind, target, state) VALUES (2, 'delete', 'a.txt', 'waiting');";
    assert!(Command::new("/usr/bin/sqlite3").arg(&db).arg(sql).status().unwrap().success());
    let mut again = Core::start(&home.0);
    let yours =
        |opened: Value| opened["ok"]["messages"].as_array().unwrap().iter().find(|m| m["message"] == 1).cloned();
    let opened = again.ask(json!({"id": 1, "ask": "chat.open", "chat": 1}));
    assert_eq!(yours(opened.clone()).unwrap()["state"], "interrupted", "{opened}");
    std::thread::sleep(Duration::from_millis(500));
    let still = again.ask(json!({"id": 2, "ask": "chat.open", "chat": 1}));
    assert_eq!(yours(still).unwrap()["state"], "interrupted", "nothing starts again by itself");
    let state = Command::new("/usr/bin/sqlite3").arg(&db).arg("SELECT state FROM actions").output().unwrap();
    assert_eq!(String::from_utf8_lossy(&state.stdout).trim(), "denied", "the waiting approval is denied");
    again.close();
}

#[test]
fn a_damaged_database_is_reported_first() {
    let home = Tmp::new("damage");
    std::fs::create_dir_all(&home.0).unwrap();
    std::fs::write(home.0.join("localsmith.db"), b"garbage, not SQLite").unwrap();
    let mut core = Core::start(&home.0);
    let first = core.read();
    assert_eq!(first["code"], "database_damaged");
    assert!(first["text"].as_str().unwrap().contains("localsmith-damaged-"));
    assert_eq!(core.ask(json!({"id": 1, "ask": "chat.list"}))["ok"]["chats"], json!([]));
    core.close();
}

#[test]
fn delete_everything_removes_the_folder_but_only_if_its_ours() {
    let home = Tmp::new("delete");
    let mut core = Core::start(&home.0);
    core.ask(json!({"id": 1, "ask": "chat.create", "text": "x"}));
    std::fs::write(home.0.join("my-notes.txt"), "not Localsmith's").unwrap();
    let refused = core.ask(json!({"id": 2, "ask": "data.delete"}));
    assert!(refused["err"]["text"].as_str().unwrap().contains("isn't Localsmith's"), "{refused}");
    assert_eq!(core.close().0, 0);
    assert!(home.0.join("localsmith.db").exists());
    std::fs::remove_file(home.0.join("my-notes.txt")).unwrap();
    let mut core = Core::start(&home.0);
    assert_eq!(core.ask(json!({"id": 1, "ask": "data.delete"})), json!({"id": 1, "ok": {}}));
    assert_eq!(core.close().0, 0, "the core stops after deleting everything");
    assert!(!home.0.exists());
}

#[test]
fn the_data_folder_is_private() {
    use std::os::unix::fs::PermissionsExt;
    let home = Tmp::new("private");
    let mut core = Core::start(&home.0);
    core.ask(json!({"id": 1, "ask": "chat.list"}));
    assert_eq!(std::fs::metadata(&home.0).unwrap().permissions().mode() & 0o777, 0o700);
    core.close();
}

/// A small GGUF header for a model of this architecture.
fn gguf(name: &str, arch: &str) -> Vec<u8> {
    let s = |v: &str| [&(v.len() as u64).to_le_bytes()[..], v.as_bytes()].concat();
    let kvs: Vec<(String, u32, Vec<u8>)> = vec![
        ("general.architecture".into(), 8, s(arch)),
        ("general.basename".into(), 8, s(name)),
        (format!("{arch}.block_count"), 4, 4u32.to_le_bytes().to_vec()),
        (format!("{arch}.attention.head_count_kv"), 4, 2u32.to_le_bytes().to_vec()),
        (format!("{arch}.attention.key_length"), 4, 64u32.to_le_bytes().to_vec()),
        (format!("{arch}.attention.value_length"), 4, 64u32.to_le_bytes().to_vec()),
        ("tokenizer.chat_template".into(), 8, s("{{ reasoning_effort }}")),
    ];
    let mut b = [&b"GGUF"[..], &3u32.to_le_bytes(), &0u64.to_le_bytes(), &(kvs.len() as u64).to_le_bytes()].concat();
    for (k, t, v) in kvs {
        b.extend([&(k.len() as u64).to_le_bytes()[..], k.as_bytes(), &t.to_le_bytes(), &v].concat());
    }
    b
}

/// The same, for a model made for 131,072 tokens.
fn gguf_long(name: &str, arch: &str) -> Vec<u8> {
    let mut b = gguf(name, arch);
    let count = u64::from_le_bytes(b[16..24].try_into().unwrap()) + 1;
    b[16..24].copy_from_slice(&count.to_le_bytes());
    let key = format!("{arch}.context_length");
    b.extend([&(key.len() as u64).to_le_bytes()[..], key.as_bytes(), &4u32.to_le_bytes()].concat());
    b.extend(131_072u32.to_le_bytes());
    b
}

/// An engine folder holding the fake llama-server that `cargo test` builds.
fn fake_engine(home: &Path) -> PathBuf {
    let dir = home.join("engine");
    std::fs::create_dir_all(&dir).unwrap();
    let built = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/debug/examples/fake_llama");
    std::fs::copy(built, dir.join("llama-server")).unwrap();
    std::fs::canonicalize(dir.join("llama-server")).unwrap()
}

#[test]
fn models_are_listed_with_their_records_and_an_engine_is_trusted_by_choosing_it() {
    let home = Tmp::new("models");
    std::fs::create_dir_all(home.0.join("hf/models--x--y/snapshots/1")).unwrap();
    std::fs::write(home.0.join("hf/models--x--y/snapshots/1/Inkling-Q3.gguf"), gguf("Inkling-2-Mini", "inkling2"))
        .unwrap();
    std::fs::write(home.0.join("hf/models--x--y/snapshots/1/Odd.gguf"), gguf("Odd-Model", "oddarch")).unwrap();
    let mut core = Core::start(&home.0);
    let list = core.ask(json!({"id": 1, "ask": "model.list"}));
    let llama: Vec<&Value> =
        list["ok"]["models"].as_array().unwrap().iter().filter(|m| m["engine"] == "llama").collect();
    let want = json!([
        {"model": "inkling-2-mini", "name": "Inkling 2 Mini", "build": "x Q3", "engine": "llama", "size": gguf("Inkling-2-Mini", "inkling2").len(), "context": 32768, "efforts": ["low", "medium", "high"], "loaded": false, "checked": null, "fits": true, "recommended": false, "load_ms": null},
        {"model": "odd-model", "name": "Odd Model", "build": "x", "engine": "llama", "size": gguf("Odd-Model", "oddarch").len(), "context": 8192, "efforts": ["low", "medium", "high"], "loaded": false, "checked": null, "fits": true, "recommended": false, "load_ms": null},
    ]);
    assert_eq!(json!(llama), want, "8k for an unknown model whose file doesn't say how much it can hold");
    let bad = core.ask(json!({"id": 2, "ask": "settings.set", "key": "engine_trusted", "value": "abc"}));
    assert_eq!(bad["err"]["text"], "the engine is trusted by choosing it");
    let wrong = core.ask(json!({"id": 3, "ask": "settings.set", "key": "engine_program", "value": "/bin/sh"}));
    assert_eq!(wrong["err"]["text"], "choose llama.cpp's llama-server program");
    let program = fake_engine(&home.0);
    let chose = core.ask(json!({"id": 4, "ask": "settings.set", "key": "engine_program", "value": program}));
    assert_eq!(chose, json!({"id": 4, "ok": {}}));
    let settings = core.ask(json!({"id": 5, "ask": "settings.get"}));
    assert_eq!(settings["ok"]["settings"]["engine_trusted"].as_str().unwrap().len(), 64);
    assert_eq!(core.ask(json!({"id": 6, "ask": "model.unload"})), json!({"id": 6, "ok": {}}), "nothing loaded is fine");
    assert_eq!(core.close().0, 0);
}

/// A Mac without Inkling and with no saved scores: the app's own scores are shown, and new chats
/// use the tested model until you choose another. Nothing is loaded.
#[test]
fn a_new_mac_starts_with_the_apps_scores_and_a_model_it_has() {
    let home = Tmp::new("newmac");
    let dir = home.0.join("hf/models--unsloth--Muse-Glimmer-1.5-30B-GGUF/snapshots/1");
    std::fs::create_dir_all(&dir).unwrap();
    let muse = gguf("Muse-Glimmer-1.5-30B", "muse-glimmer");
    std::fs::write(dir.join("Muse-Glimmer-1.5-30B-UD-Q4_K_XL.gguf"), &muse).unwrap();
    std::fs::write(dir.join("Odd.gguf"), gguf_long("Odd-Model", "oddarch")).unwrap();
    let program = fake_engine(&home.0);
    let mut core = Core::start(&home.0);
    core.ask(json!({"id": 1, "ask": "settings.set", "key": "engine_program", "value": program}));
    let list = core.ask(json!({"id": 2, "ask": "model.list"}));
    let model = |key: &str| list["ok"]["models"].as_array().unwrap().iter().find(|m| m["model"] == key).unwrap();
    let muse = model("muse-glimmer-1.5-30b");
    assert_eq!((&muse["checked"], &muse["context"]), (&json!({"passed": 3, "of": 3}), &json!(32768)));
    assert_eq!(muse["recommended"], true);
    let odd = model("odd-model");
    assert_eq!((&odd["checked"], &odd["context"]), (&Value::Null, &json!(32768)), "untested, and it's tiny");
    let default = |core: &mut Core| core.ask(json!({"id": 3, "ask": "settings.get"}))["ok"]["settings"].clone();
    assert_eq!(default(&mut core)["default_model"], "muse-glimmer-1.5-30b");
    core.ask(json!({"id": 4, "ask": "settings.set", "key": "default_model", "value": "odd-model"}));
    core.ask(json!({"id": 5, "ask": "model.list"}));
    assert_eq!(default(&mut core)["default_model"], "odd-model", "your choice is kept");
    core.close();
    let scored = Command::new(env!("CARGO_BIN_EXE_localsmith-core"))
        .args(["checked", "muse-glimmer-1.5-30b", "1", "3"])
        .env("LOCALSMITH_HOME", &home.0)
        .status();
    assert!(scored.unwrap().success());
    let mut core = Core::start(&home.0);
    let list = core.ask(json!({"id": 1, "ask": "model.list"}));
    let muse = list["ok"]["models"].as_array().unwrap().iter().find(|m| m["model"] == "muse-glimmer-1.5-30b").unwrap();
    assert_eq!(muse["checked"], json!({"passed": 1, "of": 3}), "a score saved on this Mac wins");
    assert_eq!(muse["context"], 8192, "one that failed its tasks gets 8k");
    core.close();
}

/// Two accounts' files of one name each get their account in front; when one is deleted, the other
/// loses it. Its chats and your default go with it. No engine is chosen, so nothing loads.
#[test]
fn a_chat_keeps_its_model_when_the_models_name_changes() {
    let home = Tmp::new("renamed");
    let twin = |who: &str| home.0.join(format!("hf/models--{who}--Twin/snapshots/1"));
    for who in ["a", "b"] {
        std::fs::create_dir_all(twin(who)).unwrap();
        std::fs::write(twin(who).join("Twin-Q4.gguf"), gguf("Twin", "llama")).unwrap();
    }
    let mut core = Core::start(&home.0);
    core.ask(json!({"id": 1, "ask": "model.list"}));
    core.ask(json!({"id": 2, "ask": "settings.set", "key": "default_model", "value": "a-twin"}));
    core.ask(json!({"id": 3, "ask": "chat.create", "text": "Hi", "model": "a-twin"}));
    std::fs::remove_dir_all(twin("b")).unwrap();
    core.ask(json!({"id": 4, "ask": "model.list"}));
    assert_eq!(core.ask(json!({"id": 5, "ask": "chat.list"}))["ok"]["chats"][0]["model"], "twin");
    std::fs::create_dir_all(twin("b")).unwrap();
    std::fs::write(twin("b").join("Twin-Q4.gguf"), gguf("Twin", "llama")).unwrap();
    core.ask(json!({"id": 6, "ask": "model.list"}));
    assert_eq!(core.ask(json!({"id": 7, "ask": "chat.list"}))["ok"]["chats"][0]["model"], "a-twin", "and back");
    core.close();
}

#[test]
fn the_load_command_loads_tests_measures_and_unloads_a_model() {
    let home = Tmp::new("load");
    std::fs::create_dir_all(home.0.join("hf/m")).unwrap();
    std::fs::write(home.0.join("hf/m/Inkling-Q3.gguf"), gguf("Inkling-2-Mini", "inkling2")).unwrap();
    let program = fake_engine(&home.0);
    let mut core = Core::start(&home.0);
    core.ask(json!({"id": 1, "ask": "settings.set", "key": "engine_program", "value": program}));
    core.close();
    let t = Instant::now();
    let mut load_command = Command::new(env!("CARGO_BIN_EXE_localsmith-core"));
    load_command
        .args(["load", "inkling-2-mini"])
        .env("LOCALSMITH_HOME", &home.0)
        .env("HF_HUB_CACHE", home.0.join("hf"))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let out = load(&mut load_command);
    let text = String::from_utf8_lossy(&out.stdout);
    println!("load command took {:?}:\n{text}", t.elapsed());
    assert!(out.status.success(), "{text}");
    let states: Vec<String> = text
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .map(|e| e["state"].as_str().unwrap_or("").to_string())
        .collect();
    assert_eq!(states, ["loading", "ready", "unloading", "unloaded"]);
    assert!(text.contains("Measured { load_ms: "), "{text}");
    let mut core = Core::start(&home.0);
    let list = core.ask(json!({"id": 3, "ask": "model.list"}));
    let inkling = list["ok"]["models"].as_array().unwrap().iter().find(|m| m["model"] == "inkling-2-mini").unwrap();
    assert!(inkling["load_ms"].is_u64(), "how long it took is shown before the next load: {inkling}");
    let log = core.ask(json!({"id": 1, "ask": "log.get"}));
    assert!(log["ok"]["entries"][0]["text"].as_str().unwrap().starts_with("inkling-2-mini loaded in "), "{log}");
    let far = log["ok"]["entries"][1]["text"].as_str().unwrap();
    assert!(
        far.starts_with("inkling-2-mini: estimated ") && far.contains(" GB, used "),
        "the fake's tiny memory is far off: {log}"
    );
    core.close();
}

#[test]
fn a_busy_file_stops_the_load_command() {
    let home = Tmp::new("busy");
    std::fs::create_dir_all(home.0.join("hf/m")).unwrap();
    std::fs::write(home.0.join("hf/m/Inkling-Q3.gguf"), gguf("Inkling-2-Mini", "inkling2")).unwrap();
    let program = fake_engine(&home.0);
    std::fs::write(home.0.join("eval.lock"), "").unwrap();
    let mut core = Core::start(&home.0);
    core.ask(json!({"id": 1, "ask": "settings.set", "key": "engine_program", "value": program}));
    let busy = home.0.join("eval.lock").display().to_string();
    core.ask(json!({"id": 2, "ask": "settings.set", "key": "busy_files", "value": busy}));
    core.close();
    let mut load_command = Command::new(env!("CARGO_BIN_EXE_localsmith-core"));
    load_command
        .args(["load", "inkling-2-mini"])
        .env("LOCALSMITH_HOME", &home.0)
        .env("HF_HUB_CACHE", home.0.join("hf"))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let out = load(&mut load_command);
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1));
    assert!(text.contains("eval.lock exists, so no model is loaded"), "{text}");
}

#[test]
fn a_sent_message_is_picked_up_and_says_why_it_failed_without_a_model() {
    let home = Tmp::new("worker");
    let mut core = Core::start(&home.0);
    core.ask(json!({"id": 1, "ask": "chat.create", "text": "Hello"}));
    let pid = core.child.id();
    let guard = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(10)); // fails rather than hangs if no task event comes
        let _ = Command::new("/bin/kill").arg(pid.to_string()).status();
    });
    let end = loop {
        let e = match core.events.pop() {
            Some(e) => e,
            None => core.read(),
        };
        if e["event"] == "task" && e["state"] != "loading" {
            break e;
        }
    };
    assert_eq!(end["state"], "failed", "{end}");
    assert_eq!(end["why"], "inkling-2-mini wasn't found on this Mac");
    let stop = core.ask(json!({"id": 2, "ask": "task.stop", "all": true}));
    assert_eq!(stop, json!({"id": 2, "ok": {}}));
    assert_eq!(core.close().0, 0);
    drop(guard); // left to finish; the core has gone
}

/// Runs the `load` command to the end, started under the lock.
fn load(command: &mut Command) -> std::process::Output {
    let started = starting();
    let child = command.spawn().unwrap();
    drop(started);
    child.wait_with_output().unwrap()
}

/// Every file under a folder, with its bytes, permissions and times, links as links.
fn snapshot(root: &Path) -> Vec<(String, Vec<u8>, u32, i64, i64)> {
    use std::os::unix::fs::MetadataExt;
    let mut all = vec![];
    let mut todo = vec![root.to_path_buf()];
    while let Some(dir) = todo.pop() {
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            let (p, m) = (e.path(), e.path().symlink_metadata().unwrap());
            let bytes = if m.is_file() { std::fs::read(&p).unwrap() } else { vec![] };
            if m.is_dir() {
                todo.push(p.clone());
            }
            let link = std::fs::read_link(&p).map(|l| l.display().to_string()).unwrap_or_default();
            all.push((format!("{} {link}", p.display()), bytes, m.mode(), m.mtime(), m.mtime_nsec()));
        }
    }
    all.sort();
    all
}

/// F7: a project is looked at, added with its notes approved, given a chat, and removed; every
/// file in it is the same, byte for byte, and its chat moves to Recents.
#[test]
fn removing_a_project_leaves_every_file_identical_and_moves_its_chats_to_recents() {
    let (home, folder) = (Tmp::new("f7"), Tmp::new("f7-project"));
    let root = folder.0.join("orderledger");
    std::fs::create_dir_all(root.join("src")).unwrap();
    for (f, s) in [
        ("AGENTS.md", "Use tabs."),
        ("Makefile", "test:\n\ttrue\n"),
        (".env", "KEY=pelican"),
        ("src/cart.py", "x = 1\n"),
    ] {
        std::fs::write(root.join(f), s).unwrap();
    }
    std::os::unix::fs::symlink(home.0.join("hf"), root.join("models")).unwrap();
    let before = snapshot(&root);
    let mut core = Core::start(&home.0);
    std::fs::create_dir_all(home.0.join("mine")).unwrap();
    let inside = core.ask(json!({"id": 9, "ask": "project.add", "path": home.0.join("mine").to_str().unwrap()}));
    assert!(inside["err"]["text"].as_str().unwrap().contains("Localsmith's own data"), "{inside}");
    let path = root.to_str().unwrap();
    let look = core.ask(json!({"id": 1, "ask": "project.add", "path": path}));
    let found = &look["ok"]["look"];
    assert_eq!(found["control"], json!(["AGENTS.md", "Makefile"]), "{look}");
    assert_eq!((found["secrets"].clone(), found["links_out"].clone()), (json!([".env"]), json!(["models"])));
    assert!(!look.to_string().contains("pelican"), "a secret's contents are never read");
    let hash = found["notes"]["hash"].clone();
    let added = core.ask(json!({"id": 2, "ask": "project.add", "path": path, "save": true, "notes": hash}));
    let project = added["ok"]["project"]["project"].clone();
    assert_eq!(added["ok"]["project"]["notes"], "on", "{added}");
    let made = core.ask(json!({"id": 3, "ask": "chat.create", "text": "Fix the cart", "project": project}));
    let list = core.ask(json!({"id": 4, "ask": "chat.list"}));
    assert_eq!(list["ok"]["chats"][0]["project"], project, "{list}");
    loop {
        let e = core.read(); // without a model the task fails; then the project may be removed
        if e["event"] == "task" && e["state"] == "failed" {
            break;
        }
    }
    let gone = core.ask(json!({"id": 5, "ask": "project.remove", "project": project}));
    assert_eq!(gone, json!({"id": 5, "ok": {}}));
    let list = core.ask(json!({"id": 6, "ask": "chat.list"}));
    assert_eq!(list["ok"]["projects"], json!([]));
    assert_eq!(list["ok"]["chats"][0]["chat"], made["ok"]["chat"]);
    assert!(list["ok"]["chats"][0].get("project").is_none_or(|p| p.is_null()), "{list}");
    assert_eq!(core.close().0, 0);
    assert_eq!(snapshot(&root), before, "every file the same, byte for byte, times included");
}

/// F7: a Recents chat moves into a project; no chat starts in a project whose folder is gone.
#[test]
fn a_chat_moves_into_a_project_and_none_starts_in_a_missing_one() {
    let (home, folder) = (Tmp::new("f7b"), Tmp::new("f7b-project"));
    let root = folder.0.join("shop");
    std::fs::create_dir_all(&root).unwrap();
    let mut core = Core::start(&home.0);
    let added = core.ask(json!({"id": 1, "ask": "project.add", "path": root.to_str().unwrap(), "save": true}));
    let project = added["ok"]["project"]["project"].clone();
    let made = core.ask(json!({"id": 2, "ask": "chat.create", "text": "Hi"}));
    loop {
        let e = core.read(); // without a model the task fails; then the chat may move
        if e["event"] == "task" && e["state"] == "failed" {
            break;
        }
    }
    let moved = core.ask(json!({"id": 3, "ask": "chat.set", "chat": made["ok"]["chat"], "project": project}));
    assert_eq!(moved, json!({"id": 3, "ok": {}}));
    let list = core.ask(json!({"id": 4, "ask": "chat.list"}));
    assert_eq!(list["ok"]["chats"][0]["project"], project, "{list}");
    assert_eq!(list["ok"]["chats"][0]["mode"], "manual", "new chats start in Manual");
    let planned =
        core.ask(json!({"id": 7, "ask": "chat.create", "text": "Plan it", "project": project, "mode": "plan"}));
    let list = core.ask(json!({"id": 8, "ask": "chat.list"}));
    let made = list["ok"]["chats"].as_array().unwrap().iter().find(|c| c["chat"] == planned["ok"]["chat"]).cloned();
    assert_eq!(made.unwrap()["mode"], "plan", "made in the mode you chose: {list}");
    std::fs::rename(&root, folder.0.join("moved")).unwrap();
    let list = core.ask(json!({"id": 5, "ask": "chat.list"}));
    assert_eq!(list["ok"]["projects"][0]["missing"], true, "{list}");
    let refused = core.ask(json!({"id": 6, "ask": "chat.create", "text": "Hi", "project": project}));
    assert!(refused["err"]["text"].as_str().unwrap().contains("missing"), "{refused}");
    assert_eq!(core.close().0, 0);
}

#[test]
fn at_opening_undo_copies_no_chat_or_record_names_are_removed() {
    let home = Tmp::new("tidy");
    std::fs::create_dir_all(home.0.join("undo/42")).unwrap();
    std::fs::write(home.0.join("undo/42/left"), "old text").unwrap();
    let mut core = Core::start(&home.0);
    core.ask(json!({"id": 1, "ask": "chat.list"}));
    core.close();
    assert!(!home.0.join("undo/42").exists(), "chat 42 doesn't exist");
}
