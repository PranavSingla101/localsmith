//! A fake `llama-server` for the core's tests: no model, the same socket, key and answers.
//! It runs in the real engine sandbox under the real keeper. A `fake.json` beside it changes
//! what it does: {"ctx": N, "die": true, "redirect": true, "model_path": "...", "peek": "/a/file"}.
//! Like llama.cpp, it reads the model and a split model's other parts beside it, by name, and a
//! helper if it's given one. A helper that holds "bad" stops it.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::time::{Duration, Instant};

fn arg(args: &[String], name: &str) -> String {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned().unwrap_or_default()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let me = std::env::current_exe().unwrap();
    let setup: Value = std::fs::read(me.with_file_name("fake.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(json!({}));
    eprintln!("fake llama-server starting");
    if setup["die"] == true {
        eprintln!("error: the model file is damaged");
        std::process::exit(1);
    }
    let key = std::fs::read_to_string(arg(&args, "--api-key-file")).unwrap().trim().to_string();
    if let Ok(dir) = std::env::var("TMPDIR") {
        let _ = std::fs::write(format!("{dir}/args.json"), json!(args).to_string()); // for the tests to check
    }
    let given = arg(&args, "--model");
    let name = given.strip_suffix(".gguf").unwrap_or(&given).to_string();
    let parts: Vec<String> = match name.rsplit_once("-00001-of-").map(|(s, c)| (s, c, c.parse::<u32>())) {
        Some((stem, count, Ok(n))) => (1..=n).map(|k| format!("{stem}-{k:05}-of-{count}.gguf")).collect(),
        _ => vec![given.clone()],
    };
    for p in &parts {
        if let Err(e) = std::fs::read(p) {
            eprintln!("failed to load model '{p}': {e}");
            std::process::exit(1);
        }
    }
    let helper = arg(&args, "--spec-draft-model");
    if !helper.is_empty() && !std::fs::read(&helper).is_ok_and(|b| b != b"bad") {
        eprintln!("failed to load the helper");
        std::process::exit(1);
    }
    if let (Some(peek), Ok(dir)) = (setup["peek"].as_str(), std::env::var("TMPDIR")) {
        let seen = if std::fs::read(peek).is_ok() { "read" } else { "denied" };
        let _ = std::fs::write(format!("{dir}/peek.txt"), seen);
    }
    let ctx = setup["ctx"].as_u64().unwrap_or_else(|| arg(&args, "--ctx-size").parse().unwrap());
    let model = setup["model_path"].as_str().map_or(arg(&args, "--model"), String::from);
    let listener = UnixListener::bind(arg(&args, "--host")).unwrap();
    let started = Instant::now();
    for c in listener.incoming().flatten() {
        let (key, model, setup) = (key.clone(), model.clone(), setup.clone());
        std::thread::spawn(move || serve(c, &key, ctx, &model, &setup, started));
    }
}

fn serve(mut c: UnixStream, key: &str, ctx: u64, model: &str, setup: &Value, started: Instant) {
    let mut r = BufReader::new(c.try_clone().unwrap());
    let (mut first, mut auth, mut len) = (String::new(), false, 0);
    r.read_line(&mut first).unwrap();
    loop {
        let mut l = String::new();
        r.read_line(&mut l).unwrap();
        if l.trim().is_empty() {
            break;
        }
        auth |= l.trim() == format!("Authorization: Bearer {key}");
        len = l.strip_prefix("Content-Length: ").map_or(len, |v| v.trim().parse().unwrap());
    }
    let mut body = vec![0; len];
    r.read_exact(&mut body).unwrap();
    let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let one =
        |status: &str, v: Value| format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\n\r\n{v}", v.to_string().len());
    let path = first.split(' ').nth(1).unwrap_or("");
    let text = match path {
        _ if setup["redirect"] == true => {
            "HTTP/1.1 302 Found\r\nLocation: http://example.com/\r\nContent-Length: 0\r\n\r\n".into()
        }
        _ if !auth => one("401 Unauthorized", json!({"error": "Invalid API Key"})),
        "/health" if started.elapsed() < Duration::from_millis(300) => one("503 Loading", json!({"status": "loading"})),
        "/health" => one("200 OK", json!({"status": "ok"})),
        "/props" => one("200 OK", json!({"default_generation_settings": {"n_ctx": ctx}, "model_path": model})),
        "/tokenize" => {
            let n = body["content"].as_str().unwrap_or("").split_whitespace().count();
            one("200 OK", json!({"tokens": (0..n).collect::<Vec<_>>()}))
        }
        // A template's own words, then each message and tool: 3, 10 and 100 words long.
        "/apply-template" if setup["no_template"] != true => {
            let many = |k: &str| body[k].as_array().map_or(0, Vec::len);
            one("200 OK", json!({"prompt": "w ".repeat(3 + 10 * many("messages") + 100 * many("tools"))}))
        }
        "/v1/chat/completions" => return stream(c, &body),
        _ => one("404 Not Found", json!({})),
    };
    let _ = c.write_all(text.as_bytes());
}

/// Thinks, says OK (or "word" over and over, slowly, when asked to "talk"), then the counts.
fn stream(mut c: UnixStream, body: &Value) {
    let talk = body["messages"][0]["content"] == "talk";
    let mut events = vec![json!({"choices": [{"delta": {"reasoning_content": "Easy."}}]})];
    let words = if talk { 200 } else { 1 };
    events.extend((0..words).map(|_| json!({"choices": [{"delta": {"content": if talk { "word " } else { "OK" }}}]})));
    events.push(json!({"choices": [{"delta": {}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 9, "completion_tokens": 2}, "timings": {"cache_n": 4, "predicted_per_second": 31.5}}));
    let _ = c.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n");
    let lines = events.iter().map(|e| format!("data: {e}\n\n")).chain([": ping\n\n".into(), "data: [DONE]\n\n".into()]);
    for l in lines {
        if talk {
            std::thread::sleep(Duration::from_millis(20));
        }
        if c.write_all(format!("{:x}\r\n{l}\r\n", l.len()).as_bytes()).is_err() {
            return;
        }
    }
    let _ = c.write_all(b"0\r\n\r\n");
}
