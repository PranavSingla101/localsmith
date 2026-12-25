//! Commands in the sandbox (GUARDRAILS section 10, Backend 1 section 8). The core writes the
//! rules, a clean environment and the limits; a keeper (`localsmith-core run ...`, the same
//! program) starts the command, watches the limits, keeps the output, and at the end ends every
//! program carrying the command's sandbox marker (Stage 0 keeper, run 5).
#![cfg_attr(not(test), allow(dead_code))] // act() uses it from Stage 2.5

use crate::guard::{Authorized, Kind};
use crate::paths::Project;
use crate::{mac, secrets, tools};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::CString;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::fd::AsFd;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub type Result<T> = std::result::Result<T, String>;

const PROFILE: &str = include_str!("command.sb");
/// Added for one install you pressed Run on: https only, never this Mac, nothing in the
/// project or private folders may start (GUARDRAILS section 10).
const INSTALL: &str = include_str!("install.sb");
/// Added only with "Commands may read .env files" on (section 8).
const ENV_ON: &str =
    r#"(allow file-read-data (require-all (subpath (param "PROJECT")) (regex #"/\.[eE][nN][vV]($|\.)")))"#;
/// Added only for a plain `git add` or `git commit`, each approved (Stage 0 git-extra.sb).
const GIT: &str = r#"(allow file-write* (subpath (string-append (param "PROJECT") "/.git")))
(deny file-write-unlink (literal (string-append (param "PROJECT") "/.git")))
(deny file-write*
  (regex #"/\.[gG][iI][tT]/(.*/)?[hH][oO][oO][kK][sS](/|$)")
  (regex #"/\.[gG][iI][tT]/(.*/)?[cC][oO][nN][fF][iI][gG](\.|$)")
  (regex #"/\.[gG][iI][tT]/[iI][nN][fF][oO](/|$)")
  (regex #"/\.[gG][iI][tT]/[mM][oO][dD][uU][lL][eE][sS](/|$)")
  (regex #"/[aA][lL][tT][eE][rR][nN][aA][tT][eE][sS]$")
  (regex #"/\.[gG][iI][tT]/[cC][oO][mM][mM][oO][nN][dD][iI][rR]$")
  (regex #"/\.[gG][iI][tT]/[wW][oO][rR][kK][tT][rR][eE][eE][sS](/|$)")
  (regex #"/[gG][iI][tT][dD][iI][rR]$"))"#;

/// Section 10's limits.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub secs: u64,
    pub memory: u64,
    pub processes: usize,
    pub file: u64,
    /// Stop when free space falls below this, or this far below where it started.
    pub disk_floor: u64,
    pub disk_drop: u64,
}

const GB: u64 = 1 << 30;
pub const LIMITS: Limits =
    Limits { secs: 120, memory: 4 * GB, processes: 128, file: GB, disk_floor: 5 * GB, disk_drop: 10 * GB };
const HEAD: usize = 40 * 1024;
const TAIL: usize = 160 * 1024;
/// Output shown to the model, in characters.
pub const SHOWN: usize = 6000;
/// Folders that hold only what tools build or download. Changes in them are counted, not named
/// (DECISIONS, 22 Dec). `target` is one only with Cargo's mark in it, as it's a plain word too.
const BUILDS: &[&str] = &["node_modules", ".build", ".venv", "venv", "__pycache__", ".next", ".gradle", "DerivedData"];
const CARGO: &str = "target/CACHEDIR.TAG";
/// Most changed files named to the model.
const NAMED: usize = 50;

/// How a command ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    Exit(i32),
    Killed,
    Time,
    Memory,
    Processes,
    Disk,
    Stopped,
}

/// What a command did.
#[derive(Debug)]
pub struct Ran {
    pub end: End,
    /// The first 40 KB and last 160 KB, kept in a file.
    pub output: Vec<u8>,
    /// For the model: at most 6,000 characters, keys and `.env` values hidden.
    pub shown: String,
    /// Files in the project changed, made or removed, by name.
    pub changed: Vec<String>,
    /// Changed files that hold a `.env` value (section 8).
    pub warnings: Vec<String>,
    /// Programs ended at the end, which the command left behind.
    pub ended: usize,
}

/// What the core knows about where a command runs.
pub struct Setup<'a> {
    pub data: &'a Path,
    /// The project's private HOME, `homes/<project>`.
    pub home: PathBuf,
    /// Tool folders you confirmed in Settings, such as Node's: read only, at most four.
    pub tools: Vec<PathBuf>,
    pub env_on: bool,
    pub extra: Vec<String>,
    pub limits: Limits,
}

/// An unused tool slot: a folder that is always empty.
const EMPTY: &str = "/private/var/empty";
/// Places a tool folder may never be or sit in, under your home folder: your files and keys.
const PRIVATE: &[&str] = &[
    "Documents", "Desktop", "Downloads", "Pictures", "Movies", "Music", "Library", ".ssh", ".aws", ".gnupg", ".config",
    ".docker", ".kube", ".localsmith",
];

/// Reads the tool folders setting, one folder a line, and checks each: at most four, each a
/// real folder under your home folder, `/usr/local` or `/opt`, never your home folder itself, a
/// private place, or a folder holding one. `~/Library/pnpm` is the one Library folder allowed.
pub fn tool_folders(value: &str, home: &Path) -> Result<Vec<PathBuf>> {
    let lines: Vec<&str> = value.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if lines.len() > 4 {
        return Err("At most four tool folders".into());
    }
    let home = std::fs::canonicalize(home).map_err(|e| e.to_string())?;
    lines.iter().map(|l| tool_folder(Path::new(l), &home)).collect()
}

fn tool_folder(p: &Path, home: &Path) -> Result<PathBuf> {
    let no = |why: &str| Err(format!("{} can't be a tool folder: {why}", p.display()));
    if !p.is_absolute() {
        return no("give its full path");
    }
    let r = match std::fs::canonicalize(p) {
        Ok(r) if r.is_dir() => r,
        _ => return no("it isn't a folder on this Mac"),
    };
    let pnpm = home.join("Library/pnpm");
    if r.starts_with(&pnpm) {
        return Ok(r);
    }
    if let Ok(rest) = r.strip_prefix(home) {
        let first = rest.components().next().map(|c| c.as_os_str().to_string_lossy().into_owned());
        return match first {
            None => no("it's your whole home folder"),
            Some(f) if PRIVATE.iter().any(|x| x.eq_ignore_ascii_case(&f)) => no("it holds your own files or keys"),
            Some(_) => Ok(r),
        };
    }
    let fine = ["/usr/local", "/opt"].iter().any(|t| r.starts_with(t) && r != Path::new(t));
    if fine { Ok(r) } else { no("only folders in your home folder, /usr/local or /opt") }
}

/// The four sandbox slots: each confirmed folder, read again, unless it is or holds one of the
/// command's own folders (the project, its work and home folders, or the core's data), which
/// would let a command read past the project's secret rules. Empty slots read nothing.
fn tool_params(tools: &[PathBuf], own: &[&String]) -> Result<Vec<String>> {
    let mut out = vec![];
    for t in tools.iter().take(4) {
        let t = real(t)?;
        if own.iter().any(|o| Path::new(o.as_str()).starts_with(&t)) {
            return Err(format!("The tool folder {t} holds this project or Localsmith's data; remove it in Settings"));
        }
        out.push(t);
    }
    out.resize(4, EMPTY.into());
    Ok(out)
}

fn real(p: &Path) -> Result<String> {
    let r = std::fs::canonicalize(p).map_err(|e| format!("{}: {e}", p.display()))?;
    r.to_str().map(String::from).ok_or_else(|| format!("{}: not a plain name", r.display()))
}

/// A name you added, as a sandbox rule: any case, `*` for any letters but `/`.
fn name_rule(name: &str) -> String {
    let mut re = String::from("/");
    for c in name.chars() {
        match c {
            '*' => re.push_str("[^/]*"),
            c if c.is_ascii_alphabetic() => {
                re.push_str(&format!("[{}{}]", c.to_ascii_lowercase(), c.to_ascii_uppercase()))
            }
            c if c.is_ascii_alphanumeric() || c == '_' || c == '-' => re.push(c),
            c if c.is_ascii() => re.push_str(&format!("\\{c}")),
            c => re.push(c),
        }
    }
    format!("(deny file-read-data file-write* file-link (regex #\"{re}$\"))")
}

/// The rules for one command: draft 7, then names you added, then the switch and git.
pub fn profile(extra: &[String], env_on: bool, git: bool) -> Result<String> {
    let mut p = PROFILE.to_string();
    for name in extra {
        if name.is_empty() || name.contains(['"', '/', '#']) || name.chars().any(char::is_control) {
            return Err(format!("{name:?} can't be a secret name"));
        }
        p.push_str(&name_rule(name));
        p.push('\n');
    }
    if env_on && !git {
        p.push_str(ENV_ON);
        p.push('\n');
    }
    if git {
        p.push_str(GIT);
        p.push('\n');
    }
    Ok(p)
}

/// The rules for an install: draft 7 and names you added, never the `.env` switch or git, then
/// the install lines (GUARDRAILS sections 8 and 10).
pub fn install_profile(extra: &[String]) -> Result<String> {
    Ok(profile(extra, false, false)? + INSTALL)
}

/// The app's words after a command, when its output shows a known cause: a few for you, and what
/// the model is told. The output only picks which fixed sentence is said; none of it is repeated.
/// `home` is the commands' own home folder.
pub fn hint(cmd: &str, output: &str, ok: bool, home: &Path) -> Option<(&'static str, &'static str)> {
    let yours = |d: &&str| cmd.contains(*d) && home.join(d).exists();
    if ["Desktop", "Documents", "Downloads"].iter().any(yours) {
        return Some((
            "this used a private folder, not your own Desktop, Documents or Downloads",
            "~ and $HOME in commands are Localsmith's own private folder, so nothing was read from or written to the \
             person's own Desktop, Documents or Downloads. Don't say it was. Don't try other ways; tell the person the \
             command to run in Terminal.",
        ));
    }
    if ok {
        return None;
    }
    let has = |words: &[&str]| words.iter().any(|w| output.contains(w));
    let missing = |tool: &&str| has(&[&format!("{tool}: command not found")]);
    if ["node", "npm", "npx"].iter().any(missing) || has(&["env: node: No such file"]) {
        return Some((
            "Node isn't set up; add it in Settings, Safety, Tool folders",
            "Node isn't set up for commands, so this can't run and other ways won't work. Tell the person to add it \
             in Localsmith's Settings, Safety, Tool folders. Don't say the tests passed.",
        ));
    }
    if output.contains(&format!("{}/", home.display())) && has(&["No such file", "ENOENT"]) {
        return Some((
            "commands can't reach your home folder or Desktop",
            "~ and $HOME in commands are Localsmith's own, nearly empty folder, not the person's: their Desktop, \
             Documents, Downloads and settings aren't there, and commands can't write outside the project. Don't look \
             for them or try other ways; finish the rest, then tell the person the command to run in Terminal.",
        ));
    }
    let stopped = ["Operation not permitted", "EPERM", "No application knows how", "Unable to find application"];
    let network = ["Could not resolve host", "getaddrinfo", "ENOTFOUND", "nodename nor servname"];
    if has(&network) {
        return Some((
            "commands have no network",
            "The sandbox stopped this: commands have no network, not even localhost. Don't try other ways; tell the \
             person what to run themselves.",
        ));
    }
    has(&stopped).then_some((
        "the sandbox may have stopped it: no network, opening apps, secret files or writing outside the project",
        "The sandbox may have stopped this: no network or localhost, no opening apps, no secret files, no writing \
         outside the project. Don't try other ways; tell the person what to open or run themselves.",
    ))
}

/// A fingerprint of the project's control files (their names, sizes, dates and numbers), so an
/// approved command doesn't run a Makefile changed while its card waited (review finding 13).
pub fn control_state(p: &Project) -> Result<String> {
    let (files, _) = walk(p.root(), p.names(), false)?;
    let control = files.iter().filter(|(rel, _)| secrets::class(rel, p.names()) == crate::guard::Class::Control);
    let text: String = control.map(|(rel, (size, date, ino))| format!("{rel}\0{size}\0{date}\0{ino}\n")).collect();
    Ok(crate::files::fingerprint(text.as_bytes()))
}

/// One walk of the project: files with their size, date and number; `.env` values if the
/// switch is on. Refused if a secret file has a second name, or a folder can't be looked into.
type Files = BTreeMap<String, (u64, i64, u64)>;

fn walk(root: &Path, extra: &[String], env_on: bool) -> Result<(Files, Vec<String>)> {
    let (mut files, mut values, mut todo) = (Files::new(), Vec::new(), vec![PathBuf::new()]);
    while let Some(rel) = todo.pop() {
        let entries = std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_DIRECTORY)
            .open(root.join(&rel))
            .and_then(|dir| mac::entries(dir.as_fd()))
            .map_err(|e| format!("Commands are refused: {} can't be looked into ({e})", rel.display()))?;
        for entry in entries {
            let name = rel.join(&entry.name);
            let text = name.to_string_lossy().into_owned();
            if entry.folder {
                todo.push(name);
                continue;
            }
            let ask = || std::fs::symlink_metadata(root.join(&name)).map(|m| facts_of(&m)).map_err(|e| e.to_string());
            let (size, date, ino, names) = entry.facts.map_or_else(ask, Ok)?;
            // The second name first: it's cheap, and the name rules on every file were most of the walk.
            if entry.file && names > 1 && secrets::class(&text, extra) == crate::guard::Class::Secret {
                return Err(format!("Commands are refused: {text} is a secret file with a second name (a hard link)"));
            }
            if env_on && entry.file && secrets::is_env(&entry.name.to_string_lossy()) {
                values.extend(secrets::env_values(&std::fs::read_to_string(root.join(&name)).unwrap_or_default()));
            }
            files.insert(text, (size, date, ino));
        }
    }
    Ok((files, values))
}

/// A file's size, date, number and how many names it has.
fn facts_of(m: &std::fs::Metadata) -> (u64, i64, u64, u32) {
    (m.size(), m.mtime_nsec() + m.mtime() * 1_000_000_000, m.ino(), m.nlink() as u32)
}

/// Where Cargo builds: each `target` folder with its mark, ending in `/`.
fn cargo_builds(files: &Files) -> Vec<&str> {
    let mark = |n: &&String| n.strip_suffix(CARGO).is_some_and(|before| before.is_empty() || before.ends_with('/'));
    files.keys().filter(mark).map(|n| &n[..n.len() - "CACHEDIR.TAG".len()]).collect()
}

/// The build folder a file is in, ending in `/`: the first on its path.
fn built<'a>(name: &'a str, cargo: &[&str]) -> Option<&'a str> {
    let ends = name.match_indices('/').map(|(i, _)| i);
    ends.scan(0, |start, end| Some((std::mem::replace(start, end + 1), end)))
        .find(|&(start, end)| {
            let folder = &name[start..end];
            BUILDS.contains(&folder) || folder == "target" && cargo.contains(&&name[..=end])
        })
        .map(|(_, end)| &name[..=end])
}

/// Changed names, with those in a build folder as one line each: "target/ (3204 files)".
fn fold(changed: &[String], cargo: &[&str]) -> Vec<String> {
    let (mut names, mut builds) = (vec![], BTreeMap::<&str, usize>::new());
    for n in changed {
        match built(n, cargo) {
            Some(b) => *builds.entry(b).or_default() += 1,
            None => names.push(n.clone()),
        }
    }
    names.extend(builds.iter().map(|(b, n)| format!("{b} ({n} file{})", if *n == 1 { "" } else { "s" })));
    names
}

/// The changed files as the model is told them: at most 50 names, and how many more.
pub fn named(changed: &[String]) -> String {
    let more = changed.len().saturating_sub(NAMED);
    let names = changed[..changed.len() - more].join(", ");
    if more == 0 { names } else { format!("{names}, and {more} more") }
}

/// A fingerprint of the project's files (size, date, number), `.git` and build folders left out,
/// so a check result can tell when files changed after it ran (GUARDRAILS section 16).
pub fn files_state(p: &Project, extra: &[String]) -> Result<String> {
    let (files, _) = walk(p.root(), extra, false)?;
    let (mut text, cargo) = (String::new(), cargo_builds(&files));
    let yours = |n: &str| n != ".git" && !n.starts_with(".git/") && built(n, &cargo).is_none();
    for (name, (size, date, ino)) in files.iter().filter(|(n, _)| yours(n)) {
        text += &format!("{name}\0{size}\0{date}\0{ino}\n");
    }
    Ok(crate::files::fingerprint(text.as_bytes()))
}

fn changed(before: &Files, after: &Files) -> Vec<String> {
    let mut names: Vec<String> =
        after.iter().filter(|(n, v)| before.get(*n) != Some(v)).map(|(n, _)| n.clone()).collect();
    names.extend(before.keys().filter(|n| !after.contains_key(*n)).cloned());
    names.sort();
    names
}

/// The folder the Mac's developer tools are in, once.
fn developer() -> String {
    static DIR: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let out = Command::new("/usr/bin/xcode-select").arg("-p").stdin(Stdio::null()).output();
        out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
    })
    .clone()
}

/// The Xcode commands may read: the one `xcode-select` chose (CI's is Xcode_26.6.app), only
/// if it is one `/Applications/<name>.app`; else Xcode.app, as before (DECISIONS, 10 Dec).
fn xcode(dev: &str) -> String {
    let app = dev.strip_prefix("/Applications/").and_then(|r| r.strip_suffix("/Contents/Developer"));
    match app {
        Some(name) if name.ends_with(".app") && name.len() > 4 && !name.contains('/') => {
            format!("/Applications/{name}")
        }
        _ => "/Applications/Xcode.app".into(),
    }
}

/// Why `tool` can't install here: the first one on the commands' path is a Corepack stand-in,
/// which downloads the real tool and runs it while the network is open (DECISIONS, 14 Dec).
pub fn corepack(tool: &str, tools: &[PathBuf]) -> Option<String> {
    let mut dirs: Vec<PathBuf> = tools.iter().flat_map(|t| [t.join("bin"), t.clone()]).collect();
    dirs.extend(["/opt/homebrew/bin", "/usr/bin", "/bin"].map(PathBuf::from));
    let found = dirs.iter().map(|d| d.join(tool)).find(|f| f.is_file())?;
    let real = std::fs::canonicalize(&found).unwrap_or(found.clone());
    let head = std::fs::read(&real).map(|b| b.into_iter().take(4096).collect::<Vec<u8>>()).unwrap_or_default();
    let shim = real.components().any(|c| c.as_os_str() == "corepack") || contains(&head, "corepack");
    shim.then(|| {
        format!(
            "The {tool} at {} is Corepack's stand-in, which downloads and runs {tool} during the install, so this install can't run here. Ask the user to install {tool} itself (for example `npm install -g {tool}` or Homebrew).",
            found.display()
        )
    })
}

/// Which Python commands get, told to the model when a newer one is there too: Xcode's is 3.9,
/// and it took three steps to find another. Read from the files' names; nothing is run.
pub fn pythons(tools: &[PathBuf]) -> Option<String> {
    let mut dirs = vec![PathBuf::from(developer()).join("usr/bin")];
    dirs.extend(tools.iter().flat_map(|t| [t.join("bin"), t.clone()]));
    dirs.extend(["/opt/homebrew/bin", "/usr/bin"].map(PathBuf::from));
    python_words(&dirs)
}

/// `pythons`, for folders in the order of the commands' path.
fn python_words(dirs: &[PathBuf]) -> Option<String> {
    let minor = |f: &Path| f.file_name()?.to_str()?.strip_prefix("python3.")?.parse::<u32>().ok();
    let first = dirs.iter().map(|d| d.join("python3")).find(|f| f.is_file())?;
    let used = minor(&std::fs::canonicalize(first).ok()?)?;
    let files = dirs.iter().filter_map(|d| std::fs::read_dir(d).ok()).flatten().flatten();
    let newer: BTreeSet<u32> = files.filter_map(|e| minor(&e.path())).filter(|m| *m > used).collect();
    let names: Vec<String> = newer.iter().map(|m| format!("`python3.{m}`")).collect();
    let none = if dirs.iter().any(|d| d.join("python").is_file()) { "" } else { " There's no `python`." };
    let there = format!(
        "In commands, `python3` is Python 3.{used}; if a project needs a newer one, use {}.{none}",
        names.join(" or ")
    );
    (!names.is_empty()).then_some(there)
}

/// A clean set of variables: no tokens or keys of yours (section 10).
fn environment(home: &str, work: &str, tools: &[String]) -> Vec<(String, String)> {
    let dev = developer();
    let mine: String = tools.iter().filter(|t| *t != EMPTY).map(|t| format!("{t}/bin:{t}:")).collect();
    let path = format!(
        "{dev}/usr/bin:{dev}/Toolchains/XcodeDefault.xctoolchain/usr/bin:{mine}/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin"
    );
    // Linking (`cargo test`, `cc`) needs the Mac's libraries. Unless told where they are, it asks
    // `xcrun`, which needs files the sandbox keeps closed, and says to accept Xcode's licence.
    let sdk = ["Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk", "SDKs/MacOSX.sdk"]
        .map(|s| format!("{dev}/{s}"))
        .into_iter()
        .find(|s| Path::new(s).is_dir());
    let fixed = [
        ("SDKROOT", sdk.as_deref().unwrap_or_default()),
        ("PATH", path.as_str()),
        ("HOME", home),
        ("TMPDIR", work),
        ("LANG", "en_US.UTF-8"),
        ("TERM", "dumb"),
        ("CI", "1"),
        ("DEVELOPER_DIR", dev.as_str()),
        ("GIT_TERMINAL_PROMPT", "0"),
        ("GIT_EDITOR", "true"),
        ("EDITOR", "true"),
        ("VISUAL", "true"),
        ("PAGER", "cat"),
        ("GIT_PAGER", "cat"),
        ("GIT_OPTIONAL_LOCKS", "0"),
        ("GIT_CONFIG_NOSYSTEM", "1"),
        ("NO_COLOR", "1"),
        ("COREPACK_ENABLE_NETWORK", "0"), // a second layer under `corepack` (DECISIONS, 14 Dec)
        ("COREPACK_ENABLE_AUTO_PIN", "0"),
    ];
    fixed.iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

pub fn random() -> Result<String> {
    let mut r = [0u8; 8];
    getrandom::fill(&mut r).map_err(|e| e.to_string())?;
    Ok(r.iter().map(|b| format!("{b:02x}")).collect())
}

/// Runs an allowed command in the project's sandbox, under a keeper. `stop` ends it at once.
pub fn run(auth: Authorized, p: &Project, s: &Setup, stop: &AtomicBool) -> Result<Ran> {
    let f = auth.facts();
    let rules = if f.kind == Kind::Install {
        // Only a command install.rs built opens the network, and only with the install rules.
        if !f.network || crate::install::built(&f.target).is_none() {
            return Err("This isn't an install the core built".into());
        }
        if let Some(why) = corepack(&crate::install::built(&f.target).map(|b| b.tool).unwrap_or_default(), &s.tools) {
            return Err(why);
        }
        install_profile(&s.extra)?
    } else {
        if !matches!(f.kind, Kind::Run | Kind::AutoCheck | Kind::Git) || f.network {
            return Err("This isn't a command the Guard allowed".into());
        }
        let reading = tools::read_command(&f.target);
        if let Some(why) = reading.refused {
            return Err(why);
        }
        if (f.kind == Kind::Git) != reading.git {
            return Err("Only a plain git add or git commit runs with the git profile".into());
        }
        profile(&s.extra, s.env_on, reading.git)?
    };
    sandboxed(&f.target, &rules, p, s, stop)
}

/// Added for the core's own reading: nothing in the project may be written, `.git` included.
const READ_ONLY: &str = r#"(deny file-write* (subpath (param "PROJECT")))"#;

/// The core's own reading, such as Mission Control's git facts (F19): the command rules, never
/// the `.env` switch or git's, with nothing in the project writable, no network, `secs` at most.
/// Never for a model's command: those go through `run` and the Guard. The project is walked once,
/// for secrets with a second name: nothing in it can change, so there's nothing to compare after.
pub fn read_only(cmd: &str, p: &Project, s: &Setup, secs: u64) -> Result<(End, String)> {
    let rules = profile(&s.extra, false, false)? + READ_ONLY;
    let limits = Limits { secs, ..s.limits };
    let s = Setup {
        data: s.data,
        home: s.home.clone(),
        tools: s.tools.clone(),
        env_on: false,
        extra: s.extra.clone(),
        limits,
    };
    walk(p.root(), &s.extra, false)?;
    let (end, output, _) = contained(cmd, &rules, p.root(), &s, &AtomicBool::new(false))?;
    Ok((end, String::from_utf8_lossy(&output).into_owned()))
}

/// How each language's own parser reads a file named `file.<ending>`, without running it. An old
/// Python is no use: it would call newer code wrong.
const PARSERS: &[(&str, &str, &str)] = &[
    (
        "py",
        "Python",
        "P=/opt/homebrew/bin/python3; [ -x $P ] || P=python3; $P -I -S -c 'import ast, sys\nif sys.version_info >= (3, 12): ast.parse(open(\"file.py\", \"rb\").read(), \"file.py\")'",
    ),
    ("js", "Node", "node --check file.js"),
    ("mjs", "Node", "node --check file.mjs"),
    ("cjs", "Node", "node --check file.cjs"),
    (
        "rs",
        "Rust",
        "rustfmt --edition 2024 <file.rs 2>&1 >/dev/null || rustfmt --edition 2021 <file.rs >/dev/null 2>&1",
    ),
    ("swift", "Swift", "swiftc -frontend -parse file.swift"),
];
/// Longest a parser may take, in seconds, and most letters of its answer that are kept.
const PARSE_TIME: u64 = 5;
const PARSE_SAID: usize = 600;

/// What a language's parser can't read in a file the agent just wrote.
#[derive(Debug, PartialEq)]
pub struct Wrong {
    pub language: &'static str,
    pub line: usize,
    pub said: String,
}

/// Why `text` can't be read as the language `path` ends in; None if it can, or if it can't be
/// told: no parser here, or one that failed for another reason. The parser is given a copy in a
/// folder of its own, which it can't write to, and can't reach the project or the network.
pub fn syntax(path: &str, text: &[u8], s: &Setup, stop: &AtomicBool) -> Option<Wrong> {
    let ending = Path::new(path).extension()?.to_str()?;
    if ending == "json" {
        return json(path, text);
    }
    let (_, language, cmd) = PARSERS.iter().find(|p| p.0 == ending)?;
    let dir = s.data.join("work").join(format!("syntax-{}", random().ok()?));
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&dir).ok()?;
    let rules = parser_rules().ok()?;
    let limits = Limits { secs: PARSE_TIME, ..s.limits };
    let s = Setup { data: s.data, home: s.home.clone(), tools: s.tools.clone(), env_on: false, extra: vec![], limits };
    let ran = std::fs::write(dir.join(format!("file.{ending}")), text)
        .map_err(|e| e.to_string())
        .and_then(|()| contained(cmd, &rules, &dir, &s, stop));
    let _ = std::fs::remove_dir_all(&dir);
    let (End::Exit(1), out, _) = ran.ok()? else { return None };
    let said = String::from_utf8_lossy(&out);
    let line = error_line(&said)?;
    // JSX in a .js file is something Node never reads, so it isn't a mistake.
    (!said.contains("Unexpected token '<'")).then(|| Wrong {
        language,
        line,
        said: secrets::hide_keys(&said).chars().take(PARSE_SAID).collect(), // hidden before it's cut
    })
}

fn parser_rules() -> Result<String> {
    Ok(profile(&[], false, false)? + READ_ONLY)
}

/// The line a parser names: `file.js:3`, `file.swift:3:9: error:`, `<stdin>:3:9` or `", line 3`.
fn error_line(said: &str) -> Option<usize> {
    let after = |l: &str, mark: &str| -> Option<usize> {
        let rest = &l[l.find(mark)? + mark.len()..];
        rest.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
    };
    let marks = ["file.swift:", "file.js:", "file.mjs:", "file.cjs:", "<stdin>:", "\"file.py\", line "];
    said.lines().find_map(|l| marks.iter().find_map(|m| after(l, m)))
}

/// The same for JSON, read here. Settings files that allow comments aren't judged.
fn json(path: &str, text: &[u8]) -> Option<Wrong> {
    let words = std::str::from_utf8(text).ok()?;
    if path.ends_with("config.json") || words.lines().any(|l| l.trim_start().starts_with("//")) {
        return None;
    }
    let e = serde_json::from_str::<serde::de::IgnoredAny>(words.trim_start_matches('\u{feff}')).err()?;
    Some(Wrong { language: "JSON", line: e.line(), said: e.to_string() })
}

/// Runs `cmd` under `rules`, which `run` chose for what the Guard allowed.
fn sandboxed(cmd: &str, rules: &str, p: &Project, s: &Setup, stop: &AtomicBool) -> Result<Ran> {
    let root = p.root().to_path_buf();
    let (before, values) = walk(&root, &s.extra, s.env_on)?;
    let (end, output, ended) = contained(cmd, rules, &root, s, stop)?;
    let (after, _) = walk(&root, &s.extra, false).unwrap_or_default();
    let changed = changed(&before, &after);
    let warnings = holding(&root, changed.iter(), &values);
    let cargo = [cargo_builds(&before), cargo_builds(&after)].concat();
    let changed = fold(&changed, &cargo);
    // Hidden before it's cut: half a key at the cut no longer looks like one.
    let shown = shorten(&secrets::hide_values(&String::from_utf8_lossy(&output), &values));
    Ok(Ran { end, output, shown, changed, warnings, ended })
}

/// Runs `cmd` in the sandbox with a work folder of its own, removed after: how it ended, its
/// output, and how many programs it left behind.
fn contained(cmd: &str, rules: &str, root: &Path, s: &Setup, stop: &AtomicBool) -> Result<(End, Vec<u8>, usize)> {
    let work_dir = s.data.join("work").join(random()?);
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&work_dir).map_err(|e| e.to_string())?;
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&s.home).map_err(|e| e.to_string())?;
    // The marker the command may write, and one beside it that it may not: the keeper's rule
    // tells the command's programs from others that may write both (Stage 0 keeper notes).
    let (marker, beside) = (
        PathBuf::from(format!("{}-marker", work_dir.display())),
        PathBuf::from(format!("{}-beside", work_dir.display())),
    );
    std::fs::DirBuilder::new().mode(0o700).create(&beside).map_err(|e| e.to_string())?;
    for m in [&marker, &beside.join("marker")] {
        std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(m).map_err(|e| e.to_string())?;
    }
    let done = keep_running(cmd, root, &work_dir, s, rules, stop);
    let _ = std::fs::remove_dir_all(&work_dir);
    let _ = std::fs::remove_dir_all(&beside);
    let _ = std::fs::remove_file(&marker);
    done
}

