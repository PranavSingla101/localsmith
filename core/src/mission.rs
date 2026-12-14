//! Mission Control (F19; ARCHITECTURE section 11, Backend 1 section 10): the facts the opening
//! page shows. Gathering reads the database and read-only git only: it never loads a model,
//! never asks the Guard for anything, and never changes a project.

use crate::db::{self, Db, ProjectRow};
use crate::paths::Project;
use crate::project::{self, Git};
use crate::proto::{MissionProject, Reply};
use crate::run;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// One refresh at a time: opening the page again while one runs doesn't start another.
static REFRESHING: AtomicBool = AtomicBool::new(false);

/// The page at once: the core's tasks as they are now, and git's facts as last read.
pub fn get(db: &Db) -> Result<Reply, String> {
    let [needs, running, failed, done] = db.mission_tasks()?;
    let saved = db.mission_git()?;
    let projects = db
        .projects()?
        .into_iter()
        .map(|row| match saved.get(&row.id).and_then(|f| serde_json::from_str::<MissionProject>(f).ok()) {
            Some(p) => MissionProject { name: row.name, ..p },
            None => unread(&row),
        })
        .collect();
    Ok(Reply::Mission { needs, running, failed, done, projects })
}

fn unread(row: &ProjectRow) -> MissionProject {
    MissionProject {
        id: row.id,
        name: row.name.clone(),
        git: "unread".into(),
        branch: None,
        commit: None,
        committed: None,
        uncommitted: None,
        unpushed: None,
        why: None,
        read: None,
    }
}

/// Reads every project's git facts again, one after another, 3 seconds at most each, saving
/// each and handing it to `each`. False if a refresh was already running.
pub fn refresh(db: &Db, tools: &[PathBuf], each: &mut dyn FnMut(MissionProject)) -> Result<bool, String> {
    if REFRESHING.swap(true, Ordering::SeqCst) {
        return Ok(false);
    }
    let done = refresh_all(db, tools, each);
    REFRESHING.store(false, Ordering::SeqCst);
    done.map(|_| true)
}

fn refresh_all(db: &Db, tools: &[PathBuf], each: &mut dyn FnMut(MissionProject)) -> Result<(), String> {
    let saved = db.mission_git()?;
    for row in db.projects()? {
        let read = db::now();
        let mut p = match facts(&row, db.dir(), tools) {
            Ok(g) => of_git(&row, g, read),
            Err(why) => {
                // Couldn't refresh: the last known facts stay, with the reason and their time.
                let last = saved.get(&row.id).and_then(|f| serde_json::from_str::<MissionProject>(f).ok());
                let mut p = last.unwrap_or_else(|| unread(&row));
                p.why = Some(format!("Couldn't refresh: {why}"));
                if p.git == "unread" {
                    p.git = "failed".into();
                }
                p
            }
        };
        p.name = row.name.clone();
        let json = serde_json::to_string(&p).map_err(|e| e.to_string())?;
        db.set_mission_git(row.id, &json)?;
        each(p);
    }
    Ok(())
}

fn facts(row: &ProjectRow, data: &Path, tools: &[PathBuf]) -> Result<Option<Git>, String> {
    let p = Project::open_saved(&row.path, &row.file_id)?.named(row.secrets.clone());
    let home = data.join("homes").join(row.id.to_string());
    let setup = run::Setup {
        data,
        home,
        tools: tools.to_vec(),
        env_on: false,
        extra: row.secrets.clone(),
        limits: run::LIMITS,
    };
    project::git_facts(&p, &setup)
}

