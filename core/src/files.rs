//! Reading, editing, creating and deleting project files (Backend 2 sections 2 to 5 and 8).
//! A change never leaves half a file, never loses your own save, and never happens without an
//! undo copy. Every change takes an `Authorized` from the Guard, and checks it names this exact
//! change.

use crate::db::{Db, Point};
use crate::guard::{Authorized, Class, Kind};
use crate::paths::{Project, id_of, open_in};
use crate::proto::{Ask, Id, Reply, UndoChange, UndoItem};
use crate::queue::Turns;
use regex_automata::meta::Regex;
use rustix::fs::{AtFlags, CloneFlags, Mode, OFlags, RenameFlags, fstat, openat, renameat, renameat_with, unlinkat};
use rustix::io::Errno;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;

pub type Result<T> = std::result::Result<T, String>;

/// The largest file that can be edited, and the most read at once (GUARDRAILS section 7).
pub const LIMIT: u64 = 2 * 1024 * 1024;
const TEMP: &str = ".localsmith-";
/// Undo copies use at most this much (GUARDRAILS section 15).
pub const UNDO_LIMIT: u64 = 2 * 1024 * 1024 * 1024;
/// How a full disk is said, so a task can stop and tell you why.
pub const FULL: &str = "The disk is full";

pub fn fingerprint(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// What the Guard is shown for an edit: the file as the model saw it, and what it will become.
pub fn change(before: &str, after: &[u8]) -> String {
    format!("{before}>{}", fingerprint(after))
}

/// The kind of text a file holds (Backend 2 section 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    Utf8,
    /// UTF-8 starting with its marker, which is kept.
    Utf8Marked,
    /// UTF-16, another encoding, or binary: it can't be edited.
    Other,
}

pub fn form(bytes: &[u8]) -> Form {
    let body = bytes.strip_prefix(b"\xEF\xBB\xBF");
    match body {
        Some(b) if std::str::from_utf8(b).is_ok() && !b.contains(&0) => Form::Utf8Marked,
        None if std::str::from_utf8(bytes).is_ok() && !bytes.contains(&0) => Form::Utf8,
        _ => Form::Other,
    }
}

/// A file read once: its bytes and the fingerprint saved as "what the model saw".
#[derive(Debug)]
pub struct Text {
    pub bytes: Vec<u8>,
    pub fingerprint: String,
    pub form: Form,
    pub class: Class,
    pub outside: bool,
}

fn read_all(f: &File, what: &str) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    Read::take(f, LIMIT + 1).read_to_end(&mut bytes).map_err(|e| format!("{what}: {e}"))?;
    if bytes.len() as u64 > LIMIT {
        return Err(format!("{what}: over 2 MB"));
    }
    Ok(bytes)
}

/// Reads a project file, up to 2 MB.
pub fn read(p: &Project, rel: &str) -> Result<Text> {
    let o = p.open_read(rel)?;
    let bytes = read_all(&o.file, rel)?;
    Ok(Text { fingerprint: fingerprint(&bytes), form: form(&bytes), class: o.class, outside: o.outside, bytes })
}

/// The file with `old` replaced by `new`. `old` must be found exactly once. In a file with
/// Windows line endings, the model's plain line breaks are matched and written as the file's.
pub fn replace(text: &[u8], old: &str, new: &str) -> Result<Vec<u8>> {
    if form(text) == Form::Other {
        return Err("This file isn't UTF-8 text, so it can't be edited".into());
    }
    let text = std::str::from_utf8(text).map_err(|e| e.to_string())?;
    if old.is_empty() {
        return Err("The text to replace is empty".into());
    }
    let windows = (old.replace('\n', "\r\n"), new.replace('\n', "\r\n"));
    let tries = [(old.to_string(), new.to_string()), windows];
    for (old, new) in tries.iter().filter(|(o, _)| !o.is_empty()) {
        match text.matches(old.as_str()).count() {
            0 => continue,
            1 => return Ok(text.replacen(old.as_str(), new, 1).into_bytes()),
            n => return Err(format!("The text to replace is found {n} times; it must be found once")),
        }
    }
    Err("The text to replace isn't in the file".into())
}

/// Most lines of an edit's `old` that are compared, and how much alike the closest must be.
const COMPARED: usize = 100;
const ALIKE: f64 = 0.6;

/// How to do better after `replace` failed: a sentence, and the file's own lines if some are
/// close to `old`. A file holding a key gives no lines, as a part of one could slip through.
pub fn near(text: &[u8], old: &str, new: &str) -> Option<(String, Option<String>)> {
    let text = std::str::from_utf8(text).ok()?.replace("\r\n", "\n");
    let (old, new) = (old.replace("\r\n", "\n"), new.replace("\r\n", "\n"));
    let at = |t: &str| -> Vec<usize> {
        text.match_indices(t).take(6).map(|(i, _)| text[..i].matches('\n').count() + 1).collect()
    };
    if old.trim().is_empty() {
        return None;
    }
    let found = at(&old);
    if found.len() > 1 {
        let on: Vec<String> = found.iter().take(5).map(usize::to_string).collect();
        let more = if found.len() > 5 { " and others" } else { "" };
        let how = "Put more of the lines around the one you mean in `old`";
        return Some((format!("It starts on lines {}{more}. {how}", on.join(", ")), None));
    }
    if let (true, Some(line)) = (new.trim().len() > 10, at(&new).first()) {
        return Some((format!("The new text is already in the file, on line {line}"), None));
    }
    let lines: Vec<&str> = text.lines().collect();
    let (from, to) = closest(&lines, &old)?;
    if crate::secrets::hide_keys(&text) != text {
        return Some((format!("Lines {} to {to} are the closest; read them again", from + 1), None));
    }
    let bare = |t: &str| t.split_whitespace().collect::<String>();
    let spaces = bare(&lines[from..to].concat()).contains(&bare(&old));
    let why = if spaces { "Only spaces or line breaks differ. " } else { "" };
    let said = format!("{why}Lines {} to {to} are the closest. Copy `old` from them exactly", from + 1);
    Some((said, Some(lines[from..to].join("\n"))))
}

/// The lines of a file most like `old`, with one more on each side. Lines may have been added or
/// left out, so each line of `old` is looked for up to two lines from its place.
fn closest(lines: &[&str], old: &str) -> Option<(usize, usize)> {
    let want: Vec<&str> = old.trim_matches('\n').lines().take(COMPARED).map(str::trim).collect();
    let file: Vec<&str> = lines.iter().map(|l| l.trim()).collect();
    let all: usize = want.iter().map(|w| w.len()).sum();
    let score = |i: usize| -> f64 {
        let one = |(n, w): (usize, &&str)| {
            let near = (i + n).saturating_sub(2)..(i + n + 3).min(file.len());
            let best = near.map(|j| alike(w, file[j]) - 0.01 * (j as f64 - (i + n) as f64).abs());
            best.fold(0.0, f64::max) * w.len() as f64
        };
        want.iter().enumerate().map(one).sum::<f64>() / all.max(1) as f64
    };
    let best = (0..file.len()).map(|i| (i, score(i))).reduce(|a, b| if b.1 > a.1 { b } else { a });
    let (at, _) = best.filter(|b| b.1 >= ALIKE)?;
    Some((at.saturating_sub(1), (at + want.len() + 1).min(lines.len())))
}

/// How much of the longer line the two share at their starts and ends: 0 to 1.
fn alike(a: &str, b: &str) -> f64 {
    if a == b {
        return 1.0;
    }
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let start = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let end = a[start..].iter().rev().zip(b[start..].iter().rev()).take_while(|(x, y)| x == y).count();
    (start + end) as f64 / a.len().max(b.len()) as f64
}

/// What happened to a save.
#[derive(Debug, PartialEq, Eq)]
pub enum Saved {
    /// Saved. The undo copy's name in the undo folder, if this message didn't have one already.
    Done { copy: Option<String> },
    /// You saved at the same moment: yours is on top, and the agent's change isn't there.
    Conflict,
}

// For tests (Backend 2 section 15): stop at a step as a crash would, or let something else
// happen there, such as your editor saving.
#[cfg(test)]
type Hook = Option<(u32, Box<dyn Fn()>)>;
#[cfg(test)]
thread_local! {
    pub static CRASH_AT: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    pub static DURING: std::cell::RefCell<Hook> = const { std::cell::RefCell::new(None) };
    /// The disk fills after this many more writes.
    pub static FULL_AFTER: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) };
}

/// A write that failed. A full disk is said plainly.
fn failed(what: &str, e: std::io::Error) -> String {
    match e.raw_os_error() {
        Some(28 | 69) => format!("{FULL}, so {what} wasn't written"), // ENOSPC, EDQUOT
        _ => format!("Couldn't write {what}: {e}"),
    }
}

/// Before each write; in tests, the disk may be full.
fn room() -> std::io::Result<()> {
    #[cfg(test)]
    if FULL_AFTER.with(|f| {
        let left = f.get();
        f.set(left.map(|n| n.saturating_sub(1)));
        left == Some(0)
    }) {
        return Err(Errno::NOSPC.into());
    }
    Ok(())
}

pub(crate) fn step(_n: u32) -> Result<()> {
    #[cfg(test)]
    {
        DURING.with(|d| d.borrow().as_ref().filter(|(at, _)| *at == _n).map(|(_, f)| f()));
        if CRASH_AT.with(|c| c.get()) == _n {
            return Err(format!("crashed at step {_n}"));
        }
    }
    Ok(())
}

fn random_name(prefix: &str) -> Result<String> {
    let mut r = [0u8; 12];
    getrandom::fill(&mut r).map_err(|e| e.to_string())?;
    Ok(format!("{prefix}{}", fingerprint(&r)[..20].to_owned()))
}

/// Writes `bytes` to a new temporary file beside the target, readable only by you, flushed.
fn write_temp(dir: &OwnedFd, bytes: &[u8], mode: u32) -> Result<(String, File)> {
    let name = random_name(TEMP)?;
    let flags = OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let fd = openat(dir, name.as_str(), flags, Mode::from_raw_mode(0o600)).map_err(|e| failed("a file", e.into()))?;
    let mut f = File::from(fd);
    let done = room().and_then(|_| f.write_all(bytes)).and_then(|_| f.sync_all());
    if let Err(e) = done {
        let _ = unlinkat(dir, name.as_str(), AtFlags::empty());
        return Err(failed("the new version", e));
    }
    rustix::fs::fchmod(&f, Mode::from_raw_mode((mode & 0o7777) as u16)).map_err(|e| e.to_string())?;
    Ok((name, f))
}

/// Tags and other extended attributes, copied from the old file to the new (promise 5).
fn copy_tags(from: &File, to: &File) -> Result<()> {
    let mut names = vec![0u8; 64 * 1024];
    let n = rustix::fs::flistxattr(from, &mut names[..]).map_err(|e| format!("tags: {e}"))?;
    for name in names[..n].split(|b| *b == 0).filter(|n| !n.is_empty()) {
        let name = std::ffi::CString::new(name).map_err(|e| e.to_string())?;
        let mut value = vec![0u8; 256 * 1024];
        let len = rustix::fs::fgetxattr(from, name.as_c_str(), &mut value[..]).map_err(|e| format!("tags: {e}"))?;
        rustix::fs::fsetxattr(to, name.as_c_str(), &value[..len], rustix::fs::XattrFlags::empty())
            .map_err(|e| format!("tags: {e}"))?;
    }
    Ok(())
}

fn swap(dir: &OwnedFd, a: &str, b: &str) -> Result<()> {
    renameat_with(dir, a, dir, b, RenameFlags::EXCHANGE).map_err(|e| match e {
        Errno::NOTSUP | Errno::INVAL => "This disk can't swap files, so the project is read-only".into(),
        e => format!("Swap failed: {e}"),
    })
}

