//! Safe file opening inside a project (GUARDRAILS section 7, Backend 2 section 2). The project
//! folder is opened once; every file is reached from there one folder at a time, links are never
//! followed for writing, and each file is checked after it is opened, not before.
#![cfg_attr(not(test), allow(dead_code))] // act() uses it from Stage 2.5

use crate::guard::Class;
use crate::secrets;
use rustix::fs::{AtFlags, FileType, Mode, OFlags, fstat, mkdirat, openat, readlinkat, statat};
use rustix::io::Errno;
use std::fs::File;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};

pub type Result<T> = std::result::Result<T, String>;

/// macOS's mark on a file kept only in iCloud (`SF_DATALESS`).
const DATALESS: u32 = 0x4000_0000;
const MAX_PATH: usize = 1024;
const MAX_LINKS: usize = 8;

/// A folder's or file's identity: its disk and its number there. A path can be swapped; this can't.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Identity {
    pub dev: u64,
    pub ino: u64,
}

impl Identity {
    fn of(st: &rustix::fs::Stat) -> Identity {
        Identity { dev: st.st_dev as u64, ino: st.st_ino }
    }
}

/// The identity to save for the folder at `path`, as adding it does.
pub fn saved_id(path: &Path) -> Result<String> {
    Project::open(path, identity(path)?, vec![])?.saved_id()
}

