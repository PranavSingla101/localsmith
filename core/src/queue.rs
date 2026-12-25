//! Whose turn (Backend 1 section 5). One task runs at a time. A task waiting for you holds the
//! model for 60 seconds; then, if another can run, it steps aside, keeping its approval card
//! and its project, and your answer puts it first. Only one task may change a project's files:
//! from its first change until it ends, including while it waits for you. Held in memory only:
//! after a crash every unfinished task is interrupted, so nothing is held.

use crate::db::{Db, Task};
use crate::guard::Mode;
use crate::guard::{Answered, Ask};
use crate::pipe::{Out, say};
use crate::project;
use crate::proto::{CheckEnd, CheckResult, Event, FileChange, Id, ProjectTests, TestsAnswer};
use crate::run;
use crate::task::{Shared, hold};
use crate::tools;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// How long a task waiting for you holds the model before another may run.
pub const HOLD: Duration = Duration::from_secs(60);

/// A task that stepped aside: its message and chat, its approval's id, and the approval's row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aside {
    pub task: Id,
    pub chat: Id,
    pub approval: String,
    pub action: Id,
}

/// The tasks set aside, and which task is changing each project.
#[derive(Default)]
pub struct Turns {
    aside: Vec<Aside>,
    leases: HashMap<Id, Id>,
}

impl Turns {
    /// The task may change the project if no other task is: it then holds it until it ends.
    pub fn lease(&mut self, project: Id, task: Id) -> bool {
        *self.leases.entry(project).or_insert(task) == task
    }

    /// Lets the project go, if `task` holds it.
    pub fn release(&mut self, project: Id, task: Id) {
        if self.leases.get(&project) == Some(&task) {
            self.leases.remove(&project);
        }
    }

    pub fn set_aside(&mut self, a: Aside) {
        self.aside.push(a);
    }

    /// The task's place aside, taken back as it runs again.
    pub fn take_aside(&mut self, task: Id) -> Option<Aside> {
        let at = self.aside.iter().position(|a| a.task == task)?;
        Some(self.aside.remove(at))
    }

    /// The task ended: it holds no project. Its place aside, if it had one (you stopped it).
    pub fn ended(&mut self, task: Id) -> Option<Aside> {
        self.leases.retain(|_, t| *t != task);
        self.take_aside(task)
    }

    /// Every task set aside, for Stop everything.
    pub fn all_aside(&self) -> Vec<Id> {
        self.aside.iter().map(|a| a.task).collect()
    }

    /// The next task to run: one set aside whose chat has your answer first (other than
    /// `except`, the one asking), then the oldest queued one whose project no other task is changing.
    pub fn next(&self, db: &Db, answered: &dyn Fn(Id) -> bool, except: Option<Id>) -> Result<Option<Task>, String> {
        if let Some(a) = self.aside.iter().find(|a| Some(a.task) != except && answered(a.chat)) {
            return Ok(db.tasks(Some(a.task))?.into_iter().next().map(|t| t.0));
        }
        let free = |p: Option<Id>, task: Id| p.is_none_or(|p| self.leases.get(&p).is_none_or(|t| *t == task));
        Ok(db.tasks(None)?.into_iter().find(|(t, p)| free(*p, t.1)).map(|t| t.0))
    }
}

/// Waits for your answer to `ask` (GUARDRAILS section 11); `at` is chat, message and project.
/// Stop, a message you type, 10 minutes, or the core closing deny it; a crash denies it too,
/// since the saved row is marked denied at the next start. After 60 seconds, if another task
/// can run, it steps aside (`None`), its card still open; run again, it picks up your answer.
/// Chat, message, project, and the card's long part, such as a diff.
pub type At<'a> = (Id, Id, Option<Id>, Option<&'a str>);

pub fn wait_for_you(db: &Db, sh: &Shared, at: At, ask: Ask, out: &Out) -> Result<Option<Answered>, String> {
    let (chat, message, project, detail) = at;
    let back = hold(&sh.turns).take_aside(message).map(|a| (a.approval, a.action));
    let (id, action) = match back {
        Some(x) => x,
        None => {
            let (id, fp) = (crate::run::random()?, ask.fingerprint().hex().to_string());
            let kind = tools::action_kind(ask.facts());
            let action = db.wait_action(message, project, kind, &ask.facts().target, &fp)?;
            let shows = tools::shows(&ask, detail);
            hold(&sh.desk.0).open(id.clone(), chat, ask, crate::db::now());
            say(out, Event::Ask { chat, message, approval: id.clone(), kind: kind.into(), fingerprint: fp, shows });
            (id, action)
        }
    };
    let since = Instant::now();
    let answered = loop {
        let mut d = hold(&sh.desk.0);
        if let Some(a) = d.take(chat, &id) {
            break a;
        }
        if sh.stop.stopped() {
            d.task_ended(chat);
            break Answered::Deny { why: "Stopped", stop: true };
        }
        if d.expire(crate::db::now()).iter().any(|(c, _)| *c == chat) {
            break Answered::Deny { why: "The approval waited more than 10 minutes", stop: false };
        }
        drop(d);
        let aside = since.elapsed() >= sh.hold.unwrap_or(HOLD) && since.elapsed().subsec_millis() < 100;
        if aside && sh.next(db, Some(message))?.is_some() {
            hold(&sh.turns).set_aside(Aside { task: message, chat, approval: id, action });
            return Ok(None);
        }
        drop(sh.desk.1.wait_timeout(hold(&sh.desk.0), Duration::from_millis(100)));
    };
    db.end_wait(action, matches!(answered, Answered::Allow { .. }))?;
    say(out, Event::Ended { chat, approval: id, why: answered.why().into() });
    Ok(Some(answered))
}