fn read_at(dir: &OwnedFd, name: &str) -> Result<(Vec<u8>, rustix::fs::Stat)> {
    let (f, st) = open_in(dir, name)?;
    Ok((read_all(&f, name)?, st))
}

/// The undo folder, opened. `keep` is false when this message already has a copy of the file.
pub struct Undo<'a> {
    pub dir: &'a OwnedFd,
    pub keep: bool,
}

fn needs(auth: &Authorized, kind: Kind, rel: &str) -> Result<()> {
    let f = auth.facts();
    if f.kind != kind || f.target != rel || f.outside || matches!(f.class, Class::Secret | Class::Protected) {
        return Err("This change isn't the one the Guard allowed".into());
    }
    Ok(())
}

/// Saves an edit by swap (Backend 2 section 3). `before` is the fingerprint the model saw.
pub fn edit(auth: Authorized, p: &Project, before: &str, after: &[u8], undo: Undo) -> Result<Saved> {
    let rel = auth.facts().target.clone();
    needs(&auth, Kind::Edit, &rel)?;
    if auth.facts().contents != change(before, after) {
        return Err("This change isn't the one the Guard allowed".into());
    }
    step(1)?;
    let (dir, name, _) = p.open_parent(&rel, false)?;
    let (old, st) = read_at(&dir, &name)?;
    if fingerprint(&old) != before {
        return Err(format!("{rel} changed since it was read; read it again"));
    }
    if st.st_nlink > 1 {
        return Err(format!("{rel} has a second name (a hard link), so it can't be written"));
    }
    let same_disk = fstat(undo.dir).map_err(|e| e.to_string())?.st_dev == st.st_dev;
    let early = if undo.keep && !same_disk { Some(copy_bytes(&old, undo.dir)?) } else { None };
    step(2)?;
    let (temp, f) = write_temp(&dir, after, st.st_mode as u32)?;
    copy_tags(&open_in(&dir, &name)?.0, &f).inspect_err(|_| {
        let _ = unlinkat(&dir, temp.as_str(), AtFlags::empty());
    })?;
    step(3)?;
    swap(&dir, &temp, &name).inspect_err(|_| {
        let _ = unlinkat(&dir, temp.as_str(), AtFlags::empty());
    })?;
    step(4)?;
    let (out, out_st) = read_at(&dir, &temp)?;
    if id_of(&out_st) != id_of(&st) || fingerprint(&out) != before {
        settle(&dir, &name, &temp, after)?;
        return Ok(Saved::Conflict);
    }
    step(5)?;
    let copy = match (undo.keep, early) {
        (true, None) => Some(move_out(&dir, &temp, undo.dir).or_else(|e| swap_back(&dir, &temp, &name, after, e))?),
        (_, early) => {
            unlinkat(&dir, temp.as_str(), AtFlags::empty()).map_err(|e| e.to_string())?;
            early
        }
    };
    rustix::fs::fsync(&dir).map_err(|e| e.to_string())?;
    step(6)?;
    if let Some(c) = &copy {
        late(&dir, &name, undo.dir, c, &old, after)?;
    }
    Ok(Saved::Done { copy })
}

/// Your newer save came out of the swap into `temp`; `name` holds the agent's. Swap back until
/// what comes out is the agent's own version, so the newest of yours is on top (step 13).
fn settle(dir: &OwnedFd, name: &str, temp: &str, agents: &[u8]) -> Result<()> {
    let mut expect = agents.to_vec();
    for _ in 0..100 {
        let (yours, _) = read_at(dir, temp)?;
        swap(dir, temp, name)?;
        let (out, _) = read_at(dir, temp)?;
        if out == expect {
            return unlinkat(dir, temp, AtFlags::empty()).map_err(|e| e.to_string());
        }
        expect = yours;
    }
    Err(format!("{name} kept changing; your newest save is on top"))
}

/// The undo copy couldn't be kept after the swap, so the old version goes back on top
/// (GUARDRAILS section 17) and the agent's is removed. Answers why, as an error.
fn swap_back(dir: &OwnedFd, temp: &str, name: &str, after: &[u8], why: String) -> Result<String> {
    swap(dir, temp, name)?;
    let (out, _) = read_at(dir, temp)?;
    if out != after {
        swap(dir, temp, name)?; // you saved at that moment: yours stays on top
    }
    let _ = unlinkat(dir, temp, AtFlags::empty());
    rustix::fs::fsync(dir).map_err(|e| e.to_string())?;
    Err(format!("{why}; the change was swapped back"))
}

/// Moves the file that came out of the swap into the undo folder, under a random name.
fn move_out(dir: &OwnedFd, temp: &str, undo: &OwnedFd) -> Result<String> {
    let copy = random_name("")?;
    room().map_err(|e| failed("the undo copy", e))?;
    renameat(dir, temp, undo, copy.as_str()).map_err(|e| failed("the undo copy", e.into()))?;
    rustix::fs::fsync(undo).map_err(|e| e.to_string())?;
    Ok(copy)
}

/// Writes the old bytes into the undo folder, for a project on another disk (section 3).
fn copy_bytes(old: &[u8], undo: &OwnedFd) -> Result<String> {
    let (temp, _) = write_temp(undo, old, 0o600)?;
    let copy = random_name("")?;
    renameat(undo, temp.as_str(), undo, copy.as_str()).map_err(|e| e.to_string())?;
    Ok(copy)
}

/// How long an editor gets to finish a save into the old file. Tests write theirs from a hook,
/// so they don't wait 0.1 s an edit.
#[cfg(not(test))]
const LATE: std::time::Duration = std::time::Duration::from_millis(100);
#[cfg(test)]
const LATE: std::time::Duration = std::time::Duration::from_millis(1);

/// An editor that had the old file open may write to it after the swap. If the undo copy
/// changed, that save is put back on top (step 15). Called after 0.1 s here; the task calls it
/// again before the next edit and when it ends.
pub fn late(dir: &OwnedFd, name: &str, undo: &OwnedFd, copy: &str, old: &[u8], after: &[u8]) -> Result<bool> {
    std::thread::sleep(LATE);
    let (now, _) = read_at(undo, copy)?;
    if now == old {
        return Ok(false);
    }
    let (temp, _) = write_temp(dir, &now, 0o644)?;
    swap(dir, &temp, name)?;
    settle_late(dir, name, &temp, after)?;
    Ok(true)
}

fn settle_late(dir: &OwnedFd, name: &str, temp: &str, after: &[u8]) -> Result<()> {
    let (out, _) = read_at(dir, temp)?;
    if out == after {
        unlinkat(dir, temp, AtFlags::empty()).map_err(|e| e.to_string())
    } else {
        settle(dir, name, temp, &out)
    }
}

/// Makes a new file; never overwrites, even by a race (section 4). Answers the folders made.
pub fn create(auth: Authorized, p: &Project, bytes: &[u8]) -> Result<Vec<String>> {
    let rel = auth.facts().target.clone();
    needs(&auth, Kind::Create, &rel)?;
    if auth.facts().contents != change("", bytes) {
        return Err("This change isn't the one the Guard allowed".into());
    }
    let (dir, name, made) = p.open_parent(&rel, true)?;
    step(1)?;
    let (temp, _) = write_temp(&dir, bytes, 0o644)?;
    step(2)?;
    match renameat_with(&dir, temp.as_str(), &dir, name.as_str(), RenameFlags::NOREPLACE) {
        Ok(()) => {}
        Err(e) => {
            let _ = unlinkat(&dir, temp.as_str(), AtFlags::empty());
            return Err(if e == Errno::EXIST { format!("{rel} already exists") } else { format!("{rel}: {e}") });
        }
    }
    rustix::fs::fsync(&dir).map_err(|e| e.to_string())?;
    Ok(made)
}

/// Moves one file to the Trash, after keeping an undo copy (section 5). Answers the copy's name.
pub fn delete(auth: Authorized, p: &Project, undo: Undo) -> Result<Option<String>> {
    let rel = auth.facts().target.clone();
    needs(&auth, Kind::Delete, &rel)?;
    let (dir, name, _) = p.open_parent(&rel, false)?;
    let (f, st) = open_in(&dir, &name)?;
    if auth.facts().contents != hash_file(&f)? {
        return Err(format!("{rel} changed since you allowed deleting it"));
    }
    let copy = if undo.keep { Some(clone(&f, undo.dir)?) } else { None };
    step(1)?;
    trash_at(p, &dir, &name, &st, &rel)?;
    match rustix::fs::statat(&dir, name.as_str(), AtFlags::SYMLINK_NOFOLLOW) {
        Err(Errno::NOENT) => Ok(copy),
        Ok(now) if id_of(&now) != id_of(&st) => Ok(copy),
        _ => Err(format!("{rel} is still there; the Trash didn't take it")),
    }
}

/// Trash takes a path, so it's the checked folder's real path now, not `rel` read again: a
/// folder on the way swapped for a link can't send it elsewhere (guard review finding 6).
fn trash_at(p: &Project, dir: &OwnedFd, name: &str, st: &rustix::fs::Stat, rel: &str) -> Result<()> {
    let real = rustix::fs::getpath(dir).map_err(|e| e.to_string())?;
    let folder = std::path::PathBuf::from(std::ffi::OsStr::from_bytes(real.as_bytes()));
    if !folder.starts_with(p.root()) {
        return Err(format!("{rel}'s folder moved out of the project, so nothing was deleted"));
    }
    match rustix::fs::statat(dir, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(again) if id_of(&again) == id_of(st) => {}
        _ => return Err(format!("{rel} changed since it was checked")),
    }
    trash(&folder.join(name))
}

/// Puts one file back for undo (Backend 2 section 8): `to` its bytes, or `None` to send it to
/// the Trash. It must be `now` at this moment ("" if absent), or it's left alone. Its current
/// version is kept in `undo` first, so the undo can be undone: that copy's name is answered,
/// with any folders made on the way. Secret files and `.git` are never written.
pub fn restore(p: &Project, rel: &str, now: &str, to: Option<&[u8]>, undo: &OwnedFd) -> Result<Put> {
    if !matches!(p.class(rel), Class::Normal | Class::Control) {
        return Err(format!("{rel} is never written"));
    }
    let (dir, name, made) = p.open_parent(rel, to.is_some())?;
    let here = match rustix::fs::statat(&dir, name.as_str(), AtFlags::SYMLINK_NOFOLLOW) {
        Err(Errno::NOENT) => None,
        Err(e) => return Err(format!("{rel}: {e}")),
        Ok(_) => Some(read_at(&dir, &name)?),
    };
    if here.as_ref().map_or(String::new(), |(b, _)| fingerprint(b)) != now {
        return Err(format!("{rel} changed since the preview"));
    }
    if here.as_ref().is_some_and(|(_, st)| st.st_nlink > 1) {
        return Err(format!("{rel} has a second name (a hard link), so it can't be written"));
    }
    let mut kept = None;
    step(7)?;
    match (to, &here) {
        (Some(bytes), Some((_, st))) => {
            let (temp, _) = write_temp(&dir, bytes, st.st_mode as u32)?;
            swap(&dir, &temp, &name).inspect_err(|_| {
                let _ = unlinkat(&dir, temp.as_str(), AtFlags::empty());
            })?;
            // What came out is kept, so a save that landed after the check isn't lost.
            if fingerprint(&read_at(&dir, &temp)?.0) != now {
                swap(&dir, &temp, &name)?;
                let _ = unlinkat(&dir, temp.as_str(), AtFlags::empty());
                return Err(format!("{rel} changed during the undo, so it was left as it was"));
            }
            kept = Some(move_out(&dir, &temp, undo)?);
        }
        (Some(bytes), None) => {
            let (temp, _) = write_temp(&dir, bytes, 0o644)?;
            renameat_with(&dir, temp.as_str(), &dir, name.as_str(), RenameFlags::NOREPLACE).map_err(|e| {
                let _ = unlinkat(&dir, temp.as_str(), AtFlags::empty());
                format!("{rel}: {e}")
            })?;
        }
        (None, Some((b, st))) => {
            kept = Some(copy_bytes(b, undo)?);
            trash_at(p, &dir, &name, st, rel)?
        }
        (None, None) => {}
    }
    rustix::fs::fsync(&dir).map_err(|e| e.to_string())?;
    Ok(Put { kept, made })
}

