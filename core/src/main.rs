//! localsmith-core: the one Rust program behind the app. Its 24 files are listed in
//! docs/backend/0-MAP.md section 4. Started by the app with a private pipe on stdin and stdout;
//! `localsmith-core keeper ...` is the same program as a keeper, `--version` names it.

mod browser;
mod db;
mod engine;
mod files;
mod guard;
mod http;
mod install;
mod keeper;
mod llama;
mod mac;
mod mission;
mod models;
mod ollama;
mod paths;
mod pipe;
mod project;
mod prompt;
mod proto;
mod queue;
mod run;
mod secrets;
mod task;
mod tools;

use rustix::fs::{FlockOperation, flock};
use std::fs::{DirBuilder, File, Permissions};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const NAME: &str = env!("CARGO_PKG_NAME");
const VERSION: &str = env!("CARGO_PKG_VERSION");

fn version_line() -> String {
    format!("{NAME} {VERSION}")
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--version") => {
            println!("{}", version_line());
            ExitCode::SUCCESS
        }
        Some("keeper") => keeper::main(&args[1..]),
        Some("run") => run::keeper(&args[1..]),
        Some("load") if args.len() == 2 => run(Some((&args[1], false))),
        Some("load") if args.len() == 3 && args[2] == "--anyway" => run(Some((&args[1], true))),
        Some("checked") if args.len() == 4 => checked(&args[1], &args[2], &args[3]),
        Some(other) => {
            eprintln!("{NAME}: unknown argument {other:?}");
            ExitCode::from(2)
        }
        None => run(None),
    }
}

/// `checked <model> <passed> <of>`: saves a model's test-task score (evals/README.md).
fn checked(model: &str, passed: &str, of: &str) -> ExitCode {
    let saved = || -> Result<bool, String> {
        let (p, o) =
            (passed.parse().map_err(|_| "passed isn't a number")?, of.parse().map_err(|_| "of isn't a number")?);
        if p > o || o == 0 {
            return Err("passed must be 0 to of, and of more than 0".into());
        }
        db::Db::open(&data_dir()?)?.0.checked(model, p, o)
    };
    match saved() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => {
            eprintln!("{NAME}: {model} isn't saved; open the model menu once first");
            ExitCode::from(1)
        }
        Err(e) => {
            eprintln!("{NAME}: {e}");
            ExitCode::from(1)
        }
    }
}

/// The app's data folder, only you can read it. LOCALSMITH_HOME moves it, for tests.
fn data_dir() -> Result<PathBuf, String> {
    let dir = match std::env::var_os("LOCALSMITH_HOME") {
        Some(d) => PathBuf::from(d),
        None => PathBuf::from(std::env::var_os("HOME").ok_or("HOME isn't set")?)
            .join("Library/Application Support/Localsmith"),
    };
    DirBuilder::new().recursive(true).mode(0o700).create(&dir).map_err(|e| e.to_string())?;
    std::fs::set_permissions(&dir, Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;
    Ok(dir)
}

/// Says why the core can't serve, as the app reads it, and exits.
fn stop(code: &str, text: &str, exit: u8) -> ExitCode {
    let refusal = proto::Refusal { id: None, code: "core", text: format!("{code}: {text}") };
    println!("{}", proto::refusal_line(&refusal));
    ExitCode::from(exit)
}

fn run(load: Option<(&str, bool)>) -> ExitCode {
    let dir = match data_dir() {
        Ok(d) => d,
        Err(e) => return stop("no_data_folder", &e, 4),
    };
    // Held until the core exits; macOS lets go of it even after a crash.
    let lock = File::options().create(true).truncate(false).write(true).open(dir.join("core.lock"));
    match lock.as_ref().map(|f| flock(f, FlockOperation::NonBlockingLockExclusive)) {
        Ok(Ok(())) => {}
        Ok(Err(_)) => return stop("already_running", "another Localsmith core is using this data folder", 3),
        Err(e) => return stop("no_lock", &e.to_string(), 4),
    }
    if !mac::no_icloud_downloads() {
        return stop("icloud", "can't turn off iCloud downloads", 4);
    }
    let (db, opened) = match db::Db::open(&dir) {
        Ok(x) => x,
        Err(e) => return stop("database", &e, 4),
    };
    if let Some(kept) = &opened.damaged {
        let event = proto::Event::Error {
            code: "database_damaged".into(),
            text: format!("The database was damaged. It was kept as {} and a new one started.", kept.display()),
            chat: None,
        };
        println!("{}", proto::line(&event).unwrap_or_default());
    }
    let _ = task::after_crash(&db).map_err(|e| db.log("crash", &format!("the after-crash check failed: {e}")));
    match files::clean(&db, true) {
        Ok(n) if n > 0 => drop(db.log("undo", &format!("{n} undo copies past 24 hours or left over removed"))),
        Err(e) => drop(db.log("undo", &format!("Couldn't clean up undo copies: {e}"))),
        _ => {}
    }
    let tidied = llama::tidy();
    if tidied > 0 {
        let _ = db.log("engine", &format!("{tidied} engine folders left by a stopped core removed"));
    }
    let out: pipe::Out = std::sync::Arc::new(std::sync::Mutex::new(std::io::stdout()));
    if let Some((key, anyway)) = load {
        return check(&db, key, anyway, &out);
    }
    let result = pipe::serve(&db, &dir, &mut std::io::stdin().lock(), &out);
    drop(db);
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::from(1), // the app went away mid-answer; nothing more to tell it
    }
}