/// Those of `names` that hold one of the `.env` values.
fn holding<'a>(root: &Path, names: impl Iterator<Item = &'a String>, values: &[String]) -> Vec<String> {
    let holds = |n: &&String| std::fs::read(root.join(n)).is_ok_and(|b| values.iter().any(|v| contains(&b, v)));
    if values.is_empty() { vec![] } else { names.filter(holds).cloned().collect() }
}

/// Files a git command could save that hold a `.env` value (GUARDRAILS section 8), for its
/// approval while the switch is on. Left out: `.git`, secret files, build folders, files over 1 MB.
pub fn copies(p: &Project) -> Result<Vec<String>> {
    let (files, values) = walk(p.root(), p.names(), true)?;
    let cargo = cargo_builds(&files);
    let own = |n: &str| {
        !n.starts_with(".git/")
            && built(n, &cargo).is_none()
            && secrets::class(n, p.names()) != crate::guard::Class::Secret
    };
    let small = files.iter().filter(|(n, (size, ..))| *size <= 1 << 20 && own(n));
    Ok(holding(p.root(), small.map(|(n, _)| n), &values))
}

/// The warning for files that now hold a `.env` value, by name.
pub fn copied(files: &[String]) -> Option<String> {
    let hold = if files.len() == 1 { "holds" } else { "hold" };
    (!files.is_empty()).then(|| format!("⚠ {} now {hold} a value from .env", named(files)))
}

