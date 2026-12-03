//! Drives the built core over its pipe, the way the app will, with a temporary data folder.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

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
}

impl Core {
    fn start(home: &Path) -> Core {
        let mut child = Command::new(env!("CARGO_BIN_EXE_localsmith-core"))
            .env("LOCALSMITH_HOME", home)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let input = child.stdin.take();
        let output = BufReader::new(child.stdout.take().unwrap());
        Core { child, input, output }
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

    fn ask(&mut self, v: Value) -> Value {
        self.send_raw(v.to_string().as_bytes());
        self.read()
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
    assert_eq!(core.ask(json!({"id": 1, "ask": "chat.list"})), json!({"id": 1, "ok": {"chats": []}}));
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

#[test]
fn bad_lines_are_answered_and_the_pipe_keeps_working() {
    let home = Tmp::new("bad");
    let mut core = Core::start(&home.0);
    assert_eq!(core.ask(json!({"id": 1, "ask": "files.read", "path": "x"}))["err"]["code"], "not_yet");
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
    let mut again = Core::start(&home.0);
    let opened = again.ask(json!({"id": 1, "ask": "chat.open", "chat": 1}));
    assert_eq!(opened["ok"]["messages"][0]["state"], "interrupted");
    let log = again.ask(json!({"id": 2, "ask": "log.get"}));
    assert_eq!(log["ok"]["entries"][0]["text"], "1 unfinished tasks marked interrupted");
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