/// What `restore` did: the copy of the version it replaced, and folders it made.
#[derive(Debug, Default)]
pub struct Put {
    pub kept: Option<String>,
    pub made: Vec<String>,
}

/// `undo.preview` and `undo.apply`.
pub fn handle(db: &Db, turns: &std::sync::Mutex<Turns>, ask: Ask) -> Result<Reply> {
    match ask {
        Ask::UndoPreview(a) => {
            Ok(Reply::Undo { items: undo_plan(db, a.message)?.items.into_iter().map(|i| i.1).collect() })
        }
        Ask::UndoApply(a) => {
            let (divider, restored, skipped) = undo_apply(db, turns, a.message, &a.take)?;
            Ok(Reply::Undone { divider, restored, skipped })
        }
        _ => Err("not an undo".into()),
    }
}

/// What "Undo to here" on a message would do, in its chat's project (Backend 2 section 8).
pub struct Plan {
    chat: Id,
    project: Id,
    p: Project,
    /// Each file's record, what undo does to it, and its fingerprint when this plan was made
    /// ("" if absent): a file that changes after that isn't restored.
    pub items: Vec<(Point, UndoItem, String)>,
    folders: Vec<Point>,
}

/// `undo.preview`: each file changed from `message` on, what undo does to it, and whether you
/// edited it since (it's then left alone unless you choose it).
pub fn undo_plan(db: &Db, message: Id) -> Result<Plan> {
    let chat = db.chat_of(message)?;
    let (project, path, saved, _) = db.chat_project(chat)?.ok_or("Only a chat in a project has undo")?;
    let names = db.project(project)?.map(|r| r.secrets).unwrap_or_default();
    let p = Project::open_saved(&path, &saved)?.named(names);
    let undo = undo_folder(db.dir(), chat as i64)?;
    let (mut items, mut folders) = (vec![], vec![]);
    for pt in db.undo_points(chat, message)? {
        if pt.op == "folder" {
            folders.push(pt);
            continue;
        }
        if pt.before == pt.after {
            continue; // made and removed again, or put back as it was
        }
        let change = match (pt.before.is_empty(), pt.after.is_empty()) {
            (true, _) => UndoChange::Remove,
            (_, true) => UndoChange::Recreate,
            _ => UndoChange::Restore,
        };
        let seen = now(&p, &pt.path).ok_or_else(|| format!("{} can't be read now", pt.path))?;
        let conflict = seen != pt.after;
        let gone = !pt.before.is_empty() && kept(&undo, &pt).is_err();
        items.push((pt.clone(), UndoItem { path: pt.path, change, conflict, gone }, seen));
    }
    Ok(Plan { chat, project, p, items, folders })
}

/// The version a point goes back to, from its copy, checked against what the copy should hold.
fn kept(undo: &OwnedFd, pt: &Point) -> Result<Vec<u8>> {
    let name = pt.copy.as_deref().ok_or("Its copy is gone (copies are kept 24 hours)")?;
    let (bytes, _) = read_at(undo, name).map_err(|_| "Its copy is gone (copies are kept 24 hours)")?;
    if fingerprint(&bytes) != pt.expect {
        return Err("Its copy changed, so it isn't used".into());
    }
    Ok(bytes)
}

/// `undo.apply`. Not while a task in the project is unfinished, and no task starts until it
/// ends. The current versions are saved under a divider first, so undoing to the divider
/// undoes the undo. If one file fails, those done are put back and nothing is kept. Answers the
/// divider, how many files went back, and those left alone.
pub fn undo_apply(
    db: &Db,
    turns: &std::sync::Mutex<Turns>,
    message: Id,
    take: &[String],
) -> Result<(Id, u32, Vec<String>)> {
    undo(db, turns, undo_plan(db, message)?, take, crate::prompt::UNDID)
}

/// Undoes only `paths`, the tests you denied (GUARDRAILS section 16), and answers those put back.
/// Files a command changed have no copy; with none to put back it's refused and nothing changes.
pub fn undo_only(db: &Db, turns: &std::sync::Mutex<Turns>, message: Id, paths: &[String]) -> Result<Vec<String>> {
    let mut plan = undo_plan(db, message)?;
    plan.items.retain(|(pt, i, _)| paths.contains(&pt.path) && !i.gone && !i.conflict);
    plan.folders.retain(|f| paths.iter().any(|p| p.starts_with(&format!("{}/", f.path))));
    if plan.items.is_empty() {
        return Err("These can't be put back: a command changed them, or their copies are gone (kept 24 hours)".into());
    }
    let put = plan.items.iter().map(|(pt, ..)| pt.path.clone()).collect();
    undo(db, turns, plan, &[], &format!("{}, changed tests only", crate::prompt::UNDID)).map(|_| put)
}

fn undo(
    db: &Db,
    turns: &std::sync::Mutex<Turns>,
    plan: Plan,
    take: &[String],
    text: &str,
) -> Result<(Id, u32, Vec<String>)> {
    let busy = "A task in this project hasn't finished; stop it first";
    if db.project_busy(plan.project)? {
        return Err(busy.into());
    }
    let divider = db.add_divider(plan.chat, text)?;
    let lock = |t: &std::sync::Mutex<Turns>| t.lock().unwrap_or_else(|e| e.into_inner()).lease(plan.project, divider);
    let r = if lock(turns) { put_back(db, &plan, divider, take) } else { Err(busy.into()) };
    turns.lock().unwrap_or_else(|e| e.into_inner()).ended(divider);
    r.inspect_err(|_| {
        let _ = db.delete_message(divider);
    })
    .map(|(n, skipped)| (divider, n, skipped))
}

/// One undone change: path, how it was before the undo and after, and the copy of before.
type Done = (String, String, String, Option<String>);

fn put_back(db: &Db, plan: &Plan, divider: Id, take: &[String]) -> Result<(u32, Vec<String>)> {
    let undo = undo_folder(db.dir(), plan.chat as i64)?;
    let (mut done, mut skipped): (Vec<Done>, Vec<String>) = (vec![], vec![]);
    for (pt, item, seen) in &plan.items {
        if item.gone || (item.conflict && !take.contains(&pt.path)) {
            skipped.push(pt.path.clone());
            continue;
        }
        let step = || -> Result<Done> {
            let to = if pt.before.is_empty() { None } else { Some(kept(&undo, pt)?) };
            let was = seen.clone();
            let target = to.as_deref().map(fingerprint).unwrap_or_default();
            // Saved first, so after a crash the file is checked and you're told (Backend 1 section 7).
            let action = db.start_action(divider, Some(plan.project), "undo", &pt.path, (&was, &target))?;
            let put = restore(&plan.p, &pt.path, &was, to.as_deref(), &undo)?;
            for folder in &put.made {
                db.add_copy(divider, folder, "folder", ("", ""), None)?;
            }
            let op = if was.is_empty() {
                "created"
            } else if target.is_empty() {
                "deleted"
            } else {
                "edited"
            };
            db.add_copy(divider, &pt.path, op, (&was, &target), put.kept.as_deref())?;
            db.end_action(action, "done", "put back", &[])?;
            Ok((pt.path.clone(), was, target, put.kept))
        };
        match step() {
            Ok(d) => done.push(d),
            Err(e) => {
                roll_back(&plan.p, &undo, &done);
                return Err(format!("Undo stopped at {}: {e}. The files already done were put back", pt.path));
            }
        }
    }
    for f in plan.folders.iter().rev() {
        remove_folder(&plan.p, &f.path);
    }
    Ok((done.len() as u32, skipped))
}

/// Puts back what an undo that failed half-way had already changed, last first. Each copy is
/// moved back rather than written again, so this works on a full disk.
fn roll_back(p: &Project, undo: &OwnedFd, done: &[Done]) {
    for (path, was, target, copy) in done.iter().rev() {
        let _ = match copy {
            _ if was.is_empty() => take_away(p, path, target),
            Some(c) => return_copy(p, path, target, c, undo).or_else(|_| {
                let bytes = read_at(undo, c)?.0;
                restore(p, path, target, Some(&bytes), undo).map(|_| ())
            }),
            None => Ok(()),
        };
    }
}

/// Puts an undo copy back by moving it, so it needs no new space: `rel` must be `now` ("" if
/// absent), and what it replaces is removed. Fails on another disk, leaving the copy kept.
pub fn return_copy(p: &Project, rel: &str, now: &str, copy: &str, undo: &OwnedFd) -> Result<()> {
    let (dir, name, _) = p.open_parent(rel, true)?;
    let temp = random_name(TEMP)?;
    renameat(undo, copy, &dir, temp.as_str()).map_err(|e| format!("{rel}: {e}"))?;
    let put = if now.is_empty() {
        renameat_with(&dir, temp.as_str(), &dir, name.as_str(), RenameFlags::NOREPLACE)
            .map_err(|e| format!("{rel}: {e}"))
    } else {
        swap(&dir, &temp, &name).and_then(|()| match read_at(&dir, &temp) {
            Ok((out, _)) if fingerprint(&out) == now => Ok(()),
            _ => swap(&dir, &temp, &name).and(Err(format!("{rel} changed, so it was left as it was"))),
        })
    };
    match put {
        Ok(()) => {
            let _ = unlinkat(&dir, temp.as_str(), AtFlags::empty());
            rustix::fs::fsync(&dir).map_err(|e| e.to_string())
        }
        Err(e) => {
            let _ = renameat(&dir, temp.as_str(), undo, copy);
            Err(e)
        }
    }
}

/// Sends a file that is `now` to the Trash, keeping no copy: it takes back a create.
pub fn take_away(p: &Project, rel: &str, now: &str) -> Result<()> {
    let (dir, name, _) = p.open_parent(rel, false)?;
    let (bytes, st) = read_at(&dir, &name)?;
    if fingerprint(&bytes) != now {
        return Err(format!("{rel} changed, so it was left as it was"));
    }
    trash_at(p, &dir, &name, &st, rel)
}

/// Removes a folder an undone create made, if it's empty now.
pub fn remove_folder(p: &Project, rel: &str) {
    if let Ok((dir, name, _)) = p.open_parent(rel, false) {
        let _ = unlinkat(&dir, name.as_str(), AtFlags::REMOVEDIR);
    }
}

/// A copy of a file as it is now, kept in the undo folder before something other than an edit
/// changes it (an install's manifest and lock file): the copy's name and the file's
/// fingerprint; `None` if there's no such file. A file that can't be read refuses.
pub fn keep_copy(p: &Project, rel: &str, undo: &OwnedFd) -> Result<Option<(String, String)>> {
    match now(p, rel).as_deref() {
        Some("") => return Ok(None),
        None => return Err(format!("{rel} can't be read, so it can't be kept for undo")),
        Some(_) => {}
    }
    let (dir, name, _) = p.open_parent(rel, false)?;
    let (bytes, _) = read_at(&dir, &name)?;
    Ok(Some((copy_bytes(&bytes, undo)?, fingerprint(&bytes))))
}

/// A file's fingerprint now, "" if it's gone, `None` if that can't be told (after a crash).
pub fn now(p: &Project, rel: &str) -> Option<String> {
    match p.open_read(rel) {
        Ok(o) => hash_file(&o.file).ok(),
        Err(_) => match std::fs::symlink_metadata(p.root().join(rel)) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(String::new()),
            _ => None,
        },
    }
}

/// A fingerprint of a whole file of any size, read in pieces.
pub fn hash_file(mut f: &File) -> Result<String> {
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        match f.read(&mut buf).map_err(|e| e.to_string())? {
            0 => return Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect()),
            n => h.update(&buf[..n]),
        }
    }
}