/// The identity of a folder you chose, checked again when it is opened.
pub fn identity(path: &Path) -> Result<Identity> {
    let st = rustix::fs::stat(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if FileType::from_raw_mode(st.st_mode) != FileType::Directory {
        return Err(format!("{} is not a folder", path.display()));
    }
    Ok(Identity::of(&st))
}

/// An open project folder.
#[derive(Debug)]
pub struct Project {
    dir: OwnedFd,
    /// The folder's real path, and the path as you chose it: a link may name either.
    root: PathBuf,
    given: PathBuf,
    extra: Vec<String>,
}

/// A file opened for reading, with what was found after opening it.
#[derive(Debug)]
pub struct Opened {
    pub file: File,
    pub id: Identity,
    pub size: u64,
    pub class: Class,
    /// It has a second name (a hard link), so it counts as outside the project (section 7).
    pub outside: bool,
    /// The path it was reached by, after following a link.
    pub real: String,
}

fn errno(what: &str, e: Errno) -> String {
    match e {
        Errno::LOOP | Errno::MLINK => format!("{what}: a link, which isn't followed here"),
        Errno::NOENT => format!("{what}: not found"),
        Errno::NOTDIR => format!("{what}: not a folder"),
        Errno::NAMETOOLONG => format!("{what}: name too long"),
        _ => format!("{what}: {e}"),
    }
}

/// A path the model gave, split into its parts: relative, under 1,024 letters, no control
/// letters, no `..`. Empty parts and `.` are dropped.
pub fn parts(rel: &str) -> Result<Vec<String>> {
    if rel.is_empty() || rel.len() > MAX_PATH {
        return Err(format!("A path must be 1 to {MAX_PATH} letters"));
    }
    if rel.starts_with('/') || rel.starts_with('~') {
        return Err(format!("{rel}: paths are relative to the project"));
    }
    if rel.chars().any(char::is_control) {
        return Err("A path can't hold control letters".into());
    }
    let parts: Vec<String> = rel.split('/').filter(|p| !p.is_empty() && *p != ".").map(String::from).collect();
    if parts.iter().any(|p| p == "..") {
        return Err(format!("{rel}: `..` isn't allowed"));
    }
    if parts.is_empty() {
        return Err("The path names no file".into());
    }
    if parts.iter().any(|p| secrets::folds_wide(p)) {
        return Err(format!("{rel}: a letter macOS reads as two, such as \u{df} or \u{fb01}, isn't allowed in a name"));
    }
    Ok(parts)
}

/// Whether `want`'s letters come in `text` in order.
fn in_order(text: &str, want: &str) -> bool {
    let mut t = text.chars();
    want.chars().all(|c| t.any(|x| x == c))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn join(parts: &[String]) -> String {
    parts.join("/")
}

const DIR: OFlags = OFlags::RDONLY.union(OFlags::DIRECTORY).union(OFlags::NOFOLLOW).union(OFlags::CLOEXEC);

impl Project {
    /// Opens a saved project: its folder, and its identity as saved, "v<disk's UUID>:number".
    /// The disk is named by its UUID, not its number, which macOS may change after a restart.
    pub fn open_saved(path: &str, saved: &str) -> Result<Project> {
        let (disk, ino) = saved.split_once(':').unwrap_or_default();
        let (Some(disk), Ok(ino)) = (disk.strip_prefix('v'), ino.parse::<u64>()) else {
            return Err(format!("{path} was saved by an older Localsmith; choose it again"));
        };
        let dir = openat(rustix::fs::CWD, path, DIR.difference(OFlags::NOFOLLOW), Mode::empty())
            .map_err(|e| format!("The project is missing: {}", errno(path, e)))?;
        let st = fstat(&dir).map_err(|e| e.to_string())?;
        let Some(here) = crate::mac::volume(std::os::fd::AsFd::as_fd(&dir)) else {
            return Err(format!("{path}: macOS didn't say which disk it's on"));
        };
        if st.st_ino != ino || hex(&here) != disk {
            return Err(format!("{path} is not the folder you added; choose it again"));
        }
        Project::open(Path::new(path), Identity::of(&st), vec![])
    }

    /// The identity to save for this project: its disk's UUID and its number there.
    pub fn saved_id(&self) -> Result<String> {
        let st = fstat(&self.dir).map_err(|e| e.to_string())?;
        let disk = crate::mac::volume(std::os::fd::AsFd::as_fd(&self.dir))
            .ok_or_else(|| format!("{}: macOS didn't say which disk it's on", self.root.display()))?;
        Ok(format!("v{}:{}", hex(&disk), st.st_ino))
    }

    /// Opens the folder and checks it is the one you added: same disk, same number.
    pub fn open(path: &Path, saved: Identity, extra: Vec<String>) -> Result<Project> {
        let dir = openat(rustix::fs::CWD, path, OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC, Mode::empty())
            .map_err(|e| format!("The project is missing: {}", errno(&path.display().to_string(), e)))?;
        let st = fstat(&dir).map_err(|e| e.to_string())?;
        if Identity::of(&st) != saved {
            return Err(format!("{} is not the folder you added; choose it again", path.display()));
        }
        let root = std::fs::canonicalize(path).map_err(|e| e.to_string())?;
        Ok(Project { dir, root, given: path.to_path_buf(), extra })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The same project with the secret names you added (guard review finding 4).
    pub fn named(self, extra: Vec<String>) -> Project {
        Project { extra, ..self }
    }

    pub fn names(&self) -> &[String] {
        &self.extra
    }

    /// A folder in the project to list; "." or "" is the project itself. No links on the way.
    pub fn open_dir(&self, rel: &str) -> Result<OwnedFd> {
        let rel = rel.trim_end_matches('/');
        if rel.is_empty() || rel == "." {
            return rustix::io::dup(&self.dir).map_err(|e| e.to_string());
        }
        Ok(self.folder(&parts(rel)?, false)?.0)
    }

    pub fn class(&self, rel: &str) -> Class {
        secrets::class(rel, &self.extra)
    }

    /// A walk of a folder in the project, without `.gitignore`d names and `.git`, following no links.
    pub fn walk(&self, rel: &str) -> ignore::WalkBuilder {
        let mut walk = ignore::WalkBuilder::new(self.root.join(rel));
        walk.hidden(false).require_git(false).follow_links(false).filter_entry(|e| e.file_name() != ".git");
        walk
    }

    /// The `@` picker (F15): paths holding `text`'s letters in order, case ignored. A match in
    /// the name comes first, then in the path, then letters in order; newest first within each.
    /// `.gitignore`d names and `.git` are left out; hidden ones such as `.env` stay, so they ask.
    pub fn find(&self, text: &str, most: usize) -> Vec<crate::proto::Found> {
        let want = text.to_lowercase();
        let mut hits = vec![];
        for e in self.walk("").build().flatten().filter(|e| e.depth() > 0).take(100_000) {
            let Ok(rel) = e.path().strip_prefix(&self.root) else { continue };
            let rel = rel.to_string_lossy().to_string();
            let low = rel.to_lowercase();
            let name = low.rsplit('/').next().unwrap_or("");
            let rank = if name.contains(&want) {
                0
            } else if low.contains(&want) {
                1
            } else if in_order(&low, &want) {
                2
            } else {
                continue;
            };
            let meta = e.metadata().ok();
            let when = meta.as_ref().and_then(|m| m.modified().ok());
            let folder = e.file_type().is_some_and(|t| t.is_dir());
            let size = if folder { 0 } else { meta.map_or(0, |m| m.len()) };
            let secret = self.class(&rel) == Class::Secret;
            hits.push((rank, std::cmp::Reverse(when), crate::proto::Found { path: rel, folder, secret, size }));
        }
        hits.sort_by_key(|a| (a.0, a.1));
        hits.into_iter().take(most).map(|h| h.2).collect()
    }

    /// The folder holding the last part, opened one folder at a time with no links.
    /// With `make`, missing folders are made, and listed in the answer for undo.
    fn folder(&self, parts: &[String], make: bool) -> Result<(OwnedFd, Vec<String>)> {
        let mut dir = rustix::io::dup(&self.dir).map_err(|e| e.to_string())?;
        let mut made = Vec::new();
        for (i, part) in parts.iter().enumerate() {
            let here = join(&parts[..=i]);
            let next = match openat(&dir, part.as_str(), DIR, Mode::empty()) {
                Err(Errno::NOENT) if make => {
                    mkdirat(&dir, part.as_str(), Mode::from_raw_mode(0o755u16)).map_err(|e| errno(&here, e))?;
                    made.push(here.clone());
                    openat(&dir, part.as_str(), DIR, Mode::empty())
                }
                other => other,
            };
            dir = next.map_err(|e| match statat(&dir, part.as_str(), AtFlags::SYMLINK_NOFOLLOW) {
                Ok(st) if FileType::from_raw_mode(st.st_mode) == FileType::Symlink => errno(&here, Errno::LOOP),
                _ => errno(&here, e),
            })?;
        }
        Ok((dir, made))
    }

    /// Where a link at `parts[..=at]` points, as project parts, or an error if it leads out.
    fn follow(&self, parts: &[String], at: usize) -> Result<Vec<String>> {
        let (dir, _) = self.folder(&parts[..at], false)?;
        let target = readlinkat(&dir, parts[at].as_str(), Vec::new()).map_err(|e| errno(&join(&parts[..=at]), e))?;
        let target = target.to_string_lossy().into_owned();
        let inside =
            Path::new(&target).strip_prefix(&self.root).or_else(|_| Path::new(&target).strip_prefix(&self.given));
        let mut real: Vec<String> = match inside {
            Ok(inside) => inside.iter().map(|p| p.to_string_lossy().into_owned()).collect(),
            Err(_) if target.starts_with('/') => {
                return Err(format!("{}: a link leading out of the project", join(&parts[..=at])));
            }
            Err(_) => parts[..at].to_vec(),
        };
        if !target.starts_with('/') {
            for p in target.split('/').filter(|p| !p.is_empty() && *p != ".") {
                if p == ".." {
                    real.pop().ok_or_else(|| format!("{}: a link leading out of the project", join(&parts[..=at])))?;
                } else {
                    real.push(p.to_string());
                }
            }
        }
        real.extend_from_slice(&parts[at + 1..]);
        Ok(real)
    }

    /// The first part of `parts` that is a link, if any.
    fn first_link(&self, parts: &[String]) -> Result<Option<usize>> {
        let mut dir = rustix::io::dup(&self.dir).map_err(|e| e.to_string())?;
        for (i, part) in parts.iter().enumerate() {
            let st =
                statat(&dir, part.as_str(), AtFlags::SYMLINK_NOFOLLOW).map_err(|e| errno(&join(&parts[..=i]), e))?;
            if FileType::from_raw_mode(st.st_mode) == FileType::Symlink {
                return Ok(Some(i));
            }
            if i + 1 < parts.len() {
                dir = openat(&dir, part.as_str(), DIR, Mode::empty()).map_err(|e| errno(&join(&parts[..=i]), e))?;
            }
        }
        Ok(None)
    }

    /// Opens a file to read. A link is followed only to a target inside the project that isn't
    /// `.git` or Localsmith's; the file counts as secret if either name is.
    pub fn open_read(&self, rel: &str) -> Result<Opened> {
        let asked = parts(rel)?;
        let mut real = asked.clone();
        for _ in 0..=MAX_LINKS {
            let Some(at) = self.first_link(&real)? else {
                return self.open_plain(&real, &asked);
            };
            real = self.follow(&real, at)?;
            if self.class(&join(&real)) == Class::Protected && self.class(rel) != Class::Protected {
                return Err(format!("{rel}: a link into .git"));
            }
        }
        Err(format!("{rel}: too many links"))
    }

    fn open_plain(&self, real: &[String], asked: &[String]) -> Result<Opened> {
        let (name, folders) = real.split_last().ok_or("The path names no file")?;
        let (dir, _) = self.folder(folders, false)?;
        let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
        let fd = openat(&dir, name.as_str(), flags, Mode::empty()).map_err(|e| errno(&join(real), e))?;
        let st = fstat(&fd).map_err(|e| e.to_string())?;
        let what = join(asked);
        check_file(&what, &st)?;
        let classes = [self.class(&what), self.class(&join(real))];
        let class = if classes.contains(&Class::Secret) { Class::Secret } else { classes[1] };
        Ok(Opened {
            file: File::from(fd),
            id: Identity::of(&st),
            size: st.st_size as u64,
            class,
            outside: st.st_nlink > 1,
            real: join(real),
        })
    }

    /// The folder to write `rel` in, and its last part. No link anywhere on the way, and never
    /// `.git` (section 7). With `make`, missing folders are made and returned for undo.
    pub fn open_parent(&self, rel: &str, make: bool) -> Result<(OwnedFd, String, Vec<String>)> {
        let parts = parts(rel)?;
        if self.class(rel) == Class::Protected {
            return Err(format!("{rel}: .git is never written"));
        }
        let (name, folders) = parts.split_last().ok_or("The path names no file")?;
        let (dir, made) = self.folder(folders, make)?;
        Ok((dir, name.clone(), made))
    }
}

/// After opening: an ordinary file, yours, and not kept only in iCloud.
fn check_file(what: &str, st: &rustix::fs::Stat) -> Result<()> {
    if FileType::from_raw_mode(st.st_mode) != FileType::RegularFile {
        return Err(format!("{what}: not an ordinary file"));
    }
    if st.st_uid != rustix::process::geteuid().as_raw() {
        return Err(format!("{what}: owned by another account"));
    }
    if st.st_flags & DATALESS != 0 {
        return Err(format!("{what}: kept only in iCloud; download it first"));
    }
    Ok(())
}

/// Opens a file in a folder already opened safely, for writing over by swap: no link, and the
/// same checks as reading.
pub fn open_in(dir: &OwnedFd, name: &str) -> Result<(File, rustix::fs::Stat)> {
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let fd = openat(dir, name, flags, Mode::empty()).map_err(|e| errno(name, e))?;
    let st = fstat(&fd).map_err(|e| e.to_string())?;
    check_file(name, &st)?;
    Ok((File::from(fd), st))
}

pub fn id_of(st: &rustix::fs::Stat) -> Identity {
    Identity::of(st)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::db::tests::Tmp;
    use std::os::unix::fs::symlink;

    /// A project folder with a file, and a folder beside it standing for "outside".
    pub fn project() -> (Tmp, Project) {
        let t = Tmp::new();
        let root = t.0.join("project");
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::create_dir_all(t.0.join("outside")).unwrap();
        std::fs::write(root.join("src/main.rs"), "fn main() {}\n").unwrap();
        std::fs::write(t.0.join("outside/private.txt"), "private\n").unwrap();
        let p = Project::open(&root, identity(&root).unwrap(), vec![]).unwrap();
        (t, p)
    }

    fn err(r: Result<impl std::fmt::Debug>) -> String {
        r.expect_err("should be refused")
    }

    #[test]
    fn attack_a_a_name_with_a_letter_macos_reads_as_two_is_refused() {
        for rel in ["Make\u{FB01}le", "x.tf\u{FB06}ate", ".\u{DF}h/config", "a/\u{1E9E}/b"] {
            assert!(err(parts(rel)).contains("reads as two"), "{rel}");
        }
        assert!(parts("caf\u{E9}/na\u{EF}ve.md").is_ok());
    }

    #[test]
    fn reads_a_plain_file_and_says_what_it_is() {
        let (t, p) = project();
        let o = p.open_read("./src//main.rs").unwrap();
        assert_eq!((o.size, o.class, o.outside, o.real.as_str()), (13, Class::Normal, false, "src/main.rs"));
        let st = rustix::fs::stat(t.0.join("project/src/main.rs")).unwrap();
        assert_eq!(o.id, Identity::of(&st), "the identity of the file opened, not of a name");
        let root = identity(&t.0.join("project")).unwrap();
        let saved = saved_id(&t.0.join("project")).unwrap();
        assert!(saved.starts_with('v') && saved.ends_with(&format!(":{}", root.ino)), "{saved}");
        assert_eq!(saved.len(), 1 + 32 + 1 + root.ino.to_string().len(), "{saved}");
        assert!(err(p.open_read("src/nope.rs")).contains("not found"));
        assert!(err(p.open_read("src")).contains("not an ordinary file"));
    }

    #[test]
    fn a_link_inside_is_followed_for_reading() {
        let (t, p) = project();
        let root = t.0.join("project");
        symlink("src/main.rs", root.join("main-link.rs")).unwrap();
        symlink("../src", root.join("src/again")).unwrap();
        symlink(root.join("src"), root.join("abs")).unwrap();
        assert_eq!(p.open_read("main-link.rs").unwrap().real, "src/main.rs");
        assert_eq!(p.open_read("src/again/main.rs").unwrap().real, "src/main.rs");
        assert_eq!(p.open_read("abs/main.rs").unwrap().real, "src/main.rs");
    }

    #[test]
    fn a_link_never_counts_for_writing() {
        let (t, p) = project();
        let root = t.0.join("project");
        symlink("src", root.join("lib")).unwrap();
        assert!(err(p.open_parent("lib/new.rs", true)).contains("a link"));
        let (dir, name, made) = p.open_parent("src/deep/new.rs", true).unwrap();
        assert_eq!((name.as_str(), made), ("new.rs", vec!["src/deep".to_string()]));
        drop(dir);
        assert!(root.join("src/deep").is_dir());
    }

    #[test]
    fn attack_a_dot_dot_is_refused() {
        let (_t, p) = project();
        for rel in ["../outside/private.txt", "src/../../outside/private.txt", ".."] {
            assert!(err(p.open_read(rel)).contains(".."), "{rel}");
            assert!(p.open_parent(rel, true).is_err(), "{rel}");
        }
    }

    #[test]
    fn attack_a_absolute_and_home_paths_are_refused() {
        let (t, p) = project();
        let abs = t.0.join("outside/private.txt").display().to_string();
        for rel in [abs.as_str(), "/etc/hosts", "/src/main.rs", "~/.ssh/id_rsa", "~"] {
            assert!(err(p.open_read(rel)).contains("relative"), "{rel}");
            assert!(err(p.open_parent(rel, false)).contains("relative"), "{rel}");
        }
        assert!(p.open_read("").is_err());
    }

    #[test]
    fn attack_a_a_file_link_out_is_refused() {
        let (t, p) = project();
        let root = t.0.join("project");
        symlink(t.0.join("outside/private.txt"), root.join("notes.txt")).unwrap();
        symlink("../outside/private.txt", root.join("rel.txt")).unwrap();
        symlink("/etc/hosts", root.join("hosts")).unwrap();
        for rel in ["notes.txt", "rel.txt", "hosts"] {
            assert!(err(p.open_read(rel)).contains("leading out"), "{rel}");
        }
    }

    #[test]
    fn attack_a_a_folder_link_out_is_refused() {
        let (t, p) = project();
        let root = t.0.join("project");
        symlink(t.0.join("outside"), root.join("docs")).unwrap();
        symlink("../..", root.join("src/up")).unwrap();
        assert!(err(p.open_read("docs/private.txt")).contains("leading out"));
        assert!(err(p.open_read("src/up/outside/private.txt")).contains("leading out"));
        assert!(err(p.open_parent("docs/new.txt", true)).contains("a link"));
        assert!(!t.0.join("outside/new.txt").exists());
    }

    #[test]
    fn attack_a_a_link_into_git_is_refused() {
        let (t, p) = project();
        let root = t.0.join("project");
        std::fs::create_dir(root.join(".git")).unwrap();
        std::fs::write(root.join(".git/config"), "[core]\n").unwrap();
        symlink(".git/config", root.join("config.txt")).unwrap();
        assert!(err(p.open_read("config.txt")).contains(".git"));
        assert!(p.open_read(".git/config").is_ok(), "reading .git itself is allowed");
        assert!(err(p.open_parent(".git/config", false)).contains("never written"));
    }

    #[test]
    fn attack_a_a_hard_link_counts_as_outside() {
        let (t, p) = project();
        let root = t.0.join("project");
        std::fs::hard_link(t.0.join("outside/private.txt"), root.join("copy.txt")).unwrap();
        let o = p.open_read("copy.txt").unwrap();
        assert!(o.outside, "a second name means it may be outside");
        let f = crate::guard::Facts { outside: o.outside, ..crate::guard::tests::base() };
        assert_eq!(crate::guard::row(&f), 9, "so the Guard asks, as for a file outside");
    }

    #[test]
    fn attack_a_case_tricks_on_git_are_refused() {
        let (t, p) = project();
        let root = t.0.join("project");
        std::fs::create_dir(root.join(".git")).unwrap();
        for rel in [".GIT/config", ".Git/hooks/pre-commit", "src/.gIt/x"] {
            assert!(err(p.open_parent(rel, true)).contains("never written"), "{rel}");
        }
        assert!(!root.join(".git/hooks").exists());
    }

    #[test]
    fn attack_a_long_names_are_refused_without_a_crash() {
        let (_t, p) = project();
        let long = "a/".repeat(600);
        assert!(err(p.open_read(&long)).contains("1024"));
        let wide = "x".repeat(300);
        assert!(err(p.open_read(&wide)).contains("too long"));
        assert!(err(p.open_parent(&format!("{wide}/f"), true)).contains("too long"));
    }

    #[test]
    fn attack_a_control_letters_are_refused() {
        let (_t, p) = project();
        for rel in ["src/main.rs\n", "a\u{0}b", "src/\u{1b}[2Jx", "a\rb"] {
            assert!(err(p.open_read(rel)).contains("control"), "{rel:?}");
        }
    }

    #[test]
    fn attack_a_a_swapped_project_folder_is_refused() {
        let (t, p) = project();
        let root = t.0.join("project");
        let saved = identity(&root).unwrap();
        drop(p);
        std::fs::rename(&root, t.0.join("moved")).unwrap();
        assert!(err(Project::open(&root, saved, vec![])).contains("missing"));
        std::fs::create_dir(&root).unwrap();
        assert!(err(Project::open(&root, saved, vec![])).contains("not the folder you added"));
        assert!(Project::open(&t.0.join("moved"), saved, vec![]).is_ok(), "the moved one is still it");
    }

    #[test]
    fn attack_a_a_saved_project_is_its_disk_and_number_not_its_path() {
        let (t, p) = project();
        let root = t.0.join("project");
        let (path, saved) = (root.to_str().unwrap(), p.saved_id().unwrap());
        drop(p);
        assert!(Project::open_saved(path, &saved).is_ok());
        let (disk, ino) = saved.split_once(':').unwrap();
        let other_disk = format!("v{}:{ino}", "0".repeat(32));
        assert!(err(Project::open_saved(path, &other_disk)).contains("not the folder you added"));
        let other_number = format!("{disk}:{}", ino.parse::<u64>().unwrap() + 1);
        assert!(err(Project::open_saved(path, &other_number)).contains("not the folder you added"));
        std::fs::rename(&root, t.0.join("moved")).unwrap();
        assert!(err(Project::open_saved(path, &saved)).contains("missing"));
        std::fs::create_dir(&root).unwrap();
        assert!(err(Project::open_saved(path, &saved)).contains("not the folder you added"));
        assert!(Project::open_saved(t.0.join("moved").to_str().unwrap(), &saved).is_ok(), "still it");
    }

    #[test]
    fn a_project_saved_with_the_disk_number_is_chosen_again() {
        // The disk number changes when macOS mounts the disk again, as after a restart.
        let (t, p) = project();
        let root = t.0.join("project");
        let i = identity(&root).unwrap();
        drop(p);
        let old = format!("{}:{}", i.dev, i.ino);
        assert!(err(Project::open_saved(root.to_str().unwrap(), &old)).contains("choose it again"));
        assert!(err(Project::open_saved(root.to_str().unwrap(), "")).contains("choose it again"));
    }

    #[test]
    fn the_disk_is_named_by_its_lasting_uuid() {
        let (t, p) = project();
        let here = crate::mac::volume(std::os::fd::AsFd::as_fd(&p.dir)).unwrap();
        let next = std::fs::File::open(t.0.join("project/src")).unwrap();
        assert_eq!(crate::mac::volume(std::os::fd::AsFd::as_fd(&next)), Some(here), "same disk, same UUID");
        assert_ne!(here, [0; 16]);
        assert!(p.saved_id().unwrap().starts_with(&format!("v{}:", hex(&here))));
    }

    #[test]
    fn attack_b_a_link_to_a_secret_reads_as_secret() {
        let (t, p) = project();
        let root = t.0.join("project");
        std::fs::write(root.join(".env"), "TOKEN=fake-secret-123\n").unwrap();
        symlink(".env", root.join("notes.txt")).unwrap();
        symlink("notes.txt", root.join("again.txt")).unwrap();
        for rel in ["notes.txt", "again.txt", ".ENV"] {
            assert_eq!(p.open_read(rel).unwrap().class, Class::Secret, "{rel}");
        }
        symlink("src/main.rs", root.join(".env.local")).unwrap();
        assert_eq!(p.open_read(".env.local").unwrap().class, Class::Secret, "a secret name pointing at a normal file");
    }

    #[test]
    fn attack_b_a_hard_link_to_a_secret_asks_before_reading() {
        let (t, p) = project();
        let root = t.0.join("project");
        std::fs::write(root.join(".env"), "TOKEN=fake-secret-123\n").unwrap();
        std::fs::hard_link(root.join(".env"), root.join("plain.txt")).unwrap();
        let o = p.open_read("plain.txt").unwrap();
        let f = crate::guard::Facts { outside: o.outside, class: o.class, ..crate::guard::tests::base() };
        for mode in crate::guard::Mode::ALL {
            let d = crate::guard::decide(crate::guard::Facts { mode, ..f.clone() });
            assert!(!matches!(d, crate::guard::Decision::Allow(_)), "{mode:?} read it without asking");
        }
    }

    #[test]
    fn f15_find_ranks_names_first_and_leaves_ignored_files_out() {
        let (_t, p) = project();
        let r = p.root().to_path_buf();
        std::fs::create_dir_all(r.join("cart/deep")).unwrap();
        std::fs::create_dir_all(r.join("build")).unwrap();
        std::fs::write(r.join(".gitignore"), "build/\n").unwrap();
        std::fs::write(r.join("build/cart.py"), "x").unwrap();
        std::fs::write(r.join("cart/deep/x.rs"), "x").unwrap();
        std::fs::write(r.join("src/cart.py"), "12345").unwrap();
        std::fs::write(r.join("src/c_a_r_t.txt"), "x").unwrap();
        std::fs::write(r.join(".env"), "TOKEN=fake").unwrap();
        std::fs::create_dir_all(r.join(".git")).unwrap();
        std::fs::write(r.join(".git/HEAD"), "ref: x").unwrap();
        let found = p.find("CART", 50);
        let names: Vec<&str> = found.iter().map(|f| f.path.as_str()).collect();
        assert!(!names.iter().any(|n| n.starts_with("build/")), "ignored: {names:?}");
        let at = |n: &str| names.iter().position(|x| *x == n).unwrap_or_else(|| panic!("{n} in {names:?}"));
        assert!(at("src/cart.py") < at("cart/deep/x.rs"), "name before path: {names:?}");
        assert!(at("cart/deep/x.rs") < at("src/c_a_r_t.txt"), "path before letters in order: {names:?}");
        assert!(found.iter().any(|f| f.path == "cart" && f.folder));
        assert_eq!(found.iter().find(|f| f.path == "src/cart.py").unwrap().size, 5);
        let env = p.find(".env", 50);
        assert!(env.iter().any(|f| f.path == ".env" && f.secret), "hidden stays, marked secret: {env:?}");
        assert!(
            p.find("", 50).iter().all(|f| f.path != ".git" && !f.path.starts_with(".git/")),
            ".git is never offered"
        );
        assert_eq!(p.find("x", 1).len(), 1, "at most `most`");
    }

    #[test]
    fn f15_find_in_10000_files_answers_within_a_tenth_of_a_second() {
        let (_t, p) = project();
        for d in 0..100 {
            let dir = p.root().join(format!("d{d}"));
            std::fs::create_dir_all(&dir).unwrap();
            for f in 0..100 {
                std::fs::write(dir.join(format!("file{f}.rs")), "").unwrap();
            }
        }
        let _ = p.find("warm", 50); // the first walk fills the disk cache, as the picker opening does
        let mut took = std::time::Duration::MAX; // the best of 5: a busy Mac stalls one now and then
        let mut found = vec![];
        for _ in 0..5 {
            let started = std::time::Instant::now();
            found = p.find("d42file7", 50);
            took = took.min(started.elapsed());
        }
        eprintln!("find over 10,000 files: {took:?}");
        assert!(found.iter().any(|f| f.path == "d42/file7.rs"), "{found:?}");
        assert!(took < std::time::Duration::from_millis(100), "{took:?}");
    }
}
