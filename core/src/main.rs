//! localsmith-core: the one Rust program behind the app. Its 24 files are listed in
//! docs/backend/0-MAP.md section 4. Started by the app with a private pipe on stdin and stdout;
//! `localsmith-core keeper ...` is the same program as a keeper, `--version` names it.

mod db;
mod keeper;
mod pipe;
mod proto;

use rustix::fs::{FlockOperation, flock};
use std::fs::{DirBuilder, File, Permissions};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::PathBuf;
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
        Some(other) => {
            eprintln!("{NAME}: unknown argument {other:?}");
            ExitCode::from(2)
        }
        None => run(),
    }
}

/// The app's data folder, only you can read it. LOCALSMITH_HOME moves it, for tests.
fn data_dir() -> Result<PathBuf, String> {
    let dir = match std::env::var_os("LOCALSMITH_HOME") {
        Some(d) => PathBuf::from(d),
        None => {
            let home = std::env::var_os("HOME").ok_or("HOME isn't set")?;
            PathBuf::from(home).join("Library/Application Support/Localsmith")
        }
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

fn run() -> ExitCode {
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
    let result = pipe::serve(&db, &dir, &mut std::io::stdin().lock(), &mut std::io::stdout().lock());
    drop(db);
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::from(1), // the app went away mid-answer; nothing more to tell it
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_line_names_the_core() {
        assert_eq!(version_line(), "localsmith-core 0.1.0");
    }
}