fn of_git(row: &ProjectRow, g: Option<Git>, read: u64) -> MissionProject {
    let Some(g) = g else {
        return MissionProject { git: "none".into(), read: Some(read), ..unread(row) };
    };
    let (committed, commit) = g.commit.map_or((None, None), |(t, s)| (u64::try_from(t).ok(), Some(s)));
    MissionProject {
        git: "yes".into(),
        branch: g.branch,
        commit,
        committed,
        uncommitted: Some(g.uncommitted),
        unpushed: g.unpushed,
        read: Some(read),
        ..unread(row)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::tests::Tmp;
    use crate::project::tests::git;
    use crate::proto::{Id, MissionTask};
    use std::time::Instant;

    fn db() -> (Tmp, Db) {
        let t = Tmp::new();
        std::fs::create_dir_all(t.0.join("data")).unwrap();
        let db = Db::open(&t.0.join("data")).unwrap().0;
        (t, db)
    }

    fn add(db: &Db, t: &Tmp, name: &str) -> (Id, PathBuf) {
        let root = t.0.join(name);
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/a.txt"), "a\n").unwrap();
        let i = crate::paths::identity(&root).unwrap();
        (db.add_project(name, &root.to_string_lossy(), &format!("{}:{}", i.dev, i.ino), None).unwrap(), root)
    }

    fn state(db: &Db, message: Id, s: &str) {
        db.conn().execute("UPDATE messages SET state = ?1 WHERE id = ?2", rusqlite::params![s, message]).unwrap();
    }

    fn mission(db: &Db) -> [Vec<MissionTask>; 4] {
        let Reply::Mission { needs, running, failed, done, .. } = get(db).unwrap() else { panic!() };
        [needs, running, failed, done]
    }

    #[test]
    fn tasks_land_where_they_belong_and_only_a_chats_latest_counts() {
        let (t, db) = db();
        let (p, _) = add(&db, &t, "shop");
        let (asking, m1) = db.create_chat_in(Some(p), "fix cart", (None, None, None)).unwrap();
        state(&db, m1, "waiting");
        let approval = db.wait_action(m1, Some(p), "command", "make test", "fp").unwrap();
        let (_, m2) = db.create_chat("explain", None, None).unwrap();
        state(&db, m2, "working");
        let (broke, m3) = db.create_chat("parse", None, None).unwrap();
        state(&db, m3, "interrupted");
        let (fixed, m4) = db.create_chat("tax", None, None).unwrap();
        state(&db, m4, "failed");
        let m5 = db.send(fixed, "again").unwrap();
        state(&db, m5, "done");
        let [needs, running, failed, done] = mission(&db);
        assert_eq!(
            needs.iter().map(|n| (n.chat, n.approval, n.project)).collect::<Vec<_>>(),
            [(asking, Some(approval), Some(p))]
        );
        assert_eq!(running.iter().map(|r| r.message).collect::<Vec<_>>(), [m1, m2], "waiting counts as running too");
        assert_eq!(failed.iter().map(|f| (f.chat, f.state.as_str())).collect::<Vec<_>>(), [(broke, "interrupted")]);
        assert_eq!(done.iter().map(|d| d.message).collect::<Vec<_>>(), [m5], "a later success hides the failure");
        db.conn().execute("UPDATE chats SET updated = 1", []).unwrap();
        assert!(mission(&db)[3].is_empty(), "done over 7 days ago isn't shown");
    }

    #[test]
    fn refresh_reads_git_saves_it_and_keeps_the_last_facts_when_it_cant() {
        let (t, db) = db();
        let (a, root) = add(&db, &t, "inside");
        let (b, _) = add(&db, &t, "plain");
        git(&root, "init -q -b main . && git config user.name t && git config user.email t@example.invalid");
        git(&root, "add -A && git commit -q -m 'first one'");
        let Reply::Mission { projects, .. } = get(&db).unwrap() else { panic!() };
        assert!(projects.iter().all(|p| p.git == "unread"), "before any refresh");
        let mut seen = vec![];
        refreshed(&db, &mut |p| seen.push(p));
        assert_eq!(seen.iter().map(|p| (p.id, p.git.as_str())).collect::<Vec<_>>(), [(a, "yes"), (b, "none")]);
        assert_eq!(
            (seen[0].branch.as_deref(), seen[0].commit.as_deref(), seen[0].uncommitted),
            (Some("main"), Some("first one"), Some(0))
        );
        std::fs::rename(&root, t.0.join("moved-away")).unwrap();
        let mut again = vec![];
        refreshed(&db, &mut |p| again.push(p));
        let kept = &again[0];
        assert!(kept.why.as_deref().unwrap_or("").starts_with("Couldn't refresh"), "{kept:?}");
        assert_eq!(
            (kept.git.as_str(), kept.commit.as_deref(), kept.read),
            ("yes", Some("first one"), seen[0].read),
            "last known, with its time"
        );
        let Reply::Mission { projects, .. } = get(&db).unwrap() else { panic!() };
        assert_eq!(&projects[0], kept, "saved for the next opening");
    }

    #[test]
    fn opening_with_20_projects_takes_under_a_second_and_changes_nothing() {
        let (t, db) = db();
        let mut roots = vec![];
        for i in 0..20 {
            let (_, root) = add(&db, &t, &format!("p{i}"));
            git(&root, "init -q -b main . && git config user.name t && git config user.email t@example.invalid");
            git(&root, "add -A && git commit -q -m one");
            std::fs::write(root.join("src/a.txt"), "changed\n").unwrap();
            roots.push(root);
        }
        let snap = |r: &Path| -> Vec<(PathBuf, Vec<u8>, std::time::SystemTime)> {
            let mut all = vec![];
            for e in walkdir(r) {
                let m = std::fs::metadata(&e).unwrap();
                all.push((
                    e.clone(),
                    if m.is_file() { std::fs::read(&e).unwrap() } else { vec![] },
                    m.modified().unwrap(),
                ));
            }
            all
        };
        let before: Vec<_> = roots.iter().map(|r| snap(r)).collect();
        refreshed(&db, &mut |_| {});
        let start = Instant::now();
        let Reply::Mission { projects, .. } = get(&db).unwrap() else { panic!() };
        let took = start.elapsed();
        assert!(took.as_millis() < 1000, "opening took {took:?}");
        assert!(projects.iter().all(|p| p.git == "yes" && p.uncommitted == Some(1)));
        let after: Vec<_> = roots.iter().map(|r| snap(r)).collect();
        assert!(before == after, "a project changed");
    }

    /// Tests run side by side and share the one-refresh-at-a-time flag, so each waits its turn.
    fn refreshed(db: &Db, each: &mut dyn FnMut(MissionProject)) {
        while !refresh(db, &[], each).unwrap() {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }

    #[test]
    fn a_second_refresh_while_one_runs_does_nothing() {
        let (_t, db) = db();
        while REFRESHING.swap(true, Ordering::SeqCst) {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let mut called = false;
        let ran = refresh(&db, &[], &mut |_| called = true);
        REFRESHING.store(false, Ordering::SeqCst);
        assert!(!ran.unwrap() && !called);
    }

    fn walkdir(r: &Path) -> Vec<PathBuf> {
        let mut out = vec![r.to_path_buf()];
        let mut i = 0;
        while i < out.len() {
            if out[i].is_dir() {
                let mut kids: Vec<PathBuf> = std::fs::read_dir(&out[i]).unwrap().map(|e| e.unwrap().path()).collect();
                kids.sort();
                out.extend(kids);
            }
            i += 1;
        }
        out
    }
}