/// The lease Run tests holds on a project: no task has id 0.
pub const RUN_TESTS: Id = 0;
/// How often Run tests looks again while a task is changing the project.
const WAIT: std::time::Duration = std::time::Duration::from_millis(250);

/// Run tests (F19, ARCHITECTURE section 9): your check command, in the sandbox under the rules
/// of auto-check, with no model. It needs the project to itself: while a task is changing it,
/// it waits and says `waiting`, then `running`; a task can't start changing it meanwhile.
/// Stop everything ends it. The result is saved for Mission Control.
pub fn run_tests(db: &Db, sh: &Shared, project: Id, said: &dyn Fn(&str)) -> Result<ProjectTests, String> {
    let (c, waited, command) = check_now(db, sh, project, said)?;
    let tests =
        ProjectTests { result: outcome(&command, &c, vec![]), output: c.output, at: crate::db::now().max(waited) };
    db.set_project_tests(project, &serde_json::to_string(&tests).map_err(|e| e.to_string())?)?;
    Ok(tests)
}

/// A check you started, as it's saved: one try, by you.
fn outcome(command: &str, c: &project::Checked, tests: Vec<String>) -> CheckResult {
    let (command, end, why, files) = (command.into(), c.end, c.why.clone(), c.files.clone());
    CheckResult { command, end, why, tries: 1, tests, stale: false, files, kept: None }
}

/// The project's check, once no task is changing it: how it ended, when, and the command.
fn check_now(
    db: &Db,
    sh: &Shared,
    project: Id,
    said: &dyn Fn(&str),
) -> Result<(project::Checked, u64, String), String> {
    let row = db.project(project)?.ok_or("No such project")?;
    let command = row.check.clone().ok_or("Set a check command first")?;
    let p = crate::paths::Project::open_saved(&row.path, &row.file_id)?.named(row.secrets.clone());
    let stop = Arc::new(AtomicBool::new(false));
    {
        let mut t = hold(&sh.testing);
        if t.contains_key(&project) {
            return Err("Run tests is already running in this project".into());
        }
        t.insert(project, stop.clone());
    }
    let ran = leased(db, sh, (&row, &p, &command), &stop, said);
    hold(&sh.testing).remove(&project);
    hold(&sh.turns).release(project, RUN_TESTS);
    ran.map(|(c, waited)| (c, waited, command))
}

/// Allow or Deny for tests a task changed when its check passed (GUARDRAILS section 16). Only for
/// the chat's latest task, and only while its result still counts. Allow marks the result. Deny
/// puts those files back, runs the check again and saves that as the task's result.
pub fn answer_tests(db: &Db, sh: &Shared, a: &TestsAnswer, said: &dyn Fn(&str)) -> Result<(), String> {
    let chat = db.chat_of(a.message)?;
    let (_, mut e) = db
        .latest_evidence(chat)?
        .filter(|(id, _)| *id == a.message)
        .ok_or("Only the latest task's tests can be answered")?;
    let (project, path, saved, _) = db.chat_project(chat)?.ok_or("Only a chat in a project has tests")?;
    let names = db.project(project)?.map(|r| r.secrets).unwrap_or_default();
    let now = run::files_state(&crate::paths::Project::open_saved(&path, &saved)?.named(names.clone()), &names)?;
    let open = |c: &&mut CheckResult| c.end == CheckEnd::Passed && !c.tests.is_empty() && c.kept.is_none();
    let c = e.check.as_mut().filter(open).ok_or("There are no changed tests to answer")?;
    if c.stale || c.files != now {
        return Err("Files changed after this check, so it no longer counts".into());
    }
    if a.keep {
        let old = project::check_words(c);
        c.kept = Some(true);
        e.line = e.line.replace(&old, &project::check_words(c));
        db.log("check", &format!("chat {chat}: changed tests allowed"))?;
        return db.save_evidence(a.message, &e);
    }
    let paths: Vec<String> = project::tests_among(&e.files, &names).map(|f| f.path.clone()).collect();
    let put = crate::files::undo_only(db, &sh.turns, a.message, &paths)?;
    let back = |f: &FileChange| put.contains(&f.path);
    db.log("check", &format!("chat {chat}: changed tests put back"))?;
    let (c, _, command) = check_now(db, sh, project, said)?;
    let left = project::tests_among(&e.files, &names).filter(|f| !back(f));
    let result = outcome(&command, &c, left.map(project::with_how).collect());
    let told = project::told(&command, &c, 1, c.end == CheckEnd::Failed)?;
    let text =
        format!("Localsmith check: {} · {}", crate::tools::visible(&command, true), project::check_words(&result));
    let output = serde_json::json!({"result": result, "told": told}).to_string();
    db.save_check(chat, None, &text, &output, c.end == CheckEnd::Passed)?;
    let mut e = crate::task::evidence(db, chat, a.message).ok_or("the result couldn't be saved")?;
    e.files.iter_mut().filter(|f| back(f)).for_each(|f| f.how += ", then put back");
    db.save_evidence(a.message, &e)
}