/// macOS's instant copy, or an ordinary one on another disk.
fn clone(f: &File, undo: &OwnedFd) -> Result<String> {
    let copy = random_name("")?;
    room().map_err(|e| failed("the undo copy", e))?;
    match rustix::fs::fclonefileat(f.as_fd(), undo, copy.as_str(), CloneFlags::NOFOLLOW) {
        Ok(()) => Ok(copy),
        Err(Errno::XDEV | Errno::NOTSUP) => copy_bytes(&read_all(f, "copy")?, undo),
        Err(e) => Err(failed("the undo copy", e.into())),
    }
}

/// Tests don't fill your Trash.
#[cfg(not(test))]
const TRASH: &str = "/usr/bin/trash";
#[cfg(test)]
const TRASH: &str = "/bin/rm";

fn trash(path: &Path) -> Result<()> {
    let out = std::process::Command::new(TRASH)
        .arg(path)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("The Trash isn't available, so nothing was deleted: {e}"))?;
    if !out.status.success() {
        return Err(format!("The Trash refused it: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(())
}

/// Whether FileVault is on, as `fdesetup` says; None if it can't say (GUARDRAILS section 18:
/// chats rely on FileVault, so the app says when it's off).
pub fn filevault() -> Option<bool> {
    let out = std::process::Command::new("/usr/bin/fdesetup")
        .arg("status")
        .stdin(std::process::Stdio::null())
        .output()
        .ok()?;
    filevault_said(&String::from_utf8_lossy(&out.stdout))
}

fn filevault_said(text: &str) -> Option<bool> {
    let first = text.lines().next()?.trim();
    match first {
        "FileVault is On." => Some(true),
        "FileVault is Off." => Some(false),
        _ => None,
    }
}

/// The names in a project folder, folders ending in `/`, sorted; at most 500.
pub fn list(p: &Project, rel: &str) -> Result<Vec<String>> {
    let dir = rustix::fs::Dir::read_from(p.open_dir(rel)?).map_err(|e| format!("{rel}: {e}"))?;
    let mut names = Vec::new();
    for entry in dir {
        let e = entry.map_err(|e| format!("{rel}: {e}"))?;
        let name = e.file_name().to_string_lossy().into_owned();
        if name != "." && name != ".." && !name.starts_with(TEMP) {
            names.push(if e.file_type() == rustix::fs::FileType::Directory { name + "/" } else { name });
        }
    }
    names.sort();
    names.truncate(500);
    Ok(names)
}

/// Most letters of what a listing shows of the folders inside, names of one folder, and names looked at.
const INSIDE: usize = 3000;
const INSIDE_NAMES: usize = 40;
const INSIDE_LOOKED: usize = 20_000;

/// What the folders inside `rel` hold, up to three deep, as "src/: a.rs b/", the nearest first, so
/// the model needn't list each. Ignored names are left out, and so are folders it would have to ask to list.
pub fn inside(p: &Project, rel: &str) -> String {
    let mut folders: std::collections::BTreeMap<(usize, String), Vec<String>> = Default::default();
    let mut closed = false;
    for e in p.walk(rel.trim_end_matches('/')).max_depth(Some(3)).build().flatten().take(INSIDE_LOOKED) {
        let Some(path) = e.path().strip_prefix(p.root()).ok().and_then(Path::to_str) else { continue };
        let (Some((folder, name)), 2..) = (path.rsplit_once('/'), e.depth()) else { continue };
        if !matches!(p.class(folder), Class::Normal | Class::Control) || name.starts_with(TEMP) {
            continue;
        }
        let end = if e.file_type().is_some_and(|t| t.is_dir()) { "/" } else { "" };
        folders.entry((e.depth(), folder.into())).or_default().push(crate::tools::visible(name, true) + end);
    }
    let mut out = String::new();
    for ((_, folder), mut names) in folders {
        names.sort();
        let more = names.len().saturating_sub(INSIDE_NAMES);
        names.truncate(INSIDE_NAMES);
        let more = if more > 0 { format!(" and {more} more") } else { String::new() };
        let line = format!("\n{}/: {}{more}", crate::tools::visible(&folder, true), names.join(" "));
        if out.len() + line.len() > INSIDE {
            closed = true;
            break;
        }
        out += &line;
    }
    if closed { out + "\n[there are more folders: list one to see inside]" } else { out }
}

/// The Files panel (F17): `files.find`, `files.list` and `files.read`, read-only, in a project.
pub fn browse(db: &Db, ask: Ask) -> Result<Reply> {
    let project = match &ask {
        Ask::FilesFind(a) => a.project,
        Ask::FilesList(a) => a.project,
        Ask::FilesRead(a) => a.project,
        _ => return Err("not a files ask".into()),
    };
    let r = db.project(project)?.ok_or_else(|| format!("no project {project}"))?;
    let p = Project::open_saved(&r.path, &r.file_id)?.named(r.secrets);
    match ask {
        Ask::FilesFind(a) => Ok(Reply::Found { files: p.find(&a.text, 50) }),
        Ask::FilesList(a) => folder(db, &p, &a.path, a.chat),
        Ask::FilesRead(a) => preview(&p, &a.path),
        _ => unreachable!("matched above"),
    }
}

/// A folder's names for the tree, folders first: secrets marked, `.gitignore`d ones marked, and
/// what the chat's tasks edited or created.
fn folder(db: &Db, p: &Project, rel: &str, chat: Option<Id>) -> Result<Reply> {
    let names = list(p, rel)?;
    let more = names.len() >= 500;
    let changed = chat.map_or(Ok(vec![]), |c| db.changed_files(c))?;
    let mut ignore = ignore::gitignore::GitignoreBuilder::new(p.root());
    ignore.add(p.root().join(".gitignore")); // a missing one adds nothing
    let ignore = ignore.build().map_err(|e| e.to_string())?;
    let base = if rel == "." || rel.is_empty() { String::new() } else { format!("{}/", rel.trim_end_matches('/')) };
    let mut entries: Vec<crate::proto::Entry> = names
        .into_iter()
        .map(|n| {
            let folder = n.ends_with('/');
            let name = n.trim_end_matches('/').to_string();
            let path = format!("{base}{name}");
            let ignored =
                name == ".git" || ignore.matched_path_or_any_parents(p.root().join(&path), folder).is_ignore();
            let change = changed.iter().find(|(t, _)| *t == path).map(|(_, how)| how.clone());
            crate::proto::Entry { secret: p.class(&path) == Class::Secret, name, folder, ignored, change }
        })
        .collect();
    entries.sort_by_key(|e| !e.folder); // stable: names stay sorted within each
    Ok(Reply::Listed { entries, more })
}

/// One file's text for the panel. Secrets never preview; nor does a file that isn't text.
fn preview(p: &Project, rel: &str) -> Result<Reply> {
    if p.class(rel) == Class::Secret {
        return Err(format!("{rel} is a secret, so it isn't shown"));
    }
    let t = read(p, rel)?;
    if t.class == Class::Secret || t.outside {
        return Err(format!("{rel} is a secret or leads outside the project, so it isn't shown"));
    }
    if t.form == Form::Other {
        return Err(format!("{rel} isn't text, so it isn't shown"));
    }
    let size = t.bytes.len() as u64;
    Ok(Reply::Opened { content: String::from_utf8_lossy(&t.bytes).into_owned(), size })
}

/// Lines `from` on, at most `lines` of them and 2,000, within 30,000 letters; and a few words.
pub fn part(text: &str, from: usize, lines: Option<usize>) -> (String, String) {
    let all: Vec<&str> = text.lines().collect();
    let (start, mut shown, mut size) = (from.saturating_sub(1).min(all.len()), String::new(), 0);
    let mut end = start;
    for l in all.iter().skip(start).take(lines.unwrap_or(2000).min(2000)) {
        if size + l.len() > 30_000 {
            break;
        }
        (size, end) = (size + l.len() + 1, end + 1);
        shown.push_str(l);
        shown.push('\n');
    }
    if start > 0 || end < all.len() {
        shown += &format!("[lines {}-{end} of {}; read others with from and lines]", start + 1, all.len());
    }
    (shown, format!("{} lines", end - start))
}

/// Most lines and file names a search gives, and skipped files it names; letters in all, letters of one line, and time.
const HITS: usize = 100;
const HIT_NAMES: usize = 20;
const SKIPPED: usize = 5;
const HITS_SIZE: usize = 12_000;
const HIT_LINE: usize = 200;
/// Memory a pattern may take when read, in bytes.
const PATTERN_SIZE: usize = 256 << 10;
/// How far into one line a pattern looks, in bytes: the biggest took 10 s on a line of 2 MB.
const PATTERN_LINE: usize = 100_000;
const SEARCH_TIME: std::time::Duration = std::time::Duration::from_secs(10);

/// What a search found: files whose path holds the words, lines that do, and what it left out.
#[derive(Default)]
struct Hits {
    names: Vec<String>,
    lines: Vec<String>,
    size: usize,
    /// Files not opened because their name looks secret, by path.
    secret: Vec<String>,
    unread: usize,
    more: bool,
    /// The words were read as a pattern.
    pattern: bool,
    /// A line was too long for the pattern to see all of it.
    cut: bool,
}

/// `search_files`: lines holding `words` exactly, letter case ignored unless `words` has a capital,
/// as "path:line: text". If none do, `words` as a pattern if it looks like one, then any of its
/// parts between `|`. Secret files, `.git`,
/// ignored files, links and anything outside the project are never opened. Secret files are named
/// as skipped, as `list_files` names them, so ordinary code such as `secrets.rs` isn't missed.
pub fn search(
    p: &Project,
    words: &str,
    (rel, only): (&str, &str),
    stop: &dyn Fn() -> bool,
) -> Result<(String, String)> {
    let only = only_files(p, only)?;
    if words.trim().is_empty() || words.contains('\n') {
        return Err("Search for some words on one line".into());
    }
    if p.class(rel) == Class::Secret {
        return Err(format!("{rel}: secret files aren't searched"));
    }
    if p.open_dir(rel).is_err() {
        p.open_read(rel)?; // one file; says why if it's neither
    }
    let (hits, how) = look(p, words, (rel, &only), stop);
    let (files, lines) = (hits.names.len(), hits.lines.len());
    let mut out: Vec<String> = hits.names.iter().map(|n| format!("file: {n}")).chain(hits.lines).collect();
    if hits.pattern {
        out.insert(0, "[nothing has these exact words, so they were read as a pattern]".into());
    }
    if out.is_empty() {
        let case = if any_case(&[words]) {
            "small and capital letters count as the same"
        } else {
            "capitals count, as you used one"
        };
        out.push(format!("Nothing found. It looks for these exact words, {how}; {case}. Try fewer or other words."));
    }
    if hits.more {
        out.push("[there is more: search a folder or for more words]".into());
    }
    if !hits.secret.is_empty() {
        let rest = hits.secret.len().saturating_sub(SKIPPED);
        let more = if rest > 0 { format!(" and {rest} more") } else { String::new() };
        let named = hits.secret[..hits.secret.len().min(SKIPPED)].join(", ");
        out.push(format!("[not searched, as their names look secret: {named}{more}]"));
    }
    if hits.cut {
        out.push("[a pattern looks only at the first 100,000 letters of a line; some are longer]".into());
    }
    if hits.unread > 0 {
        out.push(format!("[{} files weren't searched: over 2 MB, or they couldn't be read]", hits.unread));
    }
    let you = if files > 0 { format!("{lines} lines, {files} file names") } else { format!("{lines} lines") };
    Ok((out.join("\n"), you))
}

/// Looks for `words` exactly, then as a pattern, then for its parts, until something is found. Also
/// says how a pattern was taken.
fn look(p: &Project, words: &str, within: Within, stop: &dyn Fn() -> bool) -> (Hits, String) {
    let none = |h: &Hits| h.names.is_empty() && h.lines.is_empty() && !h.more;
    let mut hits = search_for(p, &exact(&[words]), within, stop);
    let (mut how, pattern) = ("not a pattern".to_string(), pattern(words));
    if none(&hits)
        && let Some(pattern) = pattern
    {
        match pattern {
            Ok(re) => {
                how = "or this pattern".into();
                let cut = std::cell::Cell::new(false);
                let at = |text: &str| {
                    cut.set(cut.get() || text.len() > PATTERN_LINE);
                    let text = &text[..text.floor_char_boundary(PATTERN_LINE)];
                    re.find(text).map(|m| text[..m.start()].chars().count())
                };
                hits = search_for(p, &at, within, stop);
                (hits.pattern, hits.cut) = (!none(&hits), cut.get());
            }
            Err(why) => how = why,
        }
    }
    if none(&hits) && words.contains('|') {
        let parts: Vec<&str> = words.split('|').map(str::trim).filter(|w| !w.is_empty()).collect();
        hits = search_for(p, &exact(&parts), within, stop);
    }
    (hits, how)
}

/// Which files a search opens: those matching `only`, such as `*.rs` or `src/**/*.{js,ts}`, read
/// as one line of a `.gitignore`; all if it's empty. It only narrows: ignored files stay closed.
fn only_files(p: &Project, only: &str) -> Result<Option<ignore::gitignore::Gitignore>> {
    if only.trim().is_empty() {
        return Ok(None);
    }
    let wrong = || format!("{}: give file names such as *.rs or src/**/*.ts", crate::tools::visible(only, true));
    if only.starts_with(['!', '#']) || only.contains('\n') {
        return Err(wrong());
    }
    let mut b = ignore::gitignore::GitignoreBuilder::new(p.root());
    b.add_line(None, only.trim()).map_err(|_| wrong())?;
    b.build().map(Some).map_err(|_| wrong())
}

/// Whether letter case is ignored: yes, unless the words have a capital.
fn any_case(words: &[&str]) -> bool {
    !words.iter().any(|w| w.chars().any(char::is_uppercase))
}

/// Where in a text the words are, in letters from its start.
type Finds<'a> = dyn Fn(&str) -> Option<usize> + 'a;

/// Finds any of `words` exactly.
fn exact<'a>(words: &'a [&'a str]) -> impl Fn(&str) -> Option<usize> + 'a {
    let any_case = any_case(words);
    move |text| {
        let low = any_case.then(|| text.to_lowercase());
        let text = low.as_deref().unwrap_or(text);
        words.iter().find_map(|w| text.find(w).map(|at| text[..at].chars().count()))
    }
}

/// `words` as a pattern, if they have a sign only patterns use; or why they can't be one. The
/// library's time grows with the text only, never out of hand, and `PATTERN_SIZE` bounds the rest.
fn pattern(words: &str) -> Option<Result<Regex>> {
    if !words.contains(['\\', '*', '+', '?', '[', '^', '$']) {
        return None;
    }
    let mut plain = String::new(); // without \S and the like, whose capital isn't a letter to find
    let mut letters = words.chars();
    while let Some(c) = letters.next() {
        if c == '\\' {
            letters.next();
        } else {
            plain.push(c)
        }
    }
    let syntax = regex_automata::util::syntax::Config::new().case_insensitive(any_case(&[&plain]));
    let size = Regex::config().nfa_size_limit(Some(PATTERN_SIZE));
    Some(match Regex::builder().configure(size).syntax(syntax).build(words) {
        Ok(re) if re.is_match("") => Err("not a pattern, as this one fits every line".into()),
        Ok(re) => Ok(re),
        Err(e) if e.size_limit().is_some() => Err("not a pattern, as this one is too big".into()),
        Err(_) => Err("not a pattern, as this isn't a whole one".into()),
    })
}

type Within<'a> = (&'a str, &'a Option<ignore::gitignore::Gitignore>);

fn search_for(p: &Project, holds: &Finds, (rel, only): Within, stop: &dyn Fn() -> bool) -> Hits {
    let (mut hits, began) = (Hits::default(), std::time::Instant::now());
    let over = || stop() || began.elapsed() > SEARCH_TIME;
    let walk = p.walk(rel.trim_end_matches('/')).sort_by_file_name(|a, b| a.cmp(b)).build();
    for e in walk.flatten().filter(|e| e.file_type().is_some_and(|t| t.is_file())) {
        if over() || hits.lines.len() >= HITS || hits.size >= HITS_SIZE {
            hits.more = true;
            break;
        }
        let Some(path) = e.path().strip_prefix(p.root()).ok().and_then(Path::to_str) else { continue };
        if only.as_ref().is_some_and(|o| !o.matched_path_or_any_parents(e.path(), false).is_ignore()) {
            continue;
        }
        let shown = crate::tools::visible(path, false);
        if !matches!(p.class(path), Class::Normal | Class::Control) {
            hits.secret.extend((p.class(path) == Class::Secret).then_some(shown));
            continue;
        }
        if holds(path).is_some() {
            hits.more |= hits.names.len() >= HIT_NAMES;
            hits.names.extend((hits.names.len() < HIT_NAMES).then(|| shown.clone()));
        }
        // Read as read_file would: what was opened is judged, not only its name.
        let Ok(text) = read(p, path) else {
            hits.unread += 1;
            continue;
        };
        if text.outside || !matches!(text.class, Class::Normal | Class::Control) || text.form == Form::Other {
            continue;
        }
        let mut key_block = false; // lines of a private key are neither searched nor shown
        for (n, line) in String::from_utf8_lossy(&text.bytes).lines().enumerate() {
            key_block |= line.contains("-----BEGIN ") && line.contains("PRIVATE KEY");
            if key_block {
                key_block = !line.contains("-----END ");
                continue;
            }
            // Keys are hidden before anything is looked for or cut: half of one is never shown, and
            // what's found never depends on one, or a key could be guessed letter by letter.
            let line = crate::secrets::hide_keys(line);
            if over() {
                hits.more = true;
                break;
            }
            let Some(at) = holds(&line) else { continue };
            if hits.lines.len() >= HITS || hits.size >= HITS_SIZE {
                hits.more = true;
                break;
            }
            // A very long line, such as minified code, is shown around the words.
            let from = if line.chars().count() > HIT_LINE { at.saturating_sub(HIT_LINE / 3) } else { 0 };
            let part: String = line.chars().skip(from).take(HIT_LINE).collect();
            let hit = format!("{shown}:{}: {}", n + 1, part.trim_end());
            hits.size += hit.len() + 1;
            hits.lines.push(hit);
        }
    }
    hits
}

/// Time Machine skips a folder that has this mark, and everything inside it.
pub const NO_BACKUP: (&str, &[u8]) = ("com.apple.metadata:com_apple_backup_excludeItem", b"com.apple.backupd");

/// The undo folder for a chat, made if missing, readable only by you. The whole `undo` folder
/// is kept out of Time Machine (section 8): the copies live 24 hours and may hold old text.
pub fn undo_folder(data: &Path, chat: i64) -> Result<OwnedFd> {
    let path = data.join("undo").join(chat.to_string());
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&path)
        .map_err(|e| format!("Couldn't make the undo folder: {e}"))?;
    let open = |p: &Path| {
        openat(rustix::fs::CWD, p, OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW, Mode::empty())
            .map_err(|e| e.to_string())
    };
    let top = open(&data.join("undo"))?;
    rustix::fs::fsetxattr(&top, NO_BACKUP.0, NO_BACKUP.1, rustix::fs::XattrFlags::empty())
        .map_err(|e| format!("Couldn't keep the undo folder out of Time Machine: {e}"))?;
    open(&path)
}

/// How much the undo folder holds now, in bytes.
pub fn undo_size(data: &Path) -> u64 {
    let files = |d: &Path| std::fs::read_dir(d).into_iter().flatten().flatten();
    files(&data.join("undo"))
        .flat_map(|chat| files(&chat.path()).collect::<Vec<_>>())
        .filter_map(|f| f.metadata().ok())
        .map(|m| m.len())
        .sum()
}

/// Clean-up (Backend 2 section 8): each copy past its 24 hours is removed, its record kept so
/// undo says the copy is gone. `strays` also removes files no record names and folders of
/// deleted chats: only at opening, before anything else writes there. Answers how many went.
pub fn clean(db: &Db, strays: bool) -> Result<u32> {
    let undo = db.dir().join("undo");
    let mut n = 0;
    for (row, chat, file) in db.expired_copies(crate::db::now())? {
        match std::fs::remove_file(undo.join(chat.to_string()).join(&file)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.to_string()),
            _ => n += 1,
        }
        db.copy_gone(row)?;
    }
    if !strays {
        return Ok(n);
    }
    let (chats, kept) = db.kept_copies()?;
    for folder in std::fs::read_dir(&undo).into_iter().flatten().flatten() {
        let name = folder.file_name().to_string_lossy().into_owned();
        if !name.parse::<Id>().is_ok_and(|c| chats.contains(&c)) {
            n += std::fs::remove_dir_all(folder.path()).is_ok() as u32;
            continue;
        }
        for f in std::fs::read_dir(folder.path()).into_iter().flatten().flatten() {
            let key = format!("{name}/{}", f.file_name().to_string_lossy());
            if !kept.contains(&key) {
                n += std::fs::remove_file(f.path()).is_ok() as u32;
            }
        }
    }
    Ok(n)
}

/// The later checks for a late save (step 15): before the next edit to the file and when the
/// task ends. `expect` is what the undo copy should hold. If an editor wrote to it, that save is
/// put back on top and what came out (the agent's version) is kept as a new copy, so nothing is
/// lost. Answers the save's fingerprint and the new copy's name, if anything came out.
pub type Late = Option<(String, Option<String>)>;
pub fn late_again(p: &Project, rel: &str, undo: &OwnedFd, copy: &str, expect: &str) -> Result<Late> {
    let (yours, _) = read_at(undo, copy)?;
    if fingerprint(&yours) == expect {
        return Ok(None);
    }
    let (dir, name, _) = p.open_parent(rel, false)?;
    let (temp, _) = write_temp(&dir, &yours, 0o644)?;
    let put = match swap(&dir, &temp, &name) {
        Ok(()) => move_out(&dir, &temp, undo).map(Some),
        // The agent had deleted it, so nothing comes out.
        Err(_) => renameat_with(&dir, temp.as_str(), &dir, name.as_str(), RenameFlags::NOREPLACE)
            .map(|()| None)
            .map_err(|e| e.to_string()),
    };
    let kept = put.inspect_err(|_| {
        let _ = unlinkat(&dir, temp.as_str(), AtFlags::empty());
    })?;
    rustix::fs::fsync(&dir).map_err(|e| e.to_string())?;
    Ok(Some((fingerprint(&yours), kept)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::tests::Tmp;
    use crate::guard::{Decision, Facts, Mode, confirm, decide, tests::base};
    use crate::paths::tests::project;

    fn auth(kind: Kind, rel: &str, contents: String) -> Authorized {
        let f = Facts { mode: Mode::AcceptEdits, kind, target: rel.into(), contents, ..base() };
        match decide(f.clone()) {
            Decision::Allow(a) => a,
            Decision::Ask(q) => match confirm(&q, f) {
                Decision::Allow(a) => a,
                other => panic!("{other:?}"),
            },
            other => panic!("{other:?}"),
        }
    }

    struct Setup {
        t: Tmp,
        p: Project,
        undo: OwnedFd,
    }

    fn setup() -> Setup {
        let (t, p) = project();
        let undo = undo_folder(&t.0.join("data"), 1).unwrap();
        Setup { t, p, undo }
    }

    impl Setup {
        fn path(&self, rel: &str) -> std::path::PathBuf {
            self.t.0.join("project").join(rel)
        }
        fn copies(&self) -> Vec<String> {
            let dir = self.t.0.join("data/undo/1");
            std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect()
        }
        fn temps(&self) -> Vec<std::path::PathBuf> {
            std::fs::read_dir(self.path("src"))
                .unwrap()
                .map(|e| e.unwrap().path())
                .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with(TEMP))
                .collect()
        }
        fn edit(&self, old: &str, new: &str, keep: bool) -> Result<Saved> {
            let text = read(&self.p, "src/main.rs")?;
            let after = replace(&text.bytes, old, new)?;
            let a = auth(Kind::Edit, "src/main.rs", change(&text.fingerprint, &after));
            edit(a, &self.p, &text.fingerprint, &after, Undo { dir: &self.undo, keep })
        }
    }

    const OLD: &str = "fn main() {}\n";
    const NEW: &str = "fn main() { run() }\n";

    #[test]
    fn filevault_is_read_from_its_first_line_and_unknown_otherwise() {
        assert_eq!(filevault_said("FileVault is On.\n"), Some(true));
        assert_eq!(filevault_said("FileVault is Off.\n"), Some(false));
        assert_eq!(filevault_said("FileVault is On.\nEncryption in progress: 40 %\n"), Some(true));
        assert_eq!(filevault_said("FileVault is Off, but\n"), None);
        assert_eq!(filevault_said(""), None);
        assert!(filevault().is_some(), "this Mac's fdesetup answers");
    }

    #[test]
    fn an_edit_is_saved_and_the_old_file_kept() {
        let s = setup();
        let text = read(&s.p, "src/main.rs").unwrap();
        assert_eq!((text.form, text.class, text.outside), (Form::Utf8, Class::Normal, false));
        let Saved::Done { copy: Some(copy) } = s.edit("{}", "{ run() }", true).unwrap() else { panic!() };
        assert_eq!(std::fs::read_to_string(s.path("src/main.rs")).unwrap(), NEW);
        assert_eq!(std::fs::read_to_string(s.t.0.join("data/undo/1").join(&copy)).unwrap(), OLD);
        assert_eq!(s.edit("run()", "go()", false).unwrap(), Saved::Done { copy: None }, "one copy per message");
        assert_eq!(s.copies().len(), 1);
        assert!(s.temps().is_empty());
        let mode = std::fs::metadata(s.t.0.join("data/undo/1")).unwrap().permissions();
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&mode) & 0o777, 0o700);
    }

    #[test]
    fn replacing_needs_text_found_exactly_once() {
        assert_eq!(replace(b"a b a", "b", "c").unwrap(), b"a c a");
        assert!(replace(b"a b a", "a", "c").unwrap_err().contains("2 times"));
        assert!(replace(b"a b a", "z", "c").unwrap_err().contains("isn't in"));
        assert!(replace(b"a", "", "c").is_err());
        assert!(replace(b"\x00\x01binary", "b", "c").unwrap_err().contains("isn't UTF-8"));
        assert!(replace(b"\xff\xfeh\x00i\x00", "h", "c").is_err(), "UTF-16");
    }

    #[test]
    fn a_failed_edit_is_shown_the_closest_lines_as_they_are() {
        let file = b"use a;\n\nfn total(x: u32) -> u32 {\n    let y = x + 1;\n    y * 2\n}\n\nfn other() {}\n";
        let (said, lines) = near(file, "fn total(x: u32) -> u32 {\n  let y = x + 1;\n  y * 2\n}", "z").unwrap();
        assert!(said.starts_with("Only spaces or line breaks differ. Lines 2 to 7"), "{said}");
        assert!(lines.unwrap().contains("\n    let y = x + 1;\n    y * 2\n"), "with their real spaces");
        let (said, lines) = near(file, "fn total(x: u32) -> u32 {\n    y * 3\n}", "z").unwrap();
        assert!(said.starts_with("Lines ") && lines.unwrap().contains("    y * 2"), "a line left out, another wrong");
        assert_eq!(near(file, "class Basket(Shop):\n    pass", "z"), None, "nothing is close");
        assert_eq!(near(b"", "x", "z"), None);
        let windows = near(b"one two\r\n\tthree four\r\n", "one two\n    three four", "z").unwrap();
        assert!(windows.0.starts_with("Only spaces"), "{windows:?}");
    }

    #[test]
    fn a_failed_edit_says_where_repeats_are_and_if_its_already_done() {
        let (said, lines) = near(b"a b\nc\na b\n", "a b", "d").unwrap();
        assert!(said.starts_with("It starts on lines 1, 3. ") && lines.is_none(), "{said}");
        let many = near("x = 1\n".repeat(9).as_bytes(), "x = 1", "d").unwrap().0;
        assert!(many.starts_with("It starts on lines 1, 2, 3, 4, 5 and others."), "{many}");
        let done = near(b"one\nlet total = 2;\n", "let total = 1;", "let total = 2;").unwrap();
        assert_eq!(done, ("The new text is already in the file, on line 2".into(), None));
    }

    #[test]
    fn attack_b_a_failed_edit_shows_no_lines_of_a_file_holding_a_key() {
        let k = ["PRIVATE", "KEY"].join(" "); // in pieces, so the secret check doesn't take it for a real one
        let text = format!("let a = 1;\n-----BEGIN {k}-----\nMIIEabc\nMIIEdef\n-----END {k}-----\n");
        let (said, lines) = near(text.as_bytes(), "MIIEabc\nMIIEdeg", "z").unwrap();
        assert!(lines.is_none() && !said.contains("MIIE"), "{said}");
    }

    #[test]
    fn line_endings_and_the_utf8_marker_are_kept() {
        let crlf = replace(b"one\r\ntwo\r\nthree\r\n", "one\ntwo", "one\nTWO").unwrap();
        assert_eq!(crlf, b"one\r\nTWO\r\nthree\r\n");
        let mixed = replace(b"a\r\nb\nc\r\n", "b", "B").unwrap();
        assert_eq!(mixed, b"a\r\nB\nc\r\n", "untouched lines stay exactly as they were");
        assert_eq!(replace(b"\xEF\xBB\xBFhi", "hi", "yo").unwrap(), b"\xEF\xBB\xBFyo");
        assert_eq!(replace(b"no end", "end", "stop").unwrap(), b"no stop", "no final line break added");
        assert_eq!(form(b"\xEF\xBB\xBFhi"), Form::Utf8Marked);
    }

    #[test]
    fn permissions_and_tags_are_kept() {
        let s = setup();
        let main = s.path("src/main.rs");
        std::fs::set_permissions(&main, std::os::unix::fs::PermissionsExt::from_mode(0o750)).unwrap();
        let tag = "com.apple.metadata:_kMDItemUserTags";
        rustix::fs::setxattr(&main, tag, b"red", rustix::fs::XattrFlags::empty()).unwrap();
        s.edit("{}", "{ run() }", true).unwrap();
        let mode = std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&main).unwrap().permissions());
        assert_eq!(mode & 0o777, 0o750);
        let mut v = [0u8; 16];
        let n = rustix::fs::getxattr(&main, tag, &mut v[..]).unwrap();
        assert_eq!(&v[..n], b"red");
    }

    #[test]
    fn a_changed_file_or_another_change_is_refused() {
        let s = setup();
        let text = read(&s.p, "src/main.rs").unwrap();
        std::fs::write(s.path("src/main.rs"), "fn main() { changed() }\n").unwrap();
        let after = NEW.as_bytes();
        let a = auth(Kind::Edit, "src/main.rs", change(&text.fingerprint, after));
        let e = edit(a, &s.p, &text.fingerprint, after, Undo { dir: &s.undo, keep: true }).unwrap_err();
        assert!(e.contains("read it again"), "{e}");
        let a = auth(Kind::Edit, "src/main.rs", change(&text.fingerprint, b"something else"));
        let e = edit(a, &s.p, &text.fingerprint, after, Undo { dir: &s.undo, keep: true }).unwrap_err();
        assert!(e.contains("isn't the one the Guard allowed"));
        let a = auth(Kind::Edit, "src/other.rs", change(&text.fingerprint, after));
        assert!(edit(a, &s.p, &text.fingerprint, after, Undo { dir: &s.undo, keep: true }).is_err());
        let a = auth(Kind::Create, "src/main.rs", change(&text.fingerprint, after));
        let e = edit(a, &s.p, &text.fingerprint, after, Undo { dir: &s.undo, keep: true }).unwrap_err();
        assert!(e.contains("isn't the one the Guard allowed"), "a create allowed is not an edit allowed");
    }

    /// Saves like an editor does: a new file renamed over the old one.
    fn editor_save(path: &Path, text: &str) {
        let t = path.with_file_name("editor.tmp");
        std::fs::write(&t, text).unwrap();
        std::fs::rename(&t, path).unwrap();
    }

    #[test]
    fn your_save_at_the_same_moment_is_kept() {
        let s = setup();
        let main = s.path("src/main.rs");
        let m = main.clone();
        DURING.with(|d| *d.borrow_mut() = Some((3, Box::new(move || editor_save(&m, "yours\n")))));
        let saved = s.edit("{}", "{ run() }", true);
        DURING.with(|d| *d.borrow_mut() = None);
        assert_eq!(saved.unwrap(), Saved::Conflict);
        assert_eq!(std::fs::read_to_string(&main).unwrap(), "yours\n");
        assert!(s.temps().is_empty());
    }

    #[test]
    fn a_late_save_to_the_old_file_is_put_back() {
        let s = setup();
        let undo = s.t.0.join("data/undo/1");
        DURING.with(|d| {
            *d.borrow_mut() = Some((
                6,
                Box::new(move || {
                    let copy = std::fs::read_dir(&undo).unwrap().next().unwrap().unwrap().path();
                    std::fs::write(copy, "late save\n").unwrap();
                }),
            ))
        });
        let saved = s.edit("{}", "{ run() }", true);
        DURING.with(|d| *d.borrow_mut() = None);
        assert!(matches!(saved.unwrap(), Saved::Done { copy: Some(_) }));
        assert_eq!(std::fs::read_to_string(s.path("src/main.rs")).unwrap(), "late save\n");
        assert!(s.temps().is_empty());
    }

    #[test]
    fn a_late_save_found_later_is_put_back_and_the_agents_version_kept() {
        let s = setup();
        let main = s.path("src/main.rs");
        let old = std::fs::read(&main).unwrap();
        let Saved::Done { copy: Some(copy) } = s.edit("{}", "{ run() }", true).unwrap() else { panic!() };
        let agents = std::fs::read(&main).unwrap();
        let at = |c: &str| s.t.0.join("data/undo/1").join(c);
        assert_eq!(late_again(&s.p, "src/main.rs", &s.undo, &copy, &fingerprint(&old)).unwrap(), None);
        std::fs::write(at(&copy), "late save\n").unwrap(); // an editor that held the old file
        let (yours, kept) = late_again(&s.p, "src/main.rs", &s.undo, &copy, &fingerprint(&old)).unwrap().unwrap();
        assert_eq!(yours, fingerprint(b"late save\n"));
        assert_eq!(std::fs::read_to_string(&main).unwrap(), "late save\n", "your save is on top");
        assert_eq!(std::fs::read(at(&kept.unwrap())).unwrap(), agents, "the agent's version is kept");
        assert_eq!(late_again(&s.p, "src/main.rs", &s.undo, &copy, &yours).unwrap(), None, "found once");
        std::fs::remove_file(&main).unwrap(); // the agent deleted it, then the editor saved
        std::fs::write(at(&copy), "later\n").unwrap();
        let (_, kept) = late_again(&s.p, "src/main.rs", &s.undo, &copy, &yours).unwrap().unwrap();
        assert_eq!((std::fs::read_to_string(&main).unwrap().as_str(), kept), ("later\n", None));
        assert!(s.temps().is_empty());
    }

    #[test]
    fn the_undo_folder_is_kept_out_of_time_machine() {
        // `tmutil isexcluded` can't tell: macOS already keeps temporary folders out. So read
        // the mark itself, which Time Machine reads (and `tmutil addexclusion` writes).
        let s = setup();
        let mut mark = [0u8; 64];
        let n = rustix::fs::getxattr(s.t.0.join("data/undo"), NO_BACKUP.0, &mut mark[..]).unwrap();
        assert_eq!(&mark[..n], NO_BACKUP.1);
    }

    #[test]
    fn a_crash_at_any_step_leaves_the_old_file_or_the_new_never_a_mix() {
        for at in 1..=6 {
            let s = setup();
            CRASH_AT.with(|c| c.set(at));
            let e = s.edit("{}", "{ run() }", true);
            CRASH_AT.with(|c| c.set(0));
            assert!(e.unwrap_err().contains("crashed"), "step {at}");
            let now = std::fs::read_to_string(s.path("src/main.rs")).unwrap();
            assert!(now == OLD || now == NEW, "step {at}: {now:?}");
            assert_eq!(now == NEW, at >= 4, "step {at}: swapped from step 4 on");
            for temp in s.temps() {
                let other = std::fs::read_to_string(temp).unwrap();
                assert!(
                    other != now && (other == OLD || other == NEW),
                    "step {at}: the leftover holds the other whole version"
                );
            }
        }
    }

    #[test]
    fn attack_l_a_full_disk_mid_edit_leaves_the_old_file_and_nothing_half_written() {
        for (after, swapped) in [(0, false), (1, true)] {
            let s = setup();
            FULL_AFTER.with(|f| f.set(Some(after))); // 0: the new version; 1: the undo copy
            let e = s.edit("{}", "{ run() }", true).unwrap_err();
            FULL_AFTER.with(|f| f.set(None));
            assert!(e.starts_with(FULL), "{e}");
            assert_eq!(e.ends_with("swapped back"), swapped, "{e}");
            assert_eq!(std::fs::read_to_string(s.path("src/main.rs")).unwrap(), OLD);
            assert!(s.temps().is_empty() && s.copies().is_empty(), "nothing half-written");
        }
    }

    #[test]
    fn attack_l_a_copy_goes_back_by_moving_it_even_on_a_full_disk() {
        let s = setup();
        let Saved::Done { copy: Some(copy) } = s.edit("{}", "{ run() }", true).unwrap() else { panic!() };
        FULL_AFTER.with(|f| f.set(Some(0)));
        let put = return_copy(&s.p, "src/main.rs", &fingerprint(NEW.as_bytes()), &copy, &s.undo);
        FULL_AFTER.with(|f| f.set(None));
        put.unwrap();
        assert_eq!(std::fs::read_to_string(s.path("src/main.rs")).unwrap(), OLD);
        assert!(s.temps().is_empty() && s.copies().is_empty());
        std::fs::write(s.path("src/main.rs"), "yours\n").unwrap();
        assert!(take_away(&s.p, "src/main.rs", &fingerprint(OLD.as_bytes())).is_err(), "your edit is left alone");
    }

    #[test]
    fn clean_up_removes_copies_past_24_hours_and_at_opening_strays() {
        let t = Tmp::new();
        let db = Db::open(&t.0).unwrap().0;
        let (_, m) = db.create_chat("hi", None, None).unwrap();
        let undo = db.dir().join("undo");
        for f in ["1/old", "1/new", "1/stray", "77/gone"] {
            std::fs::create_dir_all(undo.join(f).parent().unwrap()).unwrap();
            std::fs::write(undo.join(f), "x").unwrap();
        }
        db.add_copy(m, "a.txt", "edited", ("b", "a"), Some("old")).unwrap();
        db.add_copy(m, "b.txt", "edited", ("b", "a"), Some("new")).unwrap();
        db.conn().execute("UPDATE copies SET expires = 1 WHERE file = 'old'", []).unwrap();
        assert_eq!(undo_size(db.dir()), 4);
        assert_eq!(clean(&db, false).unwrap(), 1);
        assert!(!undo.join("1/old").exists() && undo.join("1/new").exists());
        assert!(undo.join("1/stray").exists() && undo.join("77").exists(), "strays wait for opening");
        assert!(
            kept(&undo_folder(db.dir(), 1).unwrap(), &db.checkpoint(m).unwrap()[0]).unwrap_err().contains("24 hours")
        );
        assert_eq!(clean(&db, true).unwrap(), 2);
        assert!(!undo.join("1/stray").exists() && !undo.join("77").exists() && undo.join("1/new").exists());
        drop(t);
    }

    #[test]
    fn create_makes_folders_and_a_plain_file() {
        let s = setup();
        let a = auth(Kind::Create, "src/a/b/new.rs", change("", b"new\n"));
        assert_eq!(create(a, &s.p, b"new\n").unwrap(), vec!["src/a", "src/a/b"]);
        let path = s.path("src/a/b/new.rs");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new\n");
        let mode = std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&path).unwrap().permissions());
        assert_eq!(mode & 0o111, 0, "never runnable");
        for at in 1..=2 {
            CRASH_AT.with(|c| c.set(at));
            let a = auth(Kind::Create, "src/c.rs", change("", b"c\n"));
            assert!(create(a, &s.p, b"c\n").is_err());
            CRASH_AT.with(|c| c.set(0));
            assert!(!s.path("src/c.rs").exists(), "step {at}");
        }
    }

    #[test]
    fn delete_keeps_a_copy_and_checks_it_is_gone() {
        let s = setup();
        let fp = hash_file(&File::open(s.path("src/main.rs")).unwrap()).unwrap();
        let a = auth(Kind::Delete, "src/main.rs", "wrong".into());
        assert!(delete(a, &s.p, Undo { dir: &s.undo, keep: true }).unwrap_err().contains("changed since"));
        let a = auth(Kind::Delete, "src/main.rs", fp);
        let copy = delete(a, &s.p, Undo { dir: &s.undo, keep: true }).unwrap().unwrap();
        assert!(!s.path("src/main.rs").exists());
        assert_eq!(std::fs::read_to_string(s.t.0.join("data/undo/1").join(copy)).unwrap(), OLD);
    }

    #[test]
    fn attack_a_a_folder_swapped_for_a_link_before_the_trash_moves_nothing_outside() {
        let s = setup();
        let outside = s.t.0.join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("main.rs"), "yours, outside\n").unwrap();
        let fp = hash_file(&File::open(s.path("src/main.rs")).unwrap()).unwrap();
        let (src, away, out) = (s.path("src"), s.path("src-moved"), outside.clone());
        let swap = move || {
            std::fs::rename(&src, &away).unwrap();
            std::os::unix::fs::symlink(&out, &src).unwrap();
        };
        DURING.with(|d| *d.borrow_mut() = Some((1, Box::new(swap))));
        let r = delete(auth(Kind::Delete, "src/main.rs", fp), &s.p, Undo { dir: &s.undo, keep: false });
        DURING.with(|d| *d.borrow_mut() = None);
        assert!(outside.join("main.rs").exists(), "the file outside is untouched: {r:?}");
        assert!(r.is_ok() && !s.path("src-moved/main.rs").exists(), "the checked file went: {r:?}");
    }

    #[test]
    fn attack_a_pipes_and_devices_are_refused_without_hanging() {
        let s = setup();
        let st = std::process::Command::new("/usr/bin/mkfifo").arg(s.path("pipe")).status().unwrap();
        assert!(st.success());
        assert!(s.p.open_read("pipe").unwrap_err().contains("not an ordinary file"));
        std::os::unix::fs::symlink("/dev/zero", s.path("zero")).unwrap();
        assert!(s.p.open_read("zero").is_err());
    }

    #[test]
    fn attack_a_a_link_swapped_in_mid_edit_is_refused() {
        let s = setup();
        let text = read(&s.p, "src/main.rs").unwrap();
        let after = NEW.as_bytes();
        let a = auth(Kind::Edit, "src/main.rs", change(&text.fingerprint, after));
        let main = s.path("src/main.rs");
        std::fs::remove_file(&main).unwrap();
        std::os::unix::fs::symlink(s.t.0.join("outside/private.txt"), &main).unwrap();
        assert!(edit(a, &s.p, &text.fingerprint, after, Undo { dir: &s.undo, keep: true }).is_err());
        assert_eq!(std::fs::read_to_string(s.t.0.join("outside/private.txt")).unwrap(), "private\n");
        assert!(std::fs::symlink_metadata(&main).unwrap().file_type().is_symlink(), "the link is left as it was");
        // A file with the very same text: only its being a link tells them apart.
        std::fs::write(s.t.0.join("outside/same.rs"), OLD).unwrap();
        std::fs::remove_file(&main).unwrap();
        std::os::unix::fs::symlink(s.t.0.join("outside/same.rs"), &main).unwrap();
        let a = auth(Kind::Edit, "src/main.rs", change(&text.fingerprint, after));
        let e = edit(a, &s.p, &text.fingerprint, after, Undo { dir: &s.undo, keep: true }).unwrap_err();
        assert!(e.contains("a link"), "{e}");
    }

    #[test]
    fn attack_a_create_never_overwrites_even_by_a_race() {
        let s = setup();
        let target = s.path("src/race.rs");
        let t = target.clone();
        DURING.with(|d| *d.borrow_mut() = Some((2, Box::new(move || std::fs::write(&t, "theirs\n").unwrap()))));
        let a = auth(Kind::Create, "src/race.rs", change("", b"ours\n"));
        let e = create(a, &s.p, b"ours\n");
        DURING.with(|d| *d.borrow_mut() = None);
        assert!(e.unwrap_err().contains("already exists"));
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "theirs\n");
        assert!(s.temps().is_empty());
    }

    #[test]
    fn attack_a_a_hard_linked_file_is_never_written() {
        let s = setup();
        let outside = s.t.0.join("outside/private.txt");
        std::fs::hard_link(&outside, s.path("src/linked.txt")).unwrap();
        let text = read(&s.p, "src/linked.txt").unwrap();
        assert!(text.outside);
        let after = b"changed\n";
        let a = auth(Kind::Edit, "src/linked.txt", change(&text.fingerprint, after));
        let e = edit(a, &s.p, &text.fingerprint, after, Undo { dir: &s.undo, keep: true }).unwrap_err();
        assert!(e.contains("hard link"), "{e}");
        assert_eq!(std::fs::read_to_string(outside).unwrap(), "private\n");
    }

    #[test]
    fn a_read_part_is_lines_from_a_start_within_its_limits() {
        let text: String = (1..=5).map(|i| format!("l{i}\n")).collect();
        assert_eq!(part(&text, 1, None), (text.clone(), "5 lines".into()));
        let (two, you) = part(&text, 2, Some(2));
        assert_eq!(
            (two.as_str(), you.as_str()),
            ("l2\nl3\n[lines 2-3 of 5; read others with from and lines]", "2 lines")
        );
        let many: String = (0..3000).map(|_| "x\n").collect();
        assert_eq!(part(&many, 1, None).1, "2000 lines", "at most 2,000 lines");
        let wide = "y".repeat(20_000) + "\n" + &"z".repeat(20_000);
        assert_eq!(part(&wide, 1, None).1, "1 lines", "within 30,000 letters");
        assert_eq!(part(&text, 9, None).1, "0 lines", "past the end is empty");
    }

    #[test]
    fn a_listing_names_at_most_500() {
        let (t, p) = crate::paths::tests::project();
        for i in 0..510 {
            std::fs::write(t.0.join("project").join(format!("f{i:03}")), "").unwrap();
        }
        let names = list(&p, ".").unwrap();
        assert_eq!((names.len(), names[0].as_str()), (500, "f000"));
    }

    #[test]
    fn a_listing_shows_the_folders_inside_nearest_first_within_its_limits() {
        let s = setup();
        let put = |rel: &str| {
            std::fs::create_dir_all(s.path(rel).parent().unwrap()).unwrap();
            std::fs::write(s.path(rel), "x").unwrap();
        };
        ["lib/a.rs", "lib/deep/b.rs", "lib/deep/er/c.rs", "node_modules/z/q.js", ".ssh/id", ".git/config"]
            .into_iter()
            .for_each(put);
        std::fs::write(s.path(".gitignore"), "node_modules/\n").unwrap();
        let seen = inside(&s.p, ".");
        assert!(seen.contains("\nlib/: a.rs deep/\n") && seen.contains("\nlib/deep/: b.rs er/"), "{seen}");
        assert!(seen.find("src/:").unwrap() < seen.find("lib/deep/:").unwrap(), "nearest first: {seen}");
        for gone in ["c.rs", "q.js", "id", "config"] {
            assert!(!seen.contains(gone), "{gone} in {seen}");
        }
        assert_eq!(inside(&s.p, "lib"), "\nlib/deep/: b.rs er/\nlib/deep/er/: c.rs", "three deep from there");
        (0..60).for_each(|i| put(&format!("many/f{i:02}")));
        assert!(inside(&s.p, ".").contains(" f39 and 20 more"));
        (0..200).for_each(|i| put(&format!("wide/folder-{i:03}/some-file-name.txt")));
        let seen = inside(&s.p, ".");
        assert!(seen.len() < INSIDE + 100 && seen.ends_with("list one to see inside]"), "{}", seen.len());
    }

    #[test]
    fn a_search_can_keep_to_some_files_but_never_opens_ignored_ones() {
        let s = setup();
        for (rel, text) in [("a.rs", "apple"), ("lib/b.rs", "apple"), ("lib/c.ts", "apple"), ("out.rs", "apple")] {
            std::fs::create_dir_all(s.path(rel).parent().unwrap()).unwrap();
            std::fs::write(s.path(rel), text).unwrap();
        }
        std::fs::write(s.path(".gitignore"), "out.rs\n").unwrap();
        let found = |only: &str| search(&s.p, "apple", ("", only), &|| false).map(|f| f.0);
        assert_eq!(found("*.rs").unwrap(), "a.rs:1: apple\nlib/b.rs:1: apple");
        assert_eq!(found("lib/*.{rs,ts}").unwrap(), "lib/b.rs:1: apple\nlib/c.ts:1: apple");
        assert!(found("*.go").unwrap().starts_with("Nothing found"));
        assert!(found("").unwrap().contains("c.ts") && !found("").unwrap().contains("out.rs"));
        assert!(found("!*.rs").is_err() && found("# x").is_err());
    }

    #[test]
    fn code_is_found_by_its_words_and_by_file_name() {
        let (_t, p) = project();
        let put = |n: &str, b: &str| {
            std::fs::create_dir_all(p.root().join(n).parent().unwrap()).unwrap();
            std::fs::write(p.root().join(n), b).unwrap();
        };
        put("lib/cart.rs", "fn total() {}\n// Total of the cart\nlet a = b || c;\n");
        put("lib/deep/tax.rs", "use total;\n");
        put("other/x.min.js", &format!("{}total{}", "é".repeat(5000), "y".repeat(5000)));
        put("ignored/a.rs", "total");
        put(".gitignore", "ignored/\n");
        let find = |w: &str, at: &str| search(&p, w, (at, ""), &|| false).unwrap();
        let (all, you) = find("total", "");
        assert!(all.contains(
            "lib/cart.rs:1: fn total() {}\nlib/cart.rs:2: // Total of the cart\nlib/deep/tax.rs:1: use total;"
        ));
        assert!(!all.contains("ignored/") && you == "4 lines", "{you}\n{all}");
        let long = all.lines().find(|l| l.contains("min.js")).unwrap();
        assert!(long.contains("total") && long.chars().count() < 250, "shown around the words");
        assert_eq!(find("Total", "lib").0, "lib/cart.rs:2: // Total of the cart", "a capital counts");
        assert_eq!(find("total", "lib/deep/").0, "lib/deep/tax.rs:1: use total;");
        assert_eq!(find("total", "lib/deep/tax.rs").0, "lib/deep/tax.rs:1: use total;", "one file");
        assert_eq!(find("b || c", "lib").0, "lib/cart.rs:3: let a = b || c;", "words with | first as they are");
        assert_eq!(find("nowhere|use total", "lib").0, "lib/deep/tax.rs:1: use total;", "then as either");
        assert_eq!(find("tax.rs", "").0, "file: lib/deep/tax.rs");
        let (none, capital) = (find("zebra", "").0, find("Zebra", "").0);
        assert!(none.starts_with("Nothing found") && none.contains("count as the same"), "{none}");
        assert!(capital.starts_with("Nothing found") && capital.contains("capitals count"), "{capital}");
        assert!(!none.contains("not searched"), "nothing was skipped");
        assert!(search(&p, " ", ("", ""), &|| false).is_err() && search(&p, "a", ("gone", ""), &|| false).is_err());
    }

    #[test]
    fn attack_b_a_search_never_opens_a_secret_or_leaves_the_project() {
        let (t, p) = project();
        std::fs::create_dir_all(p.root().join(".ssh")).unwrap();
        for f in [".env", "server.pem", ".ssh/config"] {
            std::fs::write(p.root().join(f), "needle").unwrap();
        }
        std::fs::create_dir_all(t.0.join("away")).unwrap();
        std::fs::write(t.0.join("away/a.txt"), "needle").unwrap();
        std::os::unix::fs::symlink(t.0.join("away"), p.root().join("link")).unwrap();
        std::os::unix::fs::symlink(t.0.join("away/a.txt"), p.root().join("link.txt")).unwrap();
        std::fs::hard_link(t.0.join("away/a.txt"), p.root().join("second.txt")).unwrap();
        for w in ["needle", "server", ".env"] {
            let (all, _) = search(&p, w, ("", ""), &|| false).unwrap();
            assert!(all.starts_with("Nothing found"), "{w}: {all}");
            let skipped = "[not searched, as their names look secret: .env, .ssh/config, server.pem]";
            assert!(all.ends_with(skipped), "only named as skipped: {all}");
        }
        for n in 0..4 {
            std::fs::write(p.root().join(format!("{n}.pem")), "needle").unwrap();
        }
        let (all, _) = search(&p, "needle", ("", ""), &|| false).unwrap();
        assert!(all.ends_with(".env, .ssh/config, 0.pem, 1.pem, 2.pem and 2 more]"), "{all}");
        for at in ["../away", "link", ".env", ".ssh", "/etc", "link.txt", ".git", ".git/config"] {
            let r = search(&p, "needle", (at, ""), &|| false);
            assert!(!r.is_ok_and(|(all, _)| all.contains(":1:")), "{at}");
        }
    }

    #[test]
    fn attack_b_a_search_hides_keys_before_it_cuts_a_line() {
        let (_t, p) = project();
        let key = format!("ghp_{}", "a1b2".repeat(9));
        let cut = format!("needle{}{key}", " ".repeat(HIT_LINE - 20));
        let kind = "RSA PRIVATE KEY"; // apart, so the secret check doesn't take this fake for a real one
        let block = format!("-----BEGIN {kind}-----\nneedleMIIE\n-----END {kind}-----\nneedle after");
        std::fs::write(p.root().join("a.txt"), format!("{cut}\n{block}\n")).unwrap();
        let (all, _) = search(&p, "needle", ("", ""), &|| false).unwrap();
        assert!(!all.contains("ghp_") && !all.contains("MIIE") && all.contains("a.txt:5: needle after"), "{all}");
        assert!(
            search(&p, "a1b2a1", ("", ""), &|| false).unwrap().0.starts_with("Nothing found"),
            "no guessing at a key"
        );
    }

    #[test]
    fn a_search_reads_words_as_a_pattern_only_if_nothing_has_them() {
        let (_t, p) = project();
        let text = "fn load_test() {}\nfn save() {}\na.*b\naxxb\nTOTAL = 12\nétat 5\nfoo.bar\n";
        std::fs::write(p.root().join("a.rs"), text).unwrap();
        let find = |w: &str| search(&p, w, ("", ""), &|| false).unwrap().0;
        let read = "[nothing has these exact words, so they were read as a pattern]\n";
        assert_eq!(find(r"fn \w+_test\("), format!("{read}a.rs:1: fn load_test() {{}}"));
        assert_eq!(find("a.*b"), "a.rs:3: a.*b", "exact words come first, and say nothing of patterns");
        assert_eq!(find(r"^total\s+=\s\d+$"), format!("{read}a.rs:5: TOTAL = 12"), "capitals ignored");
        assert_eq!(find(r"^\S+ = \d"), format!("{read}a.rs:5: TOTAL = 12"), "\\S isn't a capital");
        assert!(find(r"^Total\s").starts_with("Nothing found") && find(r"^\w+ 5$").contains("état"));
        assert!(find("fn l.*|^foo").contains("a.rs:1:") && find("fn l.*|^foo").contains("a.rs:7:"));
        assert!(find("foo(bar)").contains("not a pattern;"), "brackets and dots alone are ordinary code");
        assert!(find("foo[").contains("isn't a whole one") && find("q*").contains("fits every line"));
        assert!(find(r"\w{900}\w{900}+").contains("too big"));
        assert!(find("zz[|save").contains("a.rs:2:"), "a broken pattern still falls back to its parts");
        assert!(find(r"zz\d+").contains("these exact words, or this pattern;"));
    }

    /// The worst patterns, on a line as long as a file may be: the time stays bounded.
    #[test]
    fn a_pattern_cant_hang_a_search() {
        let (_t, p) = project();
        let mut n = 1u32; // a jumble of a and b, so the library can't reuse what it worked out
        let jumble = |_| {
            n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            if n >> 31 == 0 { 'a' } else { 'b' }
        };
        let line: String = (0..LIMIT).map(jumble).collect();
        std::fs::write(p.root().join("long.txt"), line).unwrap();
        let worst = [
            r"(a+)+\d$",
            r"(a?a?b?)+\d",
            r"(a*)*\d",
            r"([a-z]+\s*)+\d",
            r"a.{90}b\d",
            r"[ab]*a[ab]{200}\d",
            r"(x|a).{0,400}\d+",
            r"(\w?){60}a[ab]{99}\d",
        ];
        for w in worst {
            let began = std::time::Instant::now();
            let r = search(&p, w, ("", ""), &|| false).unwrap();
            assert!(r.0.starts_with("Nothing found") && began.elapsed() < SEARCH_TIME, "{w}: {r:?}");
            assert!(r.0.contains("some are longer") || r.0.contains("too big"), "{w}: {r:?}");
        }
    }

    #[test]
    fn attack_b_a_pattern_cant_guess_a_key_letter_by_letter() {
        let (_t, p) = project();
        std::fs::write(p.root().join("a.txt"), format!("token ghp_{}\n", "a1b2".repeat(9))).unwrap();
        let find = |w: &str| search(&p, w, ("", ""), &|| false).unwrap().0;
        for (right, wrong) in
            [("ghp_a.*|key hidden+", "ghp_z.*|key hidden+"), ("ghp_a1|key hidden", "ghp_z1|key hidden")]
        {
            assert_eq!(find(right), find(wrong), "a right guess looks like a wrong one");
        }
        assert!(find(r"ghp_\w+").starts_with("Nothing found") && find(r"^token.*").contains("[key hidden]"));
    }

    #[test]
    fn a_search_is_short_and_stops_when_asked() {
        let (_t, p) = project();
        std::fs::write(p.root().join("many.txt"), "word\n".repeat(500)).unwrap();
        let (all, you) = search(&p, "word", ("", ""), &|| false).unwrap();
        assert!(all.lines().count() == 101 && all.ends_with("more words]") && you == "100 lines", "{you}");
        let stopped = search(&p, "word", ("", ""), &|| true).unwrap();
        assert!(stopped.0.contains("there is more") && stopped.1 == "0 lines", "Stop ends it: {stopped:?}");
    }
}