/// `localsmith-core load MODEL [--anyway]`: loads one model as the app will, prints what was
/// measured, and unloads it. `--anyway` is your yes when it doesn't fit. For checking a real engine by hand; the app never runs it.
fn check(db: &db::Db, key: &str, anyway: bool, out: &pipe::Out) -> ExitCode {
    let mut slot = models::Slot::default();
    let mut say = |e| pipe::say(out, e);
    let loaded = task::model_list(db, None).and_then(|_| task::load(db, &mut slot, key, anyway, &mut say));
    let unloaded = slot.unload(&mut say);
    match (loaded, unloaded) {
        (Ok(m), Ok(())) => println!("{m:?}"),
        (Err(e), _) | (_, Err(e)) => return stop("load", &e, 1),
    }
    ExitCode::SUCCESS
}

/// What may be in the data folder. Anything else means it isn't ours, so nothing is deleted.
const OURS: &[&str] = &[
    "localsmith.db", "localsmith.db-wal", "localsmith.db-shm", "backup.db", "core.lock", "core.log", "outputs", "undo",
    "homes", "packages", "work", "engine",
];

fn delete_everything(dir: &Path) -> Result<(), String> {
    for entry in std::fs::read_dir(dir).map_err(|e| e.to_string())? {
        let name = entry.map_err(|e| e.to_string())?.file_name().to_string_lossy().into_owned();
        if !OURS.contains(&name.as_str()) && !name.starts_with("localsmith-damaged-") {
            return Err(format!("{} holds {name:?}, which isn't Localsmith's; nothing deleted", dir.display()));
        }
    }
    std::fs::remove_dir_all(dir).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delete_everything_takes_only_a_folder_of_localsmiths_own() {
        let t = crate::db::tests::Tmp::new();
        let dir = t.0.join("Localsmith");
        for name in OURS {
            std::fs::create_dir_all(dir.join(name)).unwrap();
        }
        std::fs::create_dir_all(dir.join("work/abc")).unwrap();
        std::fs::create_dir_all(dir.join("engine/abc")).unwrap(); // every Mac has one once a model has loaded
        delete_everything(&dir).unwrap();
        assert!(!dir.exists());
        std::fs::create_dir_all(dir.join("undo")).unwrap();
        std::fs::write(dir.join("notes.txt"), "mine").unwrap();
        assert!(delete_everything(&dir).unwrap_err().contains("isn't Localsmith's"));
        assert!(dir.join("notes.txt").exists() && dir.join("undo").exists(), "nothing deleted");
    }
}