type Leased<'a> = (&'a crate::db::ProjectRow, &'a crate::paths::Project, &'a str);

fn leased(
    db: &Db,
    sh: &Shared,
    (row, p, command): Leased,
    stop: &AtomicBool,
    said: &dyn Fn(&str),
) -> Result<(project::Checked, u64), String> {
    let mut told = false;
    while !hold(&sh.turns).lease(row.id, RUN_TESTS) {
        if stop.load(Ordering::SeqCst) {
            return Err("Run tests was stopped while it waited".into());
        }
        if !told {
            said("waiting");
            told = true;
        }
        std::thread::sleep(WAIT);
    }
    said("running");
    let home = std::env::var_os("HOME").ok_or("HOME isn't set")?;
    let tools = run::tool_folders(&db.setting("tool_folders")?, std::path::Path::new(&home))?;
    let secs = sh.check_secs.unwrap_or(run::LIMITS.secs);
    let c = project::run_check(p, (db.dir(), tools), (row.id, row.env, Mode::Manual), command, secs, stop);
    let blocked = || project::Checked {
        end: CheckEnd::NotRun,
        why: "the Guard blocked it".into(),
        output: String::new(),
        files: String::new(),
    };
    Ok((c.unwrap_or_else(blocked), crate::db::now()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::tests::Tmp;
    use std::path::PathBuf;
    use std::sync::Mutex;

    #[test]
    fn a_project_has_one_writer_until_its_task_ends() {
        let mut t = Turns::default();
        assert!(t.lease(1, 10) && t.lease(1, 10), "its own lease again");
        assert!(!t.lease(1, 11), "another task can't change it");
        assert!(t.lease(2, 11), "another project is free");
        assert_eq!(t.ended(10), None);
        assert!(t.lease(1, 11));
    }

    #[test]
    fn an_answered_task_goes_first_then_the_oldest_queued_whose_project_is_free() {
        let tmp = Tmp::new();
        let (db, _) = Db::open(&tmp.0).unwrap();
        let (c1, m1) = db.create_chat("waits", Some("m"), None).unwrap();
        let (c2, m2) = db.create_chat("same project", Some("m"), None).unwrap();
        let (_, m3) = db.create_chat("other", Some("m"), None).unwrap();
        let p = db.link_project(c1, &tmp.0);
        db.conn().execute("UPDATE chats SET project = ?1 WHERE id = ?2", [p, c2]).unwrap();
        db.conn().execute("UPDATE messages SET state = 'waiting' WHERE id = ?1", [m1]).unwrap();
        let mut t = Turns::default();
        let next = |t: &Turns, answered: bool, except| {
            t.next(&db, &|c| answered && c == c1, except).unwrap().map(|task| task.1)
        };
        assert_eq!(next(&t, false, None), Some(m2), "oldest queued");
        t.set_aside(Aside { task: m1, chat: c1, approval: "a".into(), action: 1 });
        assert!(t.lease(p, m1));
        assert_eq!(next(&t, false, None), Some(m3), "m2's project is being changed by m1");
        assert_eq!(next(&t, true, None), Some(m1), "your answer puts it first");
        assert_eq!(next(&t, true, Some(m1)), Some(m3), "what else could run while m1 waits");
        assert_eq!(t.all_aside(), [m1]);
        assert_eq!(t.ended(m1).map(|a| a.chat), Some(c1));
        assert_eq!(next(&t, true, None), Some(m2), "free again");
    }

    fn testing_project(check: &str) -> (Tmp, Db, Id, PathBuf) {
        let (t, db) = crate::project::tests::fresh_db();
        let root = t.0.join("shop");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("a.txt"), "a\n").unwrap();
        let i = crate::paths::saved_id(&root).unwrap();
        let id = db.add_project("shop", &root.to_string_lossy(), &i, None).unwrap();
        db.set_check(id, Some(check)).unwrap();
        (t, db, id, root)
    }

    #[test]
    fn run_tests_runs_the_check_with_no_model_and_saves_what_it_came_to() {
        let (_t, db, id, root) = testing_project("echo checking; test -f a.txt");
        let sh = Shared::default();
        let said = std::cell::RefCell::new(vec![]);
        let t = run_tests(&db, &sh, id, &|s| said.borrow_mut().push(s.to_string())).unwrap();
        assert_eq!((t.result.end, t.result.command.as_str()), (CheckEnd::Passed, "echo checking; test -f a.txt"));
        assert!(t.output.contains("checking") && !t.result.files.is_empty());
        assert_eq!(*said.borrow(), ["running"]);
        assert_eq!(serde_json::from_str::<ProjectTests>(&db.project_tests().unwrap()[&id]).unwrap(), t, "saved");
        std::fs::remove_file(root.join("a.txt")).unwrap();
        let t = run_tests(&db, &sh, id, &|_| {}).unwrap();
        assert_eq!((t.result.end, t.result.why.as_str()), (CheckEnd::Failed, "exit code 1"));
        assert!(hold(&sh.turns).lease(id, 7), "the project is let go after");
        db.set_check(id, None).unwrap();
        assert_eq!(run_tests(&db, &sh, id, &|_| {}).unwrap_err(), "Set a check command first");
    }

    #[test]
    fn attack_b_run_tests_reads_env_only_while_the_switch_is_on() {
        let (_t, db, id, root) = testing_project("cat .env");
        std::fs::write(root.join(".env"), "TOKEN=not-a-real-secret\n").unwrap();
        let sh = Shared::default();
        let end = || run_tests(&db, &sh, id, &|_| {}).unwrap().result.end;
        assert_eq!(end(), CheckEnd::Failed);
        db.set_env(id, true).unwrap();
        assert_eq!(end(), CheckEnd::Passed);
        db.set_env(id, false).unwrap();
        assert_eq!(end(), CheckEnd::Failed, "off is off, before the warning is confirmed too");
    }

    #[test]
    fn run_tests_waits_while_a_task_changes_the_project_and_holds_it_while_it_runs() {
        let (_t, db, id, _) = testing_project("sleep 1");
        let sh = std::sync::Arc::new(Shared::default());
        assert!(hold(&sh.turns).lease(id, 7), "a task is changing the project");
        let (sh2, path) = (sh.clone(), db.dir().to_path_buf());
        let said = std::sync::Arc::new(Mutex::new(vec![]));
        let said2 = said.clone();
        let run = std::thread::spawn(move || {
            let db = Db::open(&path).unwrap().0;
            run_tests(&db, &sh2, id, &|s| said2.lock().unwrap().push(s.to_string()))
        });
        std::thread::sleep(std::time::Duration::from_millis(600));
        assert_eq!(*said.lock().unwrap(), ["waiting"], "it says so and waits");
        hold(&sh.turns).ended(7);
        std::thread::sleep(std::time::Duration::from_millis(500));
        assert!(!hold(&sh.turns).lease(id, 8), "while it runs, no task may change the project");
        assert_eq!(run_tests(&db, &sh, id, &|_| {}).unwrap_err(), "Run tests is already running in this project");
        assert_eq!(run.join().unwrap().unwrap().result.end, CheckEnd::Passed);
        assert_eq!(*said.lock().unwrap(), ["waiting", "running"]);
    }

    #[test]
    fn stop_everything_ends_run_tests_and_stopping_one_task_does_not() {
        let (_t, db, id, _) = testing_project("sleep 30");
        let sh = std::sync::Arc::new(Shared::default());
        let (sh2, path) = (sh.clone(), db.dir().to_path_buf());
        let start = std::time::Instant::now();
        let run = std::thread::spawn(move || run_tests(&Db::open(&path).unwrap().0, &sh2, id, &|_| {}));
        std::thread::sleep(std::time::Duration::from_millis(800));
        sh.stop(Some(99));
        std::thread::sleep(std::time::Duration::from_millis(500));
        assert!(!run.is_finished(), "stopping a task leaves Run tests running");
        sh.stop(None);
        let t = run.join().unwrap().unwrap();
        assert_eq!(t.result.end, CheckEnd::Stopped);
        assert!(start.elapsed().as_secs() < 10, "{:?}", start.elapsed());
    }
}
