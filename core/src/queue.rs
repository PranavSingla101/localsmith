//! Whose turn (Backend 1 section 5). One task runs at a time. A task waiting for you holds the
//! model for 60 seconds; then, if another can run, it steps aside, keeping its approval card
//! and its project, and your answer puts it first. Only one task may change a project's files:
//! from its first change until it ends, including while it waits for you. Held in memory only:
//! after a crash every unfinished task is interrupted, so nothing is held.

use crate::db::{Db, Task};
use crate::guard::{Answered, Ask};
use crate::pipe::{Out, say};
use crate::proto::{Event, Id};
use crate::task::{Shared, hold};
use crate::tools;
use std::collections::HashMap;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::tests::Tmp;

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
}