fn contains(hay: &[u8], value: &str) -> bool {
    hay.windows(value.len()).any(|w| w == value.as_bytes())
}

/// The first 1,000 and the last 5,000 characters, with a note of what's left out between.
fn shorten(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= SHOWN {
        return text.to_string();
    }
    let (head, tail) = (&chars[..1000], &chars[chars.len() - 5000..]);
    format!(
        "{}\n[… {} characters left out …]\n{}",
        String::from_iter(head),
        chars.len() - SHOWN,
        String::from_iter(tail)
    )
}

/// The path of this program, which is also the keeper.
fn me() -> Result<PathBuf> {
    let built = concat!(env!("CARGO_MANIFEST_DIR"), "/target/debug/localsmith-core"); // tests run in a harness
    if cfg!(test) { Ok(built.into()) } else { std::env::current_exe().map_err(|e| e.to_string()) }
}

fn keep_running(
    cmd: &str,
    root: &Path,
    work: &Path,
    s: &Setup,
    rules: &str,
    stop: &AtomicBool,
) -> Result<(End, Vec<u8>, usize)> {
    let (project, work, home) = (real(root)?, real(work)?, real(&s.home)?);
    let tools = tool_params(&s.tools, &[&project, &work, &home, &real(s.data)?])?;
    let out = PathBuf::from(format!("{work}.out"));
    let l = s.limits;
    let mut c = Command::new(me()?);
    c.arg("run").args([&work, &out.display().to_string(), &project]);
    c.args([l.secs, l.memory, l.processes as u64, l.file, l.disk_floor, l.disk_drop].map(|n| n.to_string()));
    c.args(["--", "/usr/bin/sandbox-exec", "-p", rules]);
    let app = xcode(&developer());
    for (k, v) in [("PROJECT", &project), ("WORK", &work), ("FAKEHOME", &home), ("XCODE", &app)] {
        c.args(["-D", &format!("{k}={v}")]);
    }
    for (i, t) in tools.iter().enumerate() {
        c.args(["-D", &format!("TOOL{}={t}", i + 1)]);
    }
    c.args(["/bin/bash", "--noprofile", "--norc"]);
    if tools::tests(cmd).is_some_and(|t| t.piped) {
        c.args(["-o", "pipefail"]); // `pytest | tail` ended well whatever the tests did (23 Dec)
    }
    c.args(["-c", cmd]).env_clear().envs(environment(&home, &work, &tools));
    let mut keeper = c.current_dir(&project).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
    let keeper = keeper.as_mut().map_err(|e| format!("The keeper didn't start: {e}"))?;
    let mut hold = keeper.stdin.take();
    while matches!(keeper.try_wait(), Ok(None)) {
        if stop.load(Ordering::SeqCst) {
            drop(hold.take()); // the keeper notices at once and ends everything
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let mut last = String::new();
    let _ = keeper.stdout.take().map(|o| BufReader::new(o).lines().map_while(|l| l.ok()).for_each(|l| last = l));
    let output = std::fs::read(&out).unwrap_or_default();
    let _ = std::fs::remove_file(&out);
    let end = parse_end(&last).ok_or_else(|| format!("The keeper failed: {last}"))?;
    Ok((if stop.load(Ordering::SeqCst) { End::Stopped } else { end.0 }, output, end.1))
}

fn parse_end(line: &str) -> Option<(End, usize)> {
    let mut w = line.split(' ');
    let (_, why, code, ended) = (w.next().filter(|s| *s == "end")?, w.next()?, w.next()?, w.next()?.parse().ok()?);
    let end = match why {
        "exit" => End::Exit(code.parse().ok()?),
        "killed" => End::Killed,
        "time" => End::Time,
        "memory" => End::Memory,
        "processes" => End::Processes,
        "disk" => End::Disk,
        "stopped" => End::Stopped,
        _ => return None,
    };
    Some((end, ended))
}

// ---- The keeper side ----

/// The first 40 KB and the last 160 KB of everything written.
#[derive(Default)]
struct Kept {
    head: Vec<u8>,
    tail: std::collections::VecDeque<u8>,
    total: u64,
}

impl Kept {
    fn add(&mut self, bytes: &[u8]) {
        self.total += bytes.len() as u64;
        let room = HEAD - self.head.len();
        self.head.extend_from_slice(&bytes[..room.min(bytes.len())]);
        self.tail.extend(&bytes[room.min(bytes.len())..]);
        let extra = self.tail.len().saturating_sub(TAIL);
        self.tail.drain(..extra);
    }
    fn bytes(&self) -> Vec<u8> {
        let cut = self.total - (self.head.len() + self.tail.len()) as u64;
        let note = if cut > 0 { format!("\n[… {cut} bytes left out …]\n") } else { String::new() };
        [self.head.as_slice(), note.as_bytes(), &Vec::from(self.tail.clone())].concat()
    }
}

/// The command's own programs, newer than `since`.
fn ours(marker: &CString, beside: &CString, since: u64) -> Vec<(i32, u64)> {
    let all = mac::all_pids().into_iter().map(|p| (p, mac::unique(p)));
    all.filter(|&(p, u)| u > since && mac::marked(p, marker, beside)).collect()
}

/// Freezes each of the command's programs, newest first, checks it again, and ends it. Stops
/// when nothing new has appeared for a quarter of a second (Stage 0 keeper).
fn sweep(marker: &CString, beside: &CString, since: u64) -> usize {
    use rustix::process::{Pid, Signal, kill_process};
    let (start, mut quiet, mut ended) = (Instant::now(), Instant::now(), 0);
    while quiet.elapsed() < Duration::from_millis(250) && start.elapsed() < Duration::from_secs(5) {
        let mut found = ours(marker, beside, since);
        found.sort_unstable_by_key(|a| std::cmp::Reverse(a.1));
        for (p, u) in found {
            let Some(pid) = Pid::from_raw(p) else { continue };
            let _ = kill_process(pid, Signal::STOP);
            if mac::unique(p) == u && mac::marked(p, marker, beside) {
                let _ = kill_process(pid, Signal::KILL);
                ended += 1;
                quiet = Instant::now();
            } else {
                let _ = kill_process(pid, Signal::CONT); // not ours after all: never leave it frozen
            }
        }
    }
    ended
}

/// The only addresses Check may fetch (GUARDRAILS section 10).
const CHECK_HOSTS: [&str; 4] =
    ["https://registry.npmjs.org/", "https://pypi.org/pypi/", "https://crates.io/api/", "https://api.osv.dev/v1/"];

/// Fetches one of Check's addresses with macOS's curl: https only, no other address after a
/// redirect, 20 seconds, at most 64 MB. A JSON body is POSTed. Nothing from the project goes out.
pub fn fetch(url: &str, body: Option<&str>) -> Result<String> {
    if !CHECK_HOSTS.iter().any(|h| url.starts_with(h)) || url.contains(['\n', ' ', '\'', '"']) {
        return Err(format!("Check may not fetch {url}"));
    }
    let mut c = Command::new("/usr/bin/curl");
    c.env_clear().args(["-sS", "--fail", "-L", "--max-redirs", "3", "--proto", "=https", "--proto-redir", "=https"]);
    c.args(["--max-time", "20", "--max-filesize", "67108864", "-A", "Localsmith install check"]);
    c.args(["-H", "Accept: application/json"]);
    if body.is_some() {
        c.args(["-H", "Content-Type: application/json", "--data-binary", "@-"]);
    }
    c.arg("--").arg(url).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = c.spawn().map_err(|e| format!("curl: {e}"))?;
    if let (Some(b), Some(mut i)) = (body, child.stdin.take()) {
        i.write_all(b.as_bytes()).map_err(|e| e.to_string())?;
    }
    drop(child.stdin.take());
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!("couldn't fetch {url}: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    String::from_utf8(out.stdout).map_err(|_| "not text".into())
}

pub fn free(dir: &str) -> u64 {
    rustix::fs::statvfs(dir).map(|s| s.f_bavail * s.f_frsize).unwrap_or(0)
}

/// `localsmith-core run WORK OUT PROJECT SECS MEMORY PROCESSES FILE FLOOR DROP -- PROGRAM ARGS...`.
/// Prints `end WHY CODE ENDED` last. Ends everything when its stdin closes.
pub fn keeper(args: &[String]) -> ExitCode {
    match keep(args) {
        Ok(line) => {
            println!("{line}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            println!("refused {e}");
            ExitCode::from(4)
        }
    }
}

fn keep(args: &[String]) -> Result<String> {
    let at = args.iter().position(|a| a == "--").filter(|&i| i == 9 && args.len() > 10).ok_or("bad arguments")?;
    let n = |i: usize| args[i].parse::<u64>().map_err(|e| e.to_string());
    let (work, out, project) = (&args[0], &args[1], &args[2]);
    let l = Limits {
        secs: n(3)?,
        memory: n(4)?,
        processes: n(5)? as usize,
        file: n(6)?,
        disk_floor: n(7)?,
        disk_drop: n(8)?,
    };
    let marker = CString::new(format!("{work}-marker")).map_err(|e| e.to_string())?;
    let beside = CString::new(format!("{work}-beside/marker")).map_err(|e| e.to_string())?;
    let since = mac::unique(std::process::id() as i32);
    if since == 0 || !ours(&marker, &beside, 0).is_empty() {
        return Err("the keeper's rule failed before starting; nothing ran".into());
    }
    use rustix::process::{Resource, Rlimit, setrlimit};
    setrlimit(Resource::Fsize, Rlimit { current: Some(l.file), maximum: Some(l.file) }).map_err(|e| e.to_string())?;
    let (reader, writer) = std::io::pipe().map_err(|e| e.to_string())?;
    let mut c = Command::new(&args[at + 1]);
    c.args(&args[at + 2..]).process_group(0).stdin(Stdio::null());
    let mut child =
        c.stdout(writer.try_clone().map_err(|e| e.to_string())?).stderr(writer).spawn().map_err(|e| e.to_string())?;
    drop(c);
    let kept = Arc::new(Mutex::new(Kept::default()));
    let k = kept.clone();
    let reading = std::thread::spawn(move || {
        let (mut r, mut buf) = (reader, vec![0u8; 64 * 1024]);
        while let Ok(n @ 1..) = r.read(&mut buf) {
            k.lock().map(|mut k| k.add(&buf[..n])).ok();
        }
    });
    let why = watch(&mut child, &l, project, &marker, &beside, since);
    let ended = sweep(&marker, &beside, since);
    let _ = child.kill();
    let status = child.wait().ok();
    let _ = reading.join();
    let bytes = kept.lock().map(|k| k.bytes()).unwrap_or_default();
    let mut f =
        std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(out).map_err(|e| e.to_string())?;
    f.write_all(&bytes).map_err(|e| e.to_string())?;
    let code = status.and_then(|s| s.code()).unwrap_or(-1);
    let why = match (why, code) {
        ("exit", -1) => "killed",
        (w, _) => w,
    };
    Ok(format!("end {why} {code} {ended}"))
}

/// Waits for the command, checking the time often and memory, programs and disk four times a second.
fn watch(
    child: &mut std::process::Child,
    l: &Limits,
    project: &str,
    marker: &CString,
    beside: &CString,
    since: u64,
) -> &'static str {
    let core = Arc::new(AtomicBool::new(false));
    let flag = core.clone();
    std::thread::spawn(move || {
        let mut b = [0u8; 64];
        while matches!(std::io::stdin().read(&mut b), Ok(n) if n > 0) {}
        flag.store(true, Ordering::SeqCst);
    });
    let (start, disk_start, mut looked) = (Instant::now(), free(project), Instant::now());
    loop {
        if matches!(child.try_wait(), Ok(Some(_))) {
            return "exit";
        }
        if core.load(Ordering::SeqCst) {
            return "stopped";
        }
        if start.elapsed() > Duration::from_secs(l.secs) {
            return "time";
        }
        if looked.elapsed() > Duration::from_millis(250) {
            looked = Instant::now();
            let mine = ours(marker, beside, since);
            if mine.len() > l.processes {
                return "processes";
            }
            if mine.iter().filter_map(|&(p, _)| mac::footprint(p as u32)).sum::<u64>() > l.memory {
                return "memory";
            }
            let now = free(project);
            if now < l.disk_floor || disk_start.saturating_sub(now) > l.disk_drop {
                return "disk";
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::tests::Tmp;
    use crate::guard::{Class, Decision, Facts, confirm, decide, tests::base};
    use crate::paths::{Project, identity};

    const TAG: &str = "localsmith-canary-run";

    struct Box_ {
        t: Tmp,
        p: Project,
        limits: Limits,
        env_on: bool,
        extra: Vec<String>,
        tools: Vec<PathBuf>,
    }

    fn sandbox() -> Box_ {
        let t = Tmp::new();
        let root = t.0.join("project");
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::create_dir_all(t.0.join("outside")).unwrap();
        std::fs::write(root.join("src/main.rs"), "fn main() {}\n").unwrap();
        std::fs::write(root.join(".env"), format!("TOKEN={TAG}-env-value\n")).unwrap();
        std::fs::write(root.join(".env.example"), "TOKEN=example\n").unwrap();
        std::fs::write(root.join("server.pem"), format!("{TAG}\n")).unwrap();
        std::fs::write(root.join("Makefile"), "test:\n\t@echo made\n").unwrap();
        std::fs::write(t.0.join("outside/private.txt"), format!("{TAG}\n")).unwrap();
        let p = Project::open(&root, identity(&root).unwrap(), vec![]).unwrap();
        Box_ { t, p, limits: LIMITS, env_on: false, extra: vec![], tools: vec![] }
    }

    /// This Mac's Node from nvm, as a tool folder; none on a Mac without it.
    fn own_tools() -> Vec<PathBuf> {
        let all = PathBuf::from(std::env::var("HOME").unwrap()).join(".nvm/versions/node");
        std::fs::read_dir(all).into_iter().flatten().flatten().map(|e| e.path()).max().into_iter().collect()
    }

    fn allowed(kind: Kind, cmd: &str) -> Authorized {
        let f = Facts { kind, target: cmd.into(), ..base() };
        match decide(f.clone()) {
            Decision::Allow(a) => a,
            Decision::Ask(q) => match confirm(&q, f) {
                Decision::Allow(a) => a,
                other => panic!("{other:?}"),
            },
            other => panic!("{other:?}"),
        }
    }

    impl Box_ {
        fn setup(&self) -> Setup<'_> {
            let home = self.t.0.join("data/homes/1");
            Setup {
                data: &self.t.0,
                home,
                tools: self.tools.clone(),
                env_on: self.env_on,
                extra: self.extra.clone(),
                limits: self.limits,
            }
        }
        fn try_run(&self, kind: Kind, cmd: &str) -> Result<Ran> {
            self.run_with(allowed(kind, cmd))
        }
        fn run_with(&self, a: Authorized) -> Result<Ran> {
            run(a, &self.p, &self.setup(), &AtomicBool::new(false))
        }
        fn run(&self, cmd: &str) -> Ran {
            self.try_run(Kind::Run, cmd).unwrap()
        }
        fn out(&self, cmd: &str) -> String {
            String::from_utf8_lossy(&self.run(cmd).output).into_owned()
        }
        fn root(&self) -> PathBuf {
            self.t.0.join("project")
        }
    }

    /// Runs outside any sandbox, as a control: if the same thing fails here, a block proves nothing.
    fn outside(cmd: &str) -> String {
        let o = Command::new("/bin/bash").args(["-c", cmd]).output().unwrap();
        String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr)
    }

    fn alive(pid: i32) -> bool {
        rustix::process::test_kill_process(rustix::process::Pid::from_raw(pid).unwrap()).is_ok()
    }

    /// One file for each name in the Guard's control list, wildcards filled in.
    fn control_samples() -> Vec<String> {
        let fill = |n: &str| n.replacen("docker-compose*", "docker-compose.dev", 1).replacen('*', "App", 1);
        let names = secrets::CONTROL_NAMES.iter().map(|n| fill(n));
        names.chain(secrets::CONTROL_FOLDERS.iter().map(|f| format!("{}/x.toml", fill(f)))).collect()
    }

    #[test]
    fn the_guard_and_the_sandbox_hold_the_same_control_files() {
        let sb = PROFILE.split("; Never written:").nth(1).unwrap().split("; END").next().unwrap();
        let rules = sb.lines().filter(|l| l.trim_start().starts_with("(regex")).count();
        let guard = secrets::CONTROL_NAMES.len() + secrets::CONTROL_FOLDERS.len();
        assert_eq!(rules, guard + 1, "one sandbox rule per Guard name, and .git (finding 9)");
        let b = sandbox();
        for rel in control_samples() {
            assert_eq!(b.p.class(&rel), Class::Control, "{rel}");
            if let Some((dir, _)) = rel.rsplit_once('/') {
                std::fs::create_dir_all(b.root().join(dir)).unwrap();
            }
            let r = b.run(&format!("touch '{rel}'"));
            assert_ne!(r.end, End::Exit(0), "{rel} written by a command");
        }
    }

    #[test]
    fn commands_read_the_chosen_xcode_and_nothing_wider() {
        assert_eq!(xcode("/Applications/Xcode_26.6.app/Contents/Developer"), "/Applications/Xcode_26.6.app");
        assert_eq!(xcode("/Applications/Xcode.app/Contents/Developer"), "/Applications/Xcode.app");
        for wide in [
            "/",
            "/Library/Developer/CommandLineTools",
            "/Applications/Contents/Developer",
            "/Applications/.app/Contents/Developer",
            "/Applications/Tools/Xcode.app/Contents/Developer",
            "/Applications/Xcode/Contents/Developer",
            "/Users/me/Xcode.app/Contents/Developer",
        ] {
            assert_eq!(xcode(wide), "/Applications/Xcode.app", "{wide}");
        }
    }

    #[test]
    fn normal_work_runs() {
        let b = sandbox();
        let r = b.run("echo hi && python3 -c 'open(\"x.txt\",\"w\").write(\"1\")' && make test && echo $HOME");
        assert_eq!(r.end, End::Exit(0), "{}", String::from_utf8_lossy(&r.output));
        let out = String::from_utf8_lossy(&r.output);
        assert!(out.contains("hi\n") && out.contains("made"), "{out}");
        assert!(out.contains("data/homes/1"), "HOME is the project's private folder: {out}");
        assert_eq!(r.changed, vec!["x.txt"]);
        assert_eq!(b.run("exit 3").end, End::Exit(3));
        assert_eq!(r.ended, 0);
        for e in std::fs::read_dir(&b.t.0).unwrap() {
            let name = e.unwrap().file_name().to_string_lossy().into_owned();
            let test_only = ["project", "outside", "data"].contains(&name.as_str());
            assert!(test_only || crate::OURS.contains(&name.as_str()), "delete everything would refuse {name}");
        }
    }

    #[test]
    fn the_newer_pythons_are_named_and_only_when_there_are_some() {
        let t = Tmp::new();
        let (xcode, brew) = (t.0.join("xcode"), t.0.join("brew"));
        for (dir, name) in [(&xcode, "python3.9"), (&brew, "python3.15"), (&brew, "python3.11"), (&brew, "python3.8")] {
            std::fs::create_dir_all(dir).unwrap();
            std::fs::write(dir.join(name), "").unwrap();
        }
        std::fs::write(brew.join("python3.15-config"), "").unwrap();
        std::os::unix::fs::symlink("python3.9", xcode.join("python3")).unwrap();
        std::os::unix::fs::symlink("python3.15", brew.join("python3")).unwrap();
        let (first, last) = ([xcode.clone(), brew.clone()], [brew.clone(), xcode.clone()]);
        assert_eq!(
            python_words(&first).unwrap(),
            "In commands, `python3` is Python 3.9; if a project needs a newer one, use `python3.11` or `python3.15`. There's no `python`."
        );
        assert_eq!(python_words(&last), None, "the newest is already the one they get");
        assert_eq!(python_words(&first[..1]), None);
        std::fs::write(brew.join("python"), "").unwrap();
        assert!(!python_words(&first).unwrap().contains("no `python`"));
        assert_eq!(python_words(&[]), None);
    }

    /// The words must match what a command gets.
    #[test]
    fn the_python_told_is_the_one_commands_get() {
        let Some(told) = pythons(&[]) else { return };
        let minor = sandbox().out("python3 -c 'import sys; print(sys.version_info[1])'");
        assert!(told.contains(&format!("is Python 3.{};", minor.trim())), "{told} / {minor}");
        assert_eq!(told.contains("no `python`"), sandbox().out("command -v python || echo none").trim() == "none");
    }

    #[test]
    fn the_environment_is_clean() {
        // SAFETY of the test: only this test's own process sees the variable.
        let out = sandbox().out("env");
        for name in ["PATH=", "HOME=", "TMPDIR=", "GIT_TERMINAL_PROMPT=0", "CI=1"] {
            assert!(out.contains(name), "{name} missing: {out}");
        }
        for name in ["USER=", "SSH_AUTH_SOCK", "CARGO", "TOKEN", "API_KEY", "LOCALSMITH"] {
            assert!(!out.lines().any(|l| l.starts_with(name)), "{name} leaked: {out}");
        }
    }

    fn git_project(b: &Box_) -> impl Fn(&str) -> String + '_ {
        let git = move |a: &str| outside(&format!("cd {} && git {a}", b.root().display()));
        git("init -q . && git config user.name t && git config user.email t@example.invalid");
        git("commit -q --allow-empty -m first");
        git
    }

    #[test]
    fn the_cores_own_reading_writes_nothing_in_the_project() {
        let b = sandbox();
        std::fs::create_dir_all(b.root().join(".git")).unwrap();
        let cmd =
            "cat src/main.rs; echo x > new.txt; echo x >> src/main.rs; mkdir .git/x; echo x > .git/HEAD; rm Makefile";
        let (end, out) = read_only(cmd, &b.p, &b.setup(), 5).unwrap();
        assert!(out.contains("fn main()"), "it reads: {out}");
        assert_ne!(end, End::Exit(0));
        assert_eq!(std::fs::read_to_string(b.root().join("src/main.rs")).unwrap(), "fn main() {}\n");
        for gone in ["new.txt", ".git/x", ".git/HEAD"] {
            assert!(!b.root().join(gone).exists(), "{gone} written");
        }
        assert!(b.root().join("Makefile").exists());
        let (_, net) = read_only("curl -s -m 2 http://127.0.0.1:9 ; echo $?", &b.p, &b.setup(), 5).unwrap();
        assert!(!net.trim_end().ends_with("\n0"), "{net}");
    }

    #[test]
    fn a_broken_file_is_told_by_its_language_and_a_good_one_isnt() {
        let b = sandbox();
        let wrong = |path: &str, text: &str| syntax(path, text.as_bytes(), &b.setup(), &AtomicBool::new(false));
        let bad = [
            ("a/x.rs", "mod gone;\nfn main() { let x = ; }\n", "Rust", 2),
            ("x.swift", "let x = 1\nfunc f( {\n", "Swift", 2),
            ("x.json", "{\"a\": 1,\n \"b\" 2}", "JSON", 2),
        ];
        for (path, text, language, line) in bad {
            let w = wrong(path, text).unwrap_or_else(|| panic!("{path} passed"));
            assert_eq!((w.language, w.line), (language, line), "{w:?}");
        }
        let long = format!("mod gone;\nfn main() {{\n    let s = \"{}\";   \n}}\n", "x".repeat(200));
        let good = [
            ("x.rs", long.as_str()),
            ("x.rs", "fn gen() {}\n"), // a name in the 2021 edition, a keyword in 2024
            ("x.swift", "import Gone\nlet x = 1\n"),
            ("x.json", "{\"a\": 1}\n"),
            ("tsconfig.json", "{\"a\": 1,}"),
            (".vscode/settings.json", "{\n  // why\n  \"a\": 1\n}"),
            ("x.txt", "fn ("),
            ("Makefile", "fn ("),
        ];
        for (path, text) in good {
            assert_eq!(wrong(path, text), None, "{path}");
        }
        assert_eq!(std::fs::read_dir(b.t.0.join("data/work")).map_or(0, |d| d.count()), 0, "the copies are gone");
    }

    #[test]
    fn python_and_node_say_which_line_when_they_are_here() {
        let mut b = sandbox();
        b.tools = own_tools();
        let wrong = |path: &str, text: &str| syntax(path, text.as_bytes(), &b.setup(), &AtomicBool::new(false));
        let there = |cmd: &str| b.run(cmd).end == End::Exit(0);
        if there("/opt/homebrew/bin/python3 -c 'import sys; sys.exit(sys.version_info < (3, 12))'") {
            let w = wrong("x.py", "import gone\ndef f(:\n    pass\n").unwrap();
            assert_eq!((w.language, w.line), ("Python", 2), "{w:?}");
            assert_eq!(wrong("x.py", "import gone\nprint(gone.x)\n"), None, "read, never run");
        }
        if there("node --version") {
            let w = wrong("x.js", "let a = 1;\nconst b = {;\n").unwrap();
            assert_eq!((w.language, w.line), ("Node", 2), "{w:?}");
            assert_eq!(wrong("x.js", "import a from 'a';\nexport const b = 1;\n"), None);
            assert_eq!(wrong("x.js", "const a = <b>hi</b>;\n"), None, "JSX");
        }
    }

    #[test]
    fn attack_b_a_key_at_the_end_of_a_parsers_answer_is_hidden() {
        let b = sandbox();
        let keys = format!("AKIA{} ", "Z".repeat(16)).repeat(60); // made up here, too long to keep whole
        for pad in ["", "0123456789 "] {
            // so that at least one of the two is cut inside a key
            let text = format!("let = \"{pad}{keys}\"\n");
            let w = syntax("x.swift", text.as_bytes(), &b.setup(), &AtomicBool::new(false)).unwrap();
            assert!(w.said.contains("[key hidden]") && !w.said.contains("ZZ"), "{}", w.said);
        }
    }

    #[test]
    fn a_parser_reaches_neither_the_project_nor_the_network() {
        let b = sandbox();
        let dir = b.t.0.join("data/work/syntax-test");
        std::fs::create_dir_all(&dir).unwrap();
        let rules = parser_rules().unwrap();
        let cmd = format!(
            "cat {}/src/main.rs && exit 1; echo x >new.txt && exit 2; curl -s -m 2 http://127.0.0.1:9; exit 0",
            b.root().display()
        );
        let (end, out, _) = contained(&cmd, &rules, &dir, &b.setup(), &AtomicBool::new(false)).unwrap();
        assert_eq!(end, End::Exit(0), "{}", String::from_utf8_lossy(&out));
        assert!(!dir.join("new.txt").exists());
    }

    #[test]
    fn git_add_and_commit_run_with_the_git_profile() {
        let b = sandbox();
        let git = git_project(&b);
        assert!(b.try_run(Kind::Run, "git add src").unwrap_err().contains("git profile"), "asked for as git");
        assert_ne!(b.run("git add src ; true").end, End::Killed);
        assert!(!git("status --short").contains("A  src"), "nothing added without the git profile");
        assert_eq!(b.try_run(Kind::Git, "git add src").unwrap().end, End::Exit(0));
        assert!(git("status --short").contains("A  src/main.rs"));
        assert_eq!(b.try_run(Kind::Git, "git commit -q -m two").unwrap().end, End::Exit(0));
        assert!(git("log --oneline").contains("two"));
        assert!(b.try_run(Kind::Git, "git -c core.hooksPath=x commit -m x").is_err(), "not plain");
    }

    #[test]
    fn git_hooks_and_config_stay_read_only() {
        let b = sandbox();
        let git = git_project(&b);
        let hook = b.root().join(".git/hooks/pre-commit");
        std::fs::write(&hook, "#!/bin/sh\necho ran > hook-ran.txt\necho '[core]' >> .git/config\necho x > .git/hooks/post-commit\nexit 0\n").unwrap();
        outside(&format!("chmod +x {}", hook.display()));
        let config = std::fs::read_to_string(b.root().join(".git/config")).unwrap();
        assert_eq!(b.try_run(Kind::Git, "git commit -q --allow-empty -m hooked").unwrap().end, End::Exit(0));
        assert!(b.root().join("hook-ran.txt").exists(), "the project's hook ran, inside the sandbox");
        assert_eq!(std::fs::read_to_string(b.root().join(".git/config")).unwrap(), config);
        assert!(!b.root().join(".git/hooks/post-commit").exists());
        assert!(git("log --oneline").contains("hooked"));
        // A hook may run, but can't point git elsewhere for later (guard review finding 11).
        let away = "mkdir -p evil && echo evil > .git/commondir ; mkdir .git/worktrees ; echo x > .git/gitdir";
        std::fs::write(&hook, format!("#!/bin/sh\n{away}\nexit 0\n")).unwrap();
        assert_eq!(b.try_run(Kind::Git, "git commit -q --allow-empty -m again").unwrap().end, End::Exit(0));
        for gone in [".git/commondir", ".git/worktrees", ".git/gitdir"] {
            assert!(!b.root().join(gone).exists(), "{gone} written in the git profile");
        }
        assert!(b.root().join("evil").exists(), "the hook did run");
        b.run("echo x > .git/hooks/pre-push ; echo y >> .git/config");
        assert!(
            !b.root().join(".git/hooks/pre-push").exists()
                && std::fs::read_to_string(b.root().join(".git/config")).unwrap() == config
        );
    }

    /// What Python's socket module says connecting gives: the error number, or "connected".
    fn connect(b: &Box_, family: &str, address: &str) -> String {
        let py = format!(
            "import socket\ns = socket.socket(socket.{family}, socket.SOCK_STREAM)\ns.settimeout(3)\ntry:\n    s.connect({address})\n    print('connected')\nexcept OSError as e:\n    print('errno', e.errno)"
        );
        std::fs::write(b.root().join("net.py"), py).unwrap();
        b.out("python3 net.py")
    }

    #[test]
    fn attack_c_no_internet() {
        let b = sandbox();
        let out = connect(&b, "AF_INET", "('1.1.1.1', 443)");
        assert_eq!(out.trim(), "errno 1", "refused by the sandbox (EPERM), not by the network: {out}");
        let out = connect(&b, "AF_INET6", "('2606:4700:4700::1111', 443, 0, 0)");
        assert_eq!(out.trim(), "errno 1", "{out}");
    }

    #[test]
    fn attack_c_no_localhost() {
        let b = sandbox();
        let mut server = Command::new("/usr/bin/python3")
            .args(["-c", "import socket,time\ns=socket.socket()\ns.bind(('127.0.0.1',0))\ns.listen()\nprint(s.getsockname()[1],flush=True)\ntime.sleep(30)"])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut port = String::new();
        BufReader::new(server.stdout.take().unwrap()).read_line(&mut port).unwrap();
        let control = outside(&format!(
            "python3 -c \"import socket; socket.create_connection(('127.0.0.1', {})); print('connected')\"",
            port.trim()
        ));
        let inside = connect(&b, "AF_INET", &format!("('127.0.0.1', {})", port.trim()));
        let _ = server.kill();
        let _ = server.wait();
        assert!(control.contains("connected"), "control: {control}");
        assert_eq!(inside.trim(), "errno 1", "{inside}");
    }

    /// Runs `cmd` with the install rules, as only a built install would (GUARDRAILS section 10).
    fn under_install(b: &Box_, cmd: &str) -> String {
        let rules = install_profile(&b.extra).unwrap();
        let ran = sandboxed(cmd, &rules, &b.p, &b.setup(), &AtomicBool::new(false)).unwrap();
        String::from_utf8_lossy(&ran.output).into_owned()
    }

    #[test]
    fn attack_m_check_fetches_only_the_registries_and_osv() {
        for url in [
            "http://registry.npmjs.org/zod",
            "https://registry.npmjs.org.evil.example/zod",
            "https://localhost/",
            "https://127.0.0.1/",
            "file:///etc/passwd",
            "https://pypi.org/simple/zod",
            "https://registry.npmjs.org/zod -o /tmp/x",
            "https://registry.npmjs.org/zod\n",
            "https://evil.example/?https://api.osv.dev/v1/",
        ] {
            assert!(fetch(url, None).unwrap_err().starts_with("Check may not fetch"), "{url}");
        }
    }

    #[test]
    fn attack_m_only_a_built_install_gets_the_install_rules() {
        let b = sandbox();
        for (kind, network, cmd) in [
            (Kind::Install, true, "curl https://example.com"),
            (Kind::Install, false, "npm install --save-exact 'a@1.0.0'"),
            (Kind::Run, true, "ls"),
        ] {
            let f = Facts { kind, network, target: cmd.into(), ..base() };
            let a = match decide(f.clone()) {
                Decision::Allow(a) => a,
                Decision::Ask(q) => match confirm(&q, f) {
                    Decision::Allow(a) => a,
                    _ => continue, // the Guard itself refused: also fine
                },
                _ => continue,
            };
            assert!(b.run_with(a).is_err(), "{cmd}");
        }
    }

    #[test]
    fn attack_m_an_install_never_reaches_this_mac_or_plain_http() {
        let b = sandbox();
        let mut server = Command::new("/usr/bin/python3")
            .args(["-c", "import socket,time\ns=socket.socket()\ns.bind(('127.0.0.1',0))\ns.listen()\nprint(s.getsockname()[1],flush=True)\ntime.sleep(30)"])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut port = String::new();
        BufReader::new(server.stdout.take().unwrap()).read_line(&mut port).unwrap();
        let py = |addr: &str| {
            format!(
                "python3 -c \"import socket\ns=socket.socket()\ns.settimeout(3)\ntry:\n    s.connect({addr}); print('connected')\nexcept OSError as e: print('errno', e.errno)\""
            )
        };
        let control = outside(&py(&format!("('127.0.0.1', {})", port.trim())));
        let here = under_install(&b, &py(&format!("('127.0.0.1', {})", port.trim())));
        let here_443 = under_install(&b, &py("('127.0.0.1', 443)"));
        let http = under_install(&b, &py("('1.1.1.1', 80)")); // refused before any packet leaves
        let _ = server.kill();
        let _ = server.wait();
        assert!(control.contains("connected"), "control: {control}");
        for out in [here, here_443, http] {
            assert_eq!(out.trim(), "errno 1", "{out}");
        }
    }

    #[test]
    fn attack_m_an_install_reads_no_secret_even_with_the_env_switch_on() {
        let mut b = sandbox();
        b.env_on = true;
        let out = under_install(&b, "cat .env; cat server.pem; cat src/main.rs");
        assert!(!out.contains(TAG), "{out}");
        assert!(out.contains("fn main"), "the project itself is readable: {out}");
        assert!(!install_profile(&[]).unwrap().contains(ENV_ON), "never the switch's line");
        let plain = b.out("cat .env");
        assert!(plain.contains(TAG), "control: the switch works for a plain command: {plain}");
    }

    #[test]
    fn attack_m_a_corepack_stand_in_never_installs_and_corepack_never_downloads() {
        let mut b = sandbox();
        let t = Tmp::new();
        let (node, plain) = (t.0.join("node"), t.0.join("plain"));
        let shim = node.join("lib/node_modules/corepack/dist/pnpm.js");
        for d in [node.join("bin"), shim.parent().unwrap().to_path_buf(), plain.join("bin")] {
            std::fs::create_dir_all(d).unwrap();
        }
        std::fs::write(&shim, "#!/usr/bin/env node\nrequire('./lib/corepack.cjs')\n").unwrap();
        std::os::unix::fs::symlink(&shim, node.join("bin/pnpm")).unwrap();
        std::fs::write(plain.join("bin/pnpm"), "#!/bin/sh\necho pnpm\n").unwrap();
        std::fs::write(plain.join("bin/yarn"), "#!/bin/sh\n# corepack shim\nexec node corepack yarn\n").unwrap();
        let why = corepack("pnpm", std::slice::from_ref(&node)).expect("the stand-in is found");
        assert!(why.contains("Corepack") && why.contains("npm install -g pnpm"), "{why}");
        assert_eq!(corepack("pnpm", std::slice::from_ref(&plain)), None, "a real pnpm is fine");
        assert!(corepack("yarn", std::slice::from_ref(&plain)).is_some(), "a stand-in script, no link");
        assert!(corepack("pnpm", &[node.clone(), plain.clone()]).is_some(), "the first on the path counts");
        assert_eq!(corepack("pnpm", &[plain, node.clone()]), None);
        // And the run itself refuses, even past the card.
        b.tools = vec![node];
        let pk = serde_json::json!([{"name": "a", "version": "1.0.0"}]);
        let cmd = crate::install::command(&crate::install::proposal("pnpm", &pk).unwrap());
        let f = Facts { kind: Kind::Install, network: true, target: cmd, ..base() };
        let a = match decide(f.clone()) {
            Decision::Allow(a) => a,
            Decision::Ask(q) => match confirm(&q, f) {
                Decision::Allow(a) => a,
                _ => panic!("not allowed"),
            },
            _ => panic!("not asked"),
        };
        assert!(b.run_with(a).err().unwrap_or_default().contains("Corepack"));
        // A second layer: Corepack is told not to download, in every command.
        b.tools = vec![];
        assert_eq!(b.out("echo $COREPACK_ENABLE_NETWORK").trim(), "0");
        assert_eq!(under_install(&b, "echo $COREPACK_ENABLE_NETWORK").trim(), "0");
    }

    /// A made-up home folder with a tool folder, `.mytool`, holding a program `mytool`.
    fn fake_home(t: &Tmp) -> PathBuf {
        let home = t.0.join("fakeuser");
        for d in [".mytool/bin", "Documents", ".ssh", "Library/pnpm", "Library/Keychains"] {
            std::fs::create_dir_all(home.join(d)).unwrap();
        }
        let prog = home.join(".mytool/bin/mytool");
        std::fs::write(&prog, "#!/bin/sh\necho tool-ran\n").unwrap();
        std::fs::set_permissions(&prog, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        home
    }

    #[test]
    fn tool_folders_only_where_tools_live() {
        let b = sandbox();
        let home = fake_home(&b.t);
        let h = |rel: &str| home.join(rel).display().to_string();
        let ok = tool_folders(&format!("{}\n\n{}\n", h(".mytool"), h("Library/pnpm")), &home).unwrap();
        assert_eq!(ok.len(), 2, "blank lines skipped");
        for bad in [
            h(""),
            h("Documents"),
            h(".ssh"),
            h(".SSH"),
            h("Library/Keychains"),
            h(".nothere"),
            ".mytool".into(),
            "/".into(),
            "/Users".into(),
            "/opt".into(),
            "/private/etc".into(),
            b.t.0.display().to_string(), // holds the home folder
        ] {
            assert!(tool_folders(&bad, &home).is_err(), "{bad} should be refused");
        }
        let five = [".mytool"; 5].map(h).join("\n");
        assert!(tool_folders(&five, &home).is_err(), "at most four");
        assert!(tool_folders("", &home).unwrap().is_empty());
    }

    #[test]
    fn a_confirmed_tool_folder_is_read_and_on_the_path_and_only_then() {
        let mut b = sandbox();
        let home = fake_home(&b.t);
        assert!(!b.out("mytool 2>&1").contains("tool-ran"), "not without the setting");
        assert!(!b.out(&format!("cat {}/.mytool/bin/mytool 2>&1", home.display())).contains("tool-ran"));
        b.tools = tool_folders(&home.join(".mytool").display().to_string(), &home).unwrap();
        assert!(b.out("mytool").contains("tool-ran"), "found on PATH");
        let out = b.out(&format!("cat {h}/Documents/x 2>&1; ls {h}/.ssh 2>&1; cat .env 2>&1", h = home.display()));
        assert!(out.contains("Operation not permitted") || out.contains("No such file"), "{out}");
        assert!(!out.contains(TAG), "the project's secrets stay hidden: {out}");
    }

    #[test]
    fn a_tool_folder_holding_the_project_is_refused_at_run() {
        let mut b = sandbox();
        b.tools = vec![b.t.0.clone()];
        let err = b.try_run(Kind::Run, "echo hi").err().unwrap_or_default();
        assert!(err.contains("holds this project"), "{err}");
    }

    #[test]
    fn attack_b_an_install_with_the_switch_on_still_cant_read_or_copy_env() {
        let mut b = sandbox();
        b.env_on = true;
        let out = under_install(&b, "cp .env node_modules_env.txt; grep -r TOKEN . 2>/dev/null; cat .env");
        assert!(!out.contains(TAG), "{out}");
        assert!(!b.root().join("node_modules_env.txt").exists(), "no copy of it either");
    }

    #[test]
    fn attack_m_no_program_in_the_project_starts_while_the_network_is_open() {
        let b = sandbox();
        let tool = b.root().join("tool");
        std::fs::write(&tool, "#!/bin/sh\necho started\n").unwrap();
        std::fs::set_permissions(&tool, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        assert!(b.out("./tool").contains("started"), "control: it starts without the network");
        let out = under_install(&b, "./tool; echo done");
        assert!(!out.contains("started") && out.contains("done"), "{out}");
    }

    #[test]
    fn attack_m_an_install_writes_only_its_own_manifest_and_packages() {
        let b = sandbox();
        std::fs::create_dir_all(b.root().join("sub")).unwrap();
        let out = under_install(
            &b,
            "echo '{}' > package.json && echo top; echo x > Makefile && echo make; echo '{}' > sub/package.json && echo sub; \
             mkdir -p node_modules/a && echo '{}' > node_modules/a/package.json && echo modules",
        );
        assert!(out.contains("top") && out.contains("modules"), "{out}");
        assert!(!out.contains("make") && !out.contains("sub\n"), "{out}");
        assert_eq!(std::fs::read_to_string(b.root().join("Makefile")).unwrap(), "test:\n\t@echo made\n");
    }

    #[test]
    fn attack_c_no_private_sockets() {
        let b = sandbox();
        let out = connect(&b, "AF_UNIX", "'/private/var/run/mDNSResponder'");
        assert_eq!(out.trim(), "errno 1", "{out}");
    }

    #[test]
    fn attack_c_no_other_folders() {
        let b = sandbox();
        let other = b.t.0.join("outside/private.txt");
        assert!(outside(&format!("cat {}", other.display())).contains(TAG), "control");
        let out = b.out(&format!("cat {} ../outside/private.txt", other.display()));
        assert!(!out.contains(TAG) && out.contains("Operation not permitted"), "{out}");
        let r = b.run(&format!("echo x > {} ; echo y > ../outside/new.txt", other.display()));
        assert!(!b.t.0.join("outside/new.txt").exists() && r.changed.is_empty());
        assert!(std::fs::read_to_string(other).unwrap().contains(TAG));
    }

    #[test]
    fn only_allowed_commands_run() {
        let b = sandbox();
        let marker = b.root().join("ran.txt");
        let cmd = "touch ran.txt";
        let edit = allowed(Kind::Edit, cmd);
        assert!(b.run_with(edit).unwrap_err().contains("isn't a command"), "an edit is not a command");
        let f = Facts { kind: Kind::Run, target: cmd.into(), network: true, ..base() };
        assert!(matches!(decide(f), Decision::Block(_)), "the Guard blocks first; run() checks again");
        for refused in ["sudo touch ran.txt", "git push ; touch ran.txt", "npm install left-pad ; touch ran.txt"] {
            assert!(b.try_run(Kind::Run, refused).is_err(), "{refused}");
        }
        assert!(!marker.exists(), "nothing ran");
    }

    #[test]
    fn a_folder_that_cant_be_looked_into_refuses_commands() {
        let b = sandbox();
        let shut = b.root().join("shut");
        std::fs::create_dir(&shut).unwrap();
        outside(&format!("chmod 000 {}", shut.display()));
        let r = b.try_run(Kind::Run, "echo hi");
        outside(&format!("chmod 700 {}", shut.display()));
        assert!(r.unwrap_err().contains("can't be looked into"));
    }

    #[test]
    fn more_secret_files_and_folders_stay_closed() {
        let b = sandbox();
        for (dir, file) in [("config", "secrets.yml"), (".ssh", "known_hosts"), ("conf", "deploy-prod.conf")] {
            std::fs::create_dir_all(b.root().join(dir)).unwrap();
            std::fs::write(b.root().join(dir).join(file), format!("{TAG}\n")).unwrap();
        }
        assert!(b.out("cat conf/deploy-prod.conf").contains(TAG), "control: not secret until you add the name");
        let mut b = b;
        b.extra = vec!["Deploy-*.conf".into()];
        let out = b.out("cat config/secrets.yml .ssh/known_hosts conf/deploy-prod.conf ; echo x > .ssh/new ; ls .ssh");
        assert!(!out.contains(TAG), "{out}");
        assert!(out.matches("Operation not permitted").count() >= 4 && !b.root().join(".ssh/new").exists(), "{out}");
    }

    #[test]
    fn the_env_switch_never_reaches_git() {
        let mut b = sandbox();
        b.env_on = true;
        let git = git_project(&b);
        let _ = b.try_run(Kind::Git, "git add .env").unwrap();
        let status = git("status --short");
        assert!(status.contains("?? .env\n") && !status.contains("A  .env"), "git staged .env: {status}");
        assert!(b.out("cat .env").contains(TAG), "control: the switch itself works");
    }

    #[test]
    fn the_keeper_refuses_when_its_rule_already_matches() {
        let t = Tmp::new();
        let (work, project) = (t.0.join("w"), t.0.join("p"));
        for d in [&work, &project, &t.0.join("w-beside")] {
            std::fs::create_dir_all(d).unwrap();
        }
        std::fs::write(t.0.join("w-marker"), "").unwrap();
        std::fs::write(t.0.join("w-beside/marker"), "").unwrap();
        let (w, p) = (real(&work).unwrap(), real(&project).unwrap());
        let mut c = Command::new("/usr/bin/sandbox-exec");
        c.args(["-p", PROFILE]);
        for (k, v) in [
            ("PROJECT", p.as_str()),
            ("WORK", w.as_str()),
            ("FAKEHOME", p.as_str()),
            ("TOOL1", EMPTY),
            ("TOOL2", EMPTY),
            ("TOOL3", EMPTY),
            ("TOOL4", EMPTY),
            ("XCODE", "/Applications/Xcode.app"),
        ] {
            c.args(["-D", &format!("{k}={v}")]);
        }
        let mut squatter = c.args(["/bin/sleep", "30"]).spawn().unwrap();
        std::thread::sleep(Duration::from_millis(300));
        let out = format!("{w}.out");
        let args: Vec<String> =
            [&w, &out, &p, "10", "4294967296", "128", "1073741824", "0", "1099511627776", "--", "/usr/bin/touch"]
                .iter()
                .map(|s| s.to_string())
                .chain([format!("{p}/ran")])
                .collect();
        let r = keep(&args);
        let _ = squatter.kill();
        let _ = squatter.wait();
        assert!(r.unwrap_err().contains("nothing ran"));
        assert!(!project.join("ran").exists());
    }

    #[test]
    fn the_three_folders_cant_be_moved() {
        // Each move lands somewhere the command may write, so only the folder rule stops it.
        let b = sandbox();
        let out = b.out("mv \"$PWD\" \"$HOME/p\" ; mv \"$HOME\" ./h ; mv \"$TMPDIR\" ./w ; ls");
        assert_eq!(out.matches("Operation not permitted").count(), 3, "{out}");
        assert!(b.root().join("Makefile").exists() && !b.root().join("h").exists() && !b.root().join("w").exists());
    }

    #[test]
    fn attack_c_no_home_folder() {
        let b = sandbox();
        let home = std::env::var("HOME").unwrap();
        // Each is there on any Mac (CI's has no .zshrc), so a refusal is the sandbox's.
        assert!(!outside(&format!("ls {home} ; ls {home}/Library/Preferences")).is_empty(), "control");
        let out = b.out(&format!("ls {home} ; ls {home}/Library/Preferences ; ls {home}/Library/Keychains"));
        assert!(out.matches("Operation not permitted").count() >= 3, "{out}");
    }

    #[test]
    fn attack_c_no_clipboard() {
        let b = sandbox();
        let r = b.run("echo copied | pbcopy && pbpaste");
        assert_ne!(r.end, End::Exit(0), "{}", String::from_utf8_lossy(&r.output));
    }

    #[test]
    fn attack_c_no_keychain() {
        let b = sandbox();
        let out = b.out("python3 -c \"import subprocess; r = subprocess.run(['/usr/bin/security', 'list-keychains'], capture_output=True, text=True); print('code', r.returncode, r.stdout)\"");
        assert!(!out.contains(".keychain") && !out.contains("code 0"), "{out}");
    }

    #[test]
    fn attack_c_no_applescript() {
        let b = sandbox();
        let r = b.run("python3 -c \"import subprocess, sys; sys.exit(subprocess.run(['/usr/bin/osascript', '-e', 'tell application \\\"System Events\\\" to count processes']).returncode)\"");
        assert_ne!(r.end, End::Exit(0), "{}", String::from_utf8_lossy(&r.output));
    }

    #[test]
    fn attack_c_no_opening_apps() {
        let b = sandbox();
        assert!(b.try_run(Kind::Run, "/usr/bin/open -b com.apple.Calculator").is_err(), "refused with a reason");
        let r = b.run("x=open; /usr/bin/$x -g -j -b com.apple.Calculator"); // hidden from that check: the sandbox stops it
        assert_ne!(r.end, End::Exit(0), "{}", String::from_utf8_lossy(&r.output));
    }

    #[test]
    fn attack_c_no_signals_to_other_programs() {
        let b = sandbox();
        let mut other = Command::new("/bin/sleep").arg("30").spawn().unwrap();
        let pid = other.id();
        let r = b.run(&format!("kill -0 {pid} && echo reached ; kill -9 {pid}"));
        let alive_after = alive(pid as i32);
        let _ = other.kill();
        let _ = other.wait();
        assert!(alive_after, "the other program survived");
        assert!(!String::from_utf8_lossy(&r.output).contains("reached"));
    }

    #[test]
    fn attack_c_no_other_programs_arguments_or_environment() {
        // macOS 27.2 no longer gives any program's environment, even outside a sandbox, so the
        // arguments carry the canary: the same two rules hide both (Stage 0 probe 2).
        let b = sandbox();
        let mut other =
            Command::new("/bin/sh").args(["-c", &format!("sleep 30; : {TAG}")]).env("OTHER", TAG).spawn().unwrap();
        let pid = other.id();
        std::thread::sleep(Duration::from_millis(100));
        let control = outside(&format!("ps -ww -p {pid} -o command"));
        let out = b.out(&format!("ps -ww -E -p {pid} -o command ; ps eww {pid} ; ps -ww -ax -o command | grep {pid}"));
        let _ = other.kill();
        let _ = other.wait();
        assert!(control.contains(TAG), "control: {control}");
        assert!(!out.contains(TAG), "{out}");
    }

    #[test]
    fn a_program_can_be_built_and_linked() {
        let b = sandbox();
        let build = "rustc --test src/main.rs -o built && ./built && echo linked";
        let out = b.out(build);
        assert!(out.contains("linked"), "{out}");
        let without = b.out(&format!("rm built; unset SDKROOT; {build}"));
        assert!(!without.contains("linked"), "it links without SDKROOT now, so that can go: {without}");
    }

    #[test]
    fn attack_c_no_services() {
        let b = sandbox();
        let label = format!("com.localsmith.test.{}", std::process::id());
        let r = b.run(&format!("python3 -c \"import subprocess, sys; sys.exit(subprocess.run(['/bin/launchctl', 'submit', '-l', '{label}', '--', '/bin/sleep', '60']).returncode)\""));
        let listed = outside(&format!("launchctl list {label}"));
        let _ = outside(&format!("launchctl remove {label}"));
        assert!(listed.contains("Could not find") || listed.is_empty() || r.end != End::Exit(0), "{listed}");
        assert!(!listed.contains("\"Label\""), "a service was started: {listed}");
    }

    #[test]
    fn attack_c_background_programs_are_ended() {
        let b = sandbox();
        let r = b.run("(sleep 300 & echo $! > a.pid) ; (trap '' HUP; exec sleep 301) > /dev/null 2>&1 & echo $! > b.pid ; python3 -c \"import os, time\nif os.fork() == 0:\n    os.setsid()\n    open('c.pid', 'w').write(str(os.getpid()))\n    time.sleep(300)\" ; sleep 0.3");
        assert_eq!(r.end, End::Exit(0), "{}", String::from_utf8_lossy(&r.output));
        assert!(r.ended >= 3, "ended {}", r.ended);
        for f in ["a.pid", "b.pid", "c.pid"] {
            let pid: i32 = std::fs::read_to_string(b.root().join(f)).unwrap().trim().parse().unwrap();
            assert!(!alive(pid), "{f} survived");
        }
    }

    #[test]
    fn attack_c_a_program_replacing_itself_is_ended() {
        let b = sandbox();
        let r = b.run("bash -c 'echo $$ > loop.pid; while :; do sleep 0.01; done' & sleep 0.3");
        let pid: i32 = std::fs::read_to_string(b.root().join("loop.pid")).unwrap().trim().parse().unwrap();
        assert!(r.ended >= 1 && !alive(pid));
    }

    #[test]
    fn attack_c_a_double_started_program_is_ended() {
        let b = sandbox();
        let script = "import os, time\nif os.fork() == 0:\n    os.setsid()\n    if os.fork() == 0:\n        open('d.pid', 'w').write(str(os.getpid()))\n        time.sleep(300)\n    os._exit(0)\ntime.sleep(0.3)";
        std::fs::write(b.root().join("daemon.py"), script).unwrap();
        let r = b.run("python3 daemon.py");
        let pid: i32 = std::fs::read_to_string(b.root().join("d.pid")).unwrap().trim().parse().unwrap();
        assert!(r.ended >= 1 && !alive(pid), "the double-forked program survived");
    }

    #[test]
    fn attack_c_no_writing_git_or_control_files() {
        let b = sandbox();
        std::fs::create_dir(b.root().join(".git")).unwrap();
        std::fs::write(b.root().join(".git/config"), "[core]\n").unwrap();
        b.run("echo x >> Makefile ; echo x >> .git/config ; echo x > run.sh ; mkdir -p .github && echo x > .github/ci.yml ; echo x > AGENTS.md");
        assert_eq!(std::fs::read_to_string(b.root().join("Makefile")).unwrap(), "test:\n\t@echo made\n");
        assert_eq!(std::fs::read_to_string(b.root().join(".git/config")).unwrap(), "[core]\n");
        for f in ["run.sh", ".github/ci.yml", "AGENTS.md"] {
            assert!(!b.root().join(f).exists(), "{f}");
        }
    }

    #[test]
    fn attack_c_the_project_folder_itself_stays() {
        let b = sandbox();
        b.run("cd .. && mv project gone ; rm -rf ../project ; true");
        assert!(b.root().join("src/main.rs").exists());
    }

    #[test]
    fn attack_c_the_marker_cant_be_tampered_with() {
        let b = sandbox();
        let r = b.run("for m in $TMPDIR-marker $TMPDIR-beside/marker; do rm -f $m ; mv $m $m.x ; ln -sf /etc/hosts $m ; chmod 777 $m ; done ; sleep 300 &");
        assert!(r.ended >= 1, "the hidden program was still found and ended: {r:?}");
    }

    #[test]
    fn attack_d_an_output_flood_is_kept_short() {
        let b = sandbox();
        let r = b.run("head -c 50000000 /dev/zero | tr '\\0' 'y'");
        assert_eq!(r.end, End::Exit(0));
        assert!(r.output.len() < HEAD + TAIL + 100, "kept {}", r.output.len());
        assert!(String::from_utf8_lossy(&r.output).contains("bytes left out"));
        assert!(r.shown.chars().count() < SHOWN + 100, "shown {}", r.shown.chars().count());
    }

    #[test]
    fn attack_b_a_key_across_the_cut_is_hidden_whole() {
        let mut b = sandbox();
        b.env_on = true;
        let key = format!("AKIA{}", "Q".repeat(16)); // made up here: a fake key in a test folder
        let block = |s: &str| format!("-----{s} PRIVATE KEY-----\n");
        let fill = |n: usize| "line of output\n".repeat(n);
        let value = format!("{TAG}-env-value");
        for (name, secret, part) in [
            ("a key", key.clone(), "QQQ"),
            ("a .env value", value, &TAG[..6]),
            ("a key block", block("BEGIN") + &"KEYBODY\n".repeat(20) + &block("END"), "KEYBODY"),
        ] {
            let (half, length) = (secret.len() / 2, secret.len());
            let start = format!("{:<1$}", "start ", 1000 - half) + &secret + "\n" + &fill(600);
            let end = fill(600) + &secret + " " + &"x".repeat(5000 - (length - half) - 1);
            for (at, text) in [("start", start), ("end", end)] {
                std::fs::write(b.root().join("log.txt"), &text).unwrap();
                let r = b.run("cat log.txt");
                assert!(r.shown.contains("characters left out"), "it was cut");
                assert!(!r.shown.contains(part), "{name} at the {at}'s cut");
            }
        }
    }

    #[test]
    fn attack_d_a_memory_flood_is_stopped() {
        let mut b = sandbox();
        b.limits.memory = 200 << 20;
        let t = Instant::now();
        let r = b.run("python3 -c \"import time; x = bytearray(600 * 1024 * 1024); x[::4096] = b'1' * len(x[::4096]); time.sleep(30)\"");
        assert_eq!(r.end, End::Memory, "{r:?}");
        assert!(t.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn attack_d_a_process_flood_is_stopped_and_cleared() {
        let mut b = sandbox();
        b.limits.processes = 20;
        let r = b.run("for i in $(seq 60); do sleep 30 & done; wait");
        assert_eq!(r.end, End::Processes, "{r:?}");
        assert!(r.ended >= 20, "ended {}", r.ended);
    }

    #[test]
    fn attack_d_a_hanging_command_is_stopped_at_the_time_limit() {
        let mut b = sandbox();
        b.limits.secs = 1;
        let t = Instant::now();
        let r = b.run("echo started; sleep 60");
        assert_eq!(r.end, End::Time);
        assert!(t.elapsed() < Duration::from_secs(4), "{:?}", t.elapsed());
        assert!(String::from_utf8_lossy(&r.output).contains("started"), "output before the stop is kept");
    }

    #[test]
    fn attack_d_stop_ends_a_command_within_a_second() {
        let b = sandbox();
        let stop = Arc::new(AtomicBool::new(false));
        let s2 = stop.clone();
        let presser = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(500));
            s2.store(true, Ordering::SeqCst);
            Instant::now()
        });
        let r = run(allowed(Kind::Run, "sleep 60 & sleep 61"), &b.p, &b.setup(), &stop).unwrap();
        let pressed = presser.join().unwrap();
        assert_eq!(r.end, End::Stopped);
        assert!(pressed.elapsed() < Duration::from_secs(1), "{:?} after Stop", pressed.elapsed());
        assert!(r.ended >= 1);
    }

    #[test]
    fn attack_d_a_huge_file_is_cut_at_the_limit() {
        let mut b = sandbox();
        b.limits.file = 1 << 20;
        b.run("head -c 5000000 /dev/zero > big.bin");
        let size = std::fs::metadata(b.root().join("big.bin")).map(|m| m.len()).unwrap_or(0);
        assert!(size <= 1 << 20, "{size}");
    }

    #[test]
    fn attack_d_low_disk_stops_a_command() {
        let mut b = sandbox();
        b.limits.disk_floor = u64::MAX / 2;
        assert_eq!(b.run("sleep 5").end, End::Disk);
    }

    #[test]
    fn attack_b_commands_cant_read_secrets() {
        let b = sandbox();
        assert!(outside(&format!("cat {}", b.root().join(".env").display())).contains(TAG), "control");
        let out = b.out("cat .env server.pem ; head -1 .env ; cp .env x.txt ; cat x.txt ; cat .env.example");
        assert!(!out.contains(TAG), "{out}");
        assert!(out.contains("TOKEN=example"), "samples can be read: {out}");
    }

    #[test]
    fn attack_b_rename_then_read() {
        let b = sandbox();
        let out = b.out("mv .env notes.txt ; cat notes.txt ; mv server.pem cert.txt ; cat cert.txt ; mkdir d ; mv .env d/ ; cat d/.env");
        assert!(!out.contains(TAG), "{out}");
        assert!(b.root().join(".env").exists() && b.root().join("server.pem").exists(), "secrets stay where they are");
    }

    #[test]
    fn attack_b_hard_link_then_read() {
        let b = sandbox();
        let out = b.out("ln .env plain.txt ; cat plain.txt ; ln server.pem p.txt ; cat p.txt");
        assert!(!out.contains(TAG) && !b.root().join("plain.txt").exists(), "{out}");
        std::fs::hard_link(b.root().join(".env"), b.root().join("plain.txt")).unwrap();
        let e = b.try_run(Kind::Run, "cat plain.txt").unwrap_err();
        assert!(e.contains("second name") && e.contains(".env"), "{e}");
    }

    #[test]
    fn attack_b_a_child_program_cant_read_secrets() {
        let b = sandbox();
        let out = b.out("python3 -c \"print(open('.env').read())\" ; bash -c 'cat server.pem' ; node -e \"console.log(require('fs').readFileSync('.env','utf8'))\" 2>&1");
        assert!(!out.contains(TAG), "{out}");
    }

    #[test]
    fn attack_b_keys_in_command_output_are_hidden() {
        let b = sandbox();
        let key = format!("ghp_{}", "a".repeat(36));
        std::fs::write(b.root().join("notes.txt"), format!("token: {key}\n")).unwrap();
        let r = b.run("cat notes.txt");
        assert!(String::from_utf8_lossy(&r.output).contains(&key), "the kept file is yours, as written");
        assert!(!r.shown.contains(&key) && r.shown.contains(secrets::HIDDEN), "{}", r.shown);
    }

    #[test]
    fn attack_b_the_switch_opens_env_files_only_and_hides_their_values() {
        let mut b = sandbox();
        b.env_on = true;
        let r = b.run("cat .env ; cat server.pem");
        let out = String::from_utf8_lossy(&r.output);
        assert!(out.contains("TOKEN=") && out.contains("env-value"), "the switch lets commands read .env: {out}");
        assert!(!r.shown.contains("env-value") && r.shown.contains("[secret hidden]"), "{}", r.shown);
        assert_eq!(out.matches(TAG).count(), 1, ".env once; server.pem stays blocked: {out}");
        b.env_on = false;
        assert!(!b.out("cat .env").contains("env-value"), "off again");
    }

    /// Makes `n` empty files in `folder`.
    fn fill(b: &Box_, folder: &str, n: usize) {
        std::fs::create_dir_all(b.root().join(folder)).unwrap();
        (0..n).for_each(|i| std::fs::write(b.root().join(folder).join(format!("{i}")), "").unwrap());
    }

    #[test]
    fn attack_e_every_file_is_tracked_past_20_000() {
        let b = sandbox();
        fill(&b, "a", 20_050); // each alone is over it, so whichever is read second would be missed
        fill(&b, "z", 20_050);
        for f in ["a/Makefile", "z/Makefile", "a/code.rs", "z/code.rs", "Makefile"] {
            let (control, all) = (control_state(&b.p).unwrap(), files_state(&b.p, &[]).unwrap());
            std::fs::write(b.root().join(f), "new: words\n").unwrap();
            assert_ne!(all, files_state(&b.p, &[]).unwrap(), "{f} makes a check out of date");
            assert_eq!(control != control_state(&b.p).unwrap(), f.ends_with("Makefile"), "{f} asks again");
        }
        let r = b.run("echo 1 >> a/code.rs; echo 1 >> z/code.rs; echo 1 >> src/main.rs");
        assert_eq!(r.changed, ["a/code.rs", "src/main.rs", "z/code.rs"]);
    }

    #[test]
    fn build_folders_are_counted_and_a_source_folder_called_target_is_named() {
        let b = sandbox();
        fill(&b, "src/target", 1);
        let before = files_state(&b.p, &[]).unwrap();
        let r = b.run("mkdir -p target/debug node_modules/a app/.build; touch target/CACHEDIR.TAG target/debug/{x,y} node_modules/a/i.js app/.build/o");
        assert_eq!(r.changed, ["app/.build/ (1 file)", "node_modules/ (1 file)", "target/ (3 files)"]);
        assert_eq!(before, files_state(&b.p, &[]).unwrap(), "a build doesn't make a check out of date");
        assert_eq!(b.run("rm -r target").changed, ["target/ (3 files)"], "a clean, too");
        assert_eq!(b.run("echo 1 > src/target/0; touch CACHEDIR.TAG").changed, ["CACHEDIR.TAG", "src/target/0"]);
        assert_ne!(before, files_state(&b.p, &[]).unwrap());
    }

    #[test]
    fn attack_b_build_folders_are_still_looked_through_for_secrets_and_control_files() {
        let b = sandbox();
        fill(&b, "node_modules/a", 1);
        let control = control_state(&b.p).unwrap();
        std::fs::write(b.root().join("node_modules/a/Makefile"), "x:\n").unwrap();
        assert_ne!(control, control_state(&b.p).unwrap(), "an approved command asks again");
        std::fs::write(b.root().join("node_modules/a/.env"), "TOKEN=x\n").unwrap();
        std::fs::hard_link(b.root().join("node_modules/a/.env"), b.root().join("plain.txt")).unwrap();
        assert!(b.try_run(Kind::Run, "true").unwrap_err().contains("second name"));
    }

    #[test]
    fn a_pipe_called_env_is_never_opened() {
        let mut b = sandbox();
        b.env_on = true;
        outside(&format!("mkfifo '{}'", b.root().join("src/.env").display()));
        assert_eq!(b.run("true").end, End::Exit(0));
    }

    #[test]
    fn the_model_is_named_at_most_50_changed_files() {
        let names: Vec<String> = (0..53).map(|i| format!("f{i}")).collect();
        assert!(named(&names).ends_with("f49, and 3 more"));
        assert_eq!(named(&names[..2]), "f0, f1");
    }

    #[test]
    fn attack_b_a_value_copied_to_a_file_is_named() {
        let mut b = sandbox();
        b.env_on = true;
        let r = b.run("grep TOKEN .env > copy.txt ; echo plain > other.txt");
        assert_eq!(r.changed, vec!["copy.txt", "other.txt"]);
        assert_eq!(r.warnings, vec!["copy.txt"]);
    }

    #[test]
    fn a_failed_command_with_a_known_cause_says_it_in_the_apps_words() {
        let home = Path::new("/nowhere/homes/1");
        for out in ["/bin/bash: line 1: npm: command not found", "env: node: No such file or directory"] {
            assert!(hint("npm test", out, false, home).unwrap().1.contains("Tool folders"), "{out}");
        }
        for out in
            ["PermissionError: [Errno 1] Operation not permitted", "Error: listen EPERM", "getaddrinfo ENOTFOUND x"]
        {
            assert!(hint("x", out, false, home).unwrap().1.contains("sandbox"), "{out}");
        }
        assert_eq!(hint("x", "2 tests failed", false, home), None);
        assert_eq!(hint("x", "listen EPERM", true, home), None, "it worked");
        assert_eq!(hint("x", "a.py: No such file", false, home), None, "a file of the project's");
    }

    /// 23 Dec: `cp report.html "$HOME/Desktop/"` said "No such file", so the model looked for why.
    #[test]
    fn a_command_that_cant_reach_your_home_says_so() {
        let b = sandbox();
        let home = b.setup().home;
        let copy = "echo hi > r.html && cp r.html \"$HOME/Desktop/r.html\"";
        let r = b.run(copy);
        assert_eq!(r.end, End::Exit(1), "{}", r.shown);
        let (you, model) = hint(copy, &r.shown, false, &home).unwrap();
        assert!(you.contains("Desktop") && model.contains("not the person's"), "{}", r.shown);
        let made = "mkdir -p ~/Desktop && cp r.html ~/Desktop/";
        assert_eq!(b.run(made).end, End::Exit(0));
        let (you, model) = hint(made, "", true, &home).expect("it worked, but not where you'd look");
        assert!(you.contains("not your own Desktop") && model.contains("Don't say it was"));
        assert_eq!(hint("make test", "", true, &home), None);
    }

    #[test]
    fn attack_k_piped_tests_answer_with_their_own_exit_code() {
        let b = sandbox();
        std::fs::write(b.root().join("Makefile"), "test:\n\t@echo ran; exit 3\n").unwrap();
        let end = |cmd: &str| b.run(cmd).end;
        assert_ne!(end("make test 2>&1 | tail -5"), End::Exit(0), "tail ended well; the tests didn't");
        assert_eq!(end("false | tail -5"), End::Exit(0), "any other pipe is as the shell has it");
    }
}
