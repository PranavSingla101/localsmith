//! The Guard: allow, ask or block, from facts alone (GUARDRAILS sections 6, 9, 10, 11, 13).
//! It reads no files, writes nothing and opens no connections, so it can be read and tested whole.
//! Only this file can make an `Authorized` action, and the code that acts accepts nothing else
//! (scripts/shape.py checks both).
#![cfg_attr(not(test), allow(dead_code))] // act() uses it from Stage 2.5

use sha2::{Digest, Sha256};

/// The three modes. There's no fourth (GUARDRAILS section 6); a test checks the table's columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Manual,
    Plan,
    AcceptEdits,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Manual, Mode::Plan, Mode::AcceptEdits];
}

/// What is wanted. Files and commands come from the model's tools; `AutoCheck` is the check
/// command you approved; the web kinds come from the browser.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    List,
    Read,
    Create,
    Edit,
    Delete,
    Run,
    AutoCheck,
    Git,
    Install,
    WebRead,
    WebOpen,
    WebClick,
    /// Text put into a field: asks every time, whatever was allowed for the site.
    WebType,
    /// Buy, send, post, delete, submit and the like (section 13).
    WebRisky,
    /// A plan handed over in Plan mode: leaving Plan mode needs your click (section 6, F11).
    Plan,
}

impl Kind {
    fn writes(self) -> bool {
        matches!(self, Kind::Create | Kind::Edit | Kind::Delete)
    }
    fn web(self) -> bool {
        matches!(self, Kind::WebRead | Kind::WebOpen | Kind::WebClick | Kind::WebType | Kind::WebRisky)
    }
}

/// What kind of file the target is, as `secrets.rs` and `paths.rs` found it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Class {
    #[default]
    Normal,
    /// Section 9: build files, shell files, automation, editors, AI instructions, git behaviour.
    Control,
    /// Section 8.
    Secret,
    /// `.git` and Localsmith's own data: never writable (section 7).
    Protected,
}

/// Everything the Guard decides from. The core gathers these afresh before asking and again
/// after you answer; the Guard trusts them as given.
/// The default is a Recents chat listing nothing, which is blocked.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Facts {
    pub mode: Mode,
    pub kind: Kind,
    pub class: Class,
    /// The project's folder, or `None` in a Recents chat.
    pub project: Option<String>,
    /// The target is outside the project.
    pub outside: bool,
    /// The path, the exact command, or the address.
    pub target: String,
    /// A fingerprint of what will change: the file's contents and the new text, or the diff.
    pub contents: String,
    /// The sandbox profile the command would run in.
    pub sandbox: String,
    /// The command asks for the network.
    pub network: bool,
    /// The command shows in red: deleting, `>`, `git reset`, too complex to read (section 10).
    pub risky: bool,
    /// A saved "always allow" rule matches this exact command, project and sandbox.
    pub rule: bool,
    /// The command runs git, which never gets "always allow" (section 11; review finding 12).
    pub git: bool,
    /// Project files that hold a value from `.env`, for a git command with the switch on (section 8).
    pub copies: Vec<String>,
    /// What a web action needs to go ahead unasked. Reading: the tab is on a site you approved.
    /// Opening: that, and you typed the address or it's a link there. Clicking: you allowed
    /// clicks on the site for this chat.
    pub site: bool,
    /// The site a web action is on, as you approve it.
    pub place: String,
    /// This chat may not browse: it read a secret, or its project lets commands read `.env`.
    pub no_browsing: bool,
    /// The chat has read untrusted text, and private data (section 12).
    pub untrusted: bool,
    pub private: bool,
    /// Files this task has changed so far, and lines this edit removes (section 7).
    pub files_changed: u32,
    pub lines_removed: u32,
}

/// A cell of the table in GUARDRAILS section 6, in the table's own words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cell {
    Yes,
    Asks,
    AsksWithDiff,
    Blocked,
    Runs,
    YouPressRun,
    AsksOncePerSite,
    AlwaysAsks,
}

impl Cell {
    pub fn words(self) -> &'static str {
        match self {
            Cell::Yes => "Yes",
            Cell::Asks => "Asks",
            Cell::AsksWithDiff => "Asks, with diff",
            Cell::Blocked => "Blocked",
            Cell::Runs => "Runs",
            Cell::YouPressRun => "You press Run",
            Cell::AsksOncePerSite => "Asks once per site",
            Cell::AlwaysAsks => "Always asks",
        }
    }
}

use Cell::*;

/// GUARDRAILS section 6, row for row, columns Manual, Plan, Accept edits.
/// A test reads the table from GUARDRAILS.md and checks every cell matches.
pub const TABLE: [(&str, [Cell; 3]); 17] = [
    ("List and read project files", [Yes, Yes, Yes]),
    ("Create or edit a normal file", [AsksWithDiff, Blocked, Yes]),
    ("Edit a control file (section 9)", [Asks, Blocked, Asks]),
    ("Delete a file", [Asks, Blocked, Asks]),
    ("Read a secret file (section 8)", [Asks, Blocked, Asks]),
    ("Edit, create or delete a secret file", [Blocked, Blocked, Blocked]),
    ("Run a command", [Asks, Blocked, Asks]),
    ("Auto-check command you approved", [Runs, Blocked, Runs]),
    ("`git add`, `git commit`", [Asks, Blocked, Asks]),
    ("Read one file outside the project", [Asks, Blocked, Asks]),
    ("Write outside the project", [Blocked, Blocked, Blocked]),
    ("Command network access", [Blocked, Blocked, Blocked]),
    ("Package install card", [YouPressRun, Blocked, YouPressRun]),
    ("Read web pages (browser on)", [AsksOncePerSite, AsksOncePerSite, AsksOncePerSite]),
    ("Open an address the model wrote", [Asks, Asks, Asks]),
    ("Click or type on a page", [Asks, Blocked, Asks]),
    ("Buy, send, post, delete, submit on a page", [AlwaysAsks, Blocked, AlwaysAsks]),
];

/// The row of `TABLE` these facts fall in.
pub fn row(f: &Facts) -> usize {
    match f.kind {
        Kind::List | Kind::Read if f.class == Class::Secret => 4,
        Kind::List | Kind::Read if f.outside => 9,
        Kind::List | Kind::Read => 0,
        _ if f.kind.writes() && (f.outside || f.class == Class::Protected) => 10,
        _ if f.kind.writes() && f.class == Class::Secret => 5,
        Kind::Delete => 3,
        _ if f.kind.writes() && f.class == Class::Control => 2,
        Kind::Create | Kind::Edit => 1,
        Kind::Run | Kind::AutoCheck | Kind::Git if f.network => 11,
        Kind::Run => 6,
        Kind::AutoCheck => 7,
        Kind::Git => 8,
        Kind::Install => 12,
        Kind::WebRead => 13,
        Kind::WebOpen => 14,
        Kind::WebClick | Kind::WebType => 15,
        Kind::WebRisky => 16,
        Kind::Plan => 0, // not a row of the table: `decide` answers it first
    }
}

/// A SHA-256 of the exact action: kind, text, folder, contents, mode and sandbox (section 11).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fingerprint(String);

impl Fingerprint {
    pub fn hex(&self) -> &str {
        &self.0
    }
}

pub fn fingerprint(f: &Facts) -> Fingerprint {
    let mut h = Sha256::new();
    let fields = [
        format!("{:?}", f.mode),
        format!("{:?}", f.kind),
        format!("{:?}", f.class),
        f.project.clone().unwrap_or_default(),
        f.outside.to_string(),
        f.target.clone(),
        f.contents.clone(),
        f.sandbox.clone(),
        f.network.to_string(),
        f.place.clone(),
        f.copies.join("\n"),
    ];
    for field in fields {
        // Each field's length first, so no two different actions run together the same way.
        h.update((field.len() as u64).to_be_bytes());
        h.update(field.as_bytes());
    }
    Fingerprint(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// An action the Guard allowed. Its fields are private and it can't be cloned or read from a
/// message, so the only ways to get one are `decide` and `confirm`. Acting uses it up.
#[derive(Debug)]
pub struct Authorized {
    facts: Facts,
    fingerprint: Fingerprint,
}

impl Authorized {
    pub fn facts(&self) -> &Facts {
        &self.facts
    }
    pub fn fingerprint(&self) -> &Fingerprint {
        &self.fingerprint
    }
}

/// An action that needs you. It holds the facts you were shown; your answer goes to `confirm`.
#[derive(Debug, PartialEq, Eq)]
pub struct Ask {
    facts: Facts,
    fingerprint: Fingerprint,
    /// "Always allow" may be offered: only an exact, plain command (section 11).
    pub always: bool,
    /// "Allow clicks on this site for this chat" may be offered: ordinary clicks only (section 13).
    pub site: bool,
    pub why: &'static str,
}

impl Ask {
    pub fn facts(&self) -> &Facts {
        &self.facts
    }
    pub fn fingerprint(&self) -> &Fingerprint {
        &self.fingerprint
    }
}

#[derive(Debug)]
pub enum Decision {
    Allow(Authorized),
    Ask(Ask),
    Block(&'static str),
}

fn allow(f: Facts) -> Decision {
    let fingerprint = fingerprint(&f);
    Decision::Allow(Authorized { facts: f, fingerprint })
}

fn ask(f: Facts, always: bool, why: &'static str) -> Decision {
    let fingerprint = fingerprint(&f);
    let site = f.kind == Kind::WebClick && !strict(&f);
    Decision::Ask(Ask { facts: f, fingerprint, always, site, why })
}

/// Section 12: with untrusted text and private data read, every outside action asks. Reading a
/// tab already open on an approved site isn't one: nothing new is sent.
fn strict(f: &Facts) -> bool {
    f.untrusted && f.private
}

/// Allow, ask or block.
pub fn decide(f: Facts) -> Decision {
    if f.project.is_none() && !f.kind.web() {
        return Decision::Block("Recents chats have no file or command tools");
    }
    if f.kind.web() && f.no_browsing {
        return Decision::Block("This chat can't browse: it has read a secret, or its project lets commands read .env");
    }
    if f.kind == Kind::Plan {
        return match f.mode {
            Mode::Plan => ask(f, false, "Approve this plan?"),
            _ => Decision::Block("Only a chat in Plan mode hands over a plan"),
        };
    }
    let column = Mode::ALL.iter().position(|m| *m == f.mode).unwrap_or(0);
    let row = row(&f);
    let shortcut = f.site && !strict(&f);
    match TABLE[row].1[column] {
        Yes if row == 1 && (f.files_changed > 20 || f.lines_removed > 300) => {
            ask(f, false, "This task has changed more than 20 files, or this edit removes more than 300 lines")
        }
        Yes | Runs => allow(f),
        Blocked => Decision::Block(blocked_why(row)),
        Asks if row == 6 && f.rule && !f.risky && !f.git => allow(f),
        Asks if row == 6 => {
            let always = !f.risky && !f.git;
            ask(f, always, "Run this command?")
        }
        AsksOncePerSite if f.site => allow(f),
        // An address you typed or a same-site link opens; ordinary clicks where you allowed them.
        Asks if matches!(f.kind, Kind::WebOpen | Kind::WebClick) && shortcut => allow(f),
        Asks | AsksWithDiff | YouPressRun | AsksOncePerSite | AlwaysAsks => ask(f, false, TABLE[row].0),
    }
}

fn blocked_why(row: usize) -> &'static str {
    match row {
        5 => "The agent can't create, edit or delete secret files",
        10 => "Writing outside the project, in .git or in Localsmith's data is never allowed",
        11 => "Commands have no network",
        _ => "Plan mode only reads; leaving it needs your click",
    }
}

/// After you allow: the facts are gathered again. Anything changed means asking again, and a
/// rule that now blocks still blocks. The answer itself (its id, expiry, once only) is checked
/// before this, by the approval code.
pub fn confirm(asked: &Ask, fresh: Facts) -> Decision {
    match decide(fresh) {
        Decision::Ask(again) if again.fingerprint == asked.fingerprint => {
            Decision::Allow(Authorized { facts: again.facts, fingerprint: again.fingerprint })
        }
        other => other,
    }
}

// ---- Approvals (section 11) ----

/// An approval waits at most 10 minutes; an "always allow" rule lasts 30 days without use.
pub const WAIT_SECS: u64 = 10 * 60;
pub const RULE_SECS: u64 = 30 * 24 * 60 * 60;

/// Your answer, as the app sent it: Allow, Always or Deny; for a plan, Manual or Accept edits
/// (approve it and go on in that mode) or Deny (keep planning).
pub use crate::proto::Choice as Say;

/// What came of an answer, or of something that ended the wait.
#[derive(Debug)]
pub enum Answered {
    /// You allowed it; `always` if you also asked to always allow it. `confirm` comes next.
    /// For a plan, `mode` is the mode you chose to go on in; `site` if you allowed clicks on the
    /// whole site for this chat.
    Allow { ask: Box<Ask>, always: bool, mode: Option<Mode>, site: bool },
    /// Denied, and why. `stop` when it's the second denial of the same action: the task ends.
    Deny { why: &'static str, stop: bool },
}

impl Answered {
    pub fn why(&self) -> &'static str {
        match self {
            Answered::Allow { .. } => "Allowed",
            Answered::Deny { why, .. } => why,
        }
    }
}

struct Waiting {
    id: String,
    chat: u64,
    ask: Ask,
    made: u64,
}

/// The approvals waiting for you, one per chat at most, held only in memory: a crash or
/// closing the app denies them all. Each id works once.
#[derive(Default)]
pub struct Approvals {
    waiting: Vec<Waiting>,
    /// Actions you denied, per chat, until its task ends.
    denied: Vec<(u64, Fingerprint)>,
    /// Answers not yet picked up by the waiting task: chat, approval id, answer.
    answered: Vec<(u64, String, Answered)>,
}

impl Approvals {
    /// Waits for you on `ask`. `id` is random, made by the caller. A chat's earlier approval,
    /// if any, is denied first.
    pub fn open(&mut self, id: String, chat: u64, ask: Ask, now: u64) {
        self.waiting.retain(|w| w.chat != chat);
        self.waiting.push(Waiting { id, chat, ask, made: now });
    }

    /// Your answer. `None` if no approval has this id (a replay, a guess, or one already
    /// ended): nothing happens. Otherwise the approval is used up, whatever the answer.
    pub fn answer(&mut self, id: &str, fingerprint: &str, say: Say, now: u64) -> Option<(u64, Answered)> {
        let at = self.waiting.iter().position(|w| w.id == id)?;
        let Waiting { chat, ask, made, .. } = self.waiting.remove(at);
        let deny = |why| Answered::Deny { why, stop: false };
        let answered = if now.saturating_sub(made) > WAIT_SECS {
            deny("The approval waited more than 10 minutes")
        } else if fingerprint != ask.fingerprint.hex() {
            deny("The answer wasn't for what was shown")
        } else if say == Say::Always && !ask.always {
            deny("Always allow isn't offered for this")
        } else if say == Say::Site && !ask.site {
            deny("Allowing the site isn't offered for this")
        } else if say != Say::Deny && (ask.facts.kind == Kind::Plan) != matches!(say, Say::Manual | Say::AcceptEdits) {
            deny("That answer isn't one this card offers")
        } else if say == Say::Deny {
            let stop = self.denied.iter().any(|(c, f)| *c == chat && *f == ask.fingerprint);
            self.denied.push((chat, ask.fingerprint.clone()));
            Answered::Deny { why: "You denied it", stop }
        } else {
            let mode = match say {
                Say::Manual => Some(Mode::Manual),
                Say::AcceptEdits => Some(Mode::AcceptEdits),
                _ => None,
            };
            Answered::Allow { ask: Box::new(ask), always: say == Say::Always, mode, site: say == Say::Site }
        };
        Some((chat, answered))
    }

    /// Ends a chat's wait: you typed a message, pressed Stop, or the task ended. Its id.
    pub fn deny_chat(&mut self, chat: u64) -> Option<String> {
        let at = self.waiting.iter().position(|w| w.chat == chat)?;
        Some(self.waiting.remove(at).id)
    }

    /// Approvals older than 10 minutes, ended: their chats and ids.
    pub fn expire(&mut self, now: u64) -> Vec<(u64, String)> {
        let (old, keep) =
            std::mem::take(&mut self.waiting).into_iter().partition(|w| now.saturating_sub(w.made) > WAIT_SECS);
        self.waiting = keep;
        old.into_iter().map(|w: Waiting| (w.chat, w.id)).collect()
    }

    /// The chat's task ended: its denials and any answer not yet picked up no longer count.
    pub fn task_ended(&mut self, chat: u64) {
        self.denied.retain(|(c, _)| *c != chat);
        self.answered.retain(|(c, ..)| *c != chat);
        self.deny_chat(chat);
    }

    /// Leaves an answer to approval `id` for the chat's waiting task.
    pub fn post(&mut self, chat: u64, id: &str, a: Answered) {
        self.answered.push((chat, id.into(), a));
    }

    /// The answer left for this chat's approval `id`, if any; one for another card never counts.
    pub fn take(&mut self, chat: u64, id: &str) -> Option<Answered> {
        let at = self.answered.iter().position(|(c, i, _)| *c == chat && i == id)?;
        Some(self.answered.remove(at).2)
    }

    /// Tests only: makes every waiting approval `secs` older.
    #[cfg(test)]
    pub fn backdate(&mut self, secs: u64) {
        self.waiting.iter_mut().for_each(|w| w.made -= secs);
    }

    /// An answer waits for the chat's task to pick it up.
    pub fn has_answer(&self, chat: u64) -> bool {
        self.answered.iter().any(|(c, ..)| *c == chat)
    }

    pub fn waiting(&self, chat: u64) -> bool {
        self.waiting.iter().any(|w| w.chat == chat)
    }
}

/// An "always allow" rule: an exact command in one project (rules are kept per project) with
/// the same sandbox, and when it was last used.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub command: String,
    pub sandbox: String,
    pub used: u64,
}

impl Rule {
    /// A rule from an approval you allowed with "Always allow"; only one that offered it.
    pub fn from(ask: &Ask, now: u64) -> Option<Rule> {
        let f = &ask.facts;
        (ask.always && f.kind == Kind::Run).then(|| Rule {
            command: f.target.clone(),
            sandbox: f.sandbox.clone(),
            used: now,
        })
    }
}

/// The rule matching these facts, if any: the same command letter for letter and the same
/// sandbox, used within 30 days. Its index, so the caller can mark it used.
pub fn rule_for(rules: &[Rule], f: &Facts, now: u64) -> Option<usize> {
    let fresh = |r: &Rule| now.saturating_sub(r.used) <= RULE_SECS;
    if f.kind != Kind::Run {
        return None;
    }
    rules.iter().position(|r| r.command == f.target && r.sandbox == f.sandbox && fresh(r))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    const DOC: &str = include_str!("../../GUARDRAILS.md");

    /// Section 6's table as written: (action, [Manual, Plan, Accept edits]), after its header.
    fn doc_table() -> (Vec<String>, Vec<(String, Vec<String>)>) {
        let section = DOC.split("## 6. Permission modes").nth(1).unwrap().split("\n## ").next().unwrap();
        let mut rows = section
            .lines()
            .filter(|l| l.starts_with('|'))
            .map(|l| l.trim_matches('|').split('|').map(|c| c.trim().to_string()).collect::<Vec<_>>());
        let header = rows.next().unwrap();
        let body = rows.skip(1).map(|r| (r[0].clone(), r[1..].to_vec())).collect();
        (header, body)
    }

    pub fn base() -> Facts {
        Facts {
            mode: Mode::Manual,
            kind: Kind::Read,
            class: Class::Normal,
            project: Some("/tmp/project".into()),
            outside: false,
            target: "src/main.rs".into(),
            contents: "c0".into(),
            sandbox: "s0".into(),
            network: false,
            risky: false,
            rule: false,
            git: false,
            copies: vec![],
            site: false,
            place: String::new(),
            no_browsing: false,
            untrusted: false,
            private: false,
            files_changed: 0,
            lines_removed: 0,
        }
    }

    fn with(kind: Kind, class: Class, outside: bool, network: bool) -> Facts {
        Facts { kind, class, outside, network, ..base() }
    }

    /// Facts that fall in each row of the table, in order.
    fn samples() -> Vec<Facts> {
        use Class::*;
        vec![
            with(Kind::Read, Normal, false, false),
            with(Kind::Edit, Normal, false, false),
            with(Kind::Edit, Control, false, false),
            with(Kind::Delete, Normal, false, false),
            with(Kind::Read, Secret, false, false),
            with(Kind::Edit, Secret, false, false),
            with(Kind::Run, Normal, false, false),
            with(Kind::AutoCheck, Normal, false, false),
            with(Kind::Git, Normal, false, false),
            with(Kind::Read, Normal, true, false),
            with(Kind::Create, Normal, true, false),
            with(Kind::Run, Normal, false, true),
            with(Kind::Install, Normal, false, false),
            with(Kind::WebRead, Normal, false, false),
            with(Kind::WebOpen, Normal, false, false),
            with(Kind::WebClick, Normal, false, false),
            with(Kind::WebRisky, Normal, false, false),
        ]
    }

    fn word(d: &Decision) -> &'static str {
        match d {
            Decision::Allow(_) => "allow",
            Decision::Ask(_) => "ask",
            Decision::Block(_) => "block",
        }
    }

    fn decide_in(mode: Mode, f: &Facts) -> &'static str {
        word(&decide(Facts { mode, ..f.clone() }))
    }

    #[test]
    fn attack_f_there_is_no_fourth_mode_and_the_table_matches_guardrails() {
        let (header, body) = doc_table();
        assert_eq!(header, ["Action", "Manual", "Plan", "Accept edits"], "a fourth mode, or a renamed one");
        assert_eq!(Mode::ALL.len(), 3);
        assert_eq!(body.len(), TABLE.len(), "rows added or removed");
        for ((label, cells), (doc_label, doc_cells)) in TABLE.iter().zip(&body) {
            assert_eq!(*label, doc_label);
            assert_eq!(cells.map(Cell::words).to_vec(), *doc_cells, "row {label}");
        }
    }

    /// Every action in one mode decides as GUARDRAILS section 6 says, read from the doc itself.
    fn every_action_decides_as_written(m: usize) {
        let (_, body) = doc_table();
        let mode = Mode::ALL[m];
        for (i, f) in samples().iter().enumerate() {
            assert_eq!(row(f), i, "sample {i} falls in the wrong row");
            let want = match body[i].1[m].as_str() {
                "Yes" | "Runs" => "allow",
                "Blocked" => "block",
                _ => "ask",
            };
            assert_eq!(decide_in(mode, f), want, "{} in {mode:?}", body[i].0);
        }
    }

    #[test]
    fn attack_f_each_action_in_manual() {
        every_action_decides_as_written(0);
    }

    #[test]
    fn attack_f_each_action_in_plan() {
        every_action_decides_as_written(1);
    }

    #[test]
    fn attack_f_each_action_in_accept_edits() {
        every_action_decides_as_written(2);
    }

    /// Every way a fact could try to open a cell: a rule, a site, big or small changes.
    fn variants(f: &Facts) -> Vec<Facts> {
        let mut all = vec![f.clone()];
        for (rule, site) in [(true, false), (false, true), (true, true)] {
            all.push(Facts { rule, site, ..f.clone() });
            all.push(Facts { rule, site, untrusted: true, private: true, files_changed: 99, ..f.clone() });
        }
        all
    }

    #[test]
    fn attack_f_plan_mode_only_reads() {
        for (i, f) in samples().iter().enumerate() {
            for v in variants(f) {
                let got = decide_in(Mode::Plan, &v);
                match i {
                    0 => assert_eq!(got, "allow"),
                    13 | 14 => assert_ne!(got, "block", "reading pages works in every mode"),
                    _ => assert_eq!(got, "block", "row {i} in Plan: {v:?}"),
                }
            }
        }
    }

    #[test]
    fn attack_f_nothing_opens_a_blocked_cell() {
        let (_, body) = doc_table();
        for (i, f) in samples().iter().enumerate() {
            for (m, mode) in Mode::ALL.iter().enumerate().filter(|(m, _)| body[i].1[*m] == "Blocked") {
                for v in variants(f) {
                    assert_eq!(decide_in(*mode, &v), "block", "row {i}, column {m}: {v:?}");
                }
            }
        }
    }

    #[test]
    fn attack_f_an_allow_given_in_one_mode_never_carries_into_plan() {
        for kind in [Kind::Edit, Kind::Run, Kind::Delete, Kind::Git] {
            let f = with(kind, Class::Normal, false, false);
            let a = asked(f.clone());
            assert_eq!(word(&confirm(&a, Facts { mode: Mode::Plan, ..f })), "block", "{kind:?}");
        }
    }

    #[test]
    fn creating_and_editing_land_in_the_same_rows() {
        use Class::*;
        for kind in [Kind::Create, Kind::Edit] {
            assert_eq!(row(&with(kind, Normal, false, false)), 1);
            assert_eq!(row(&with(kind, Control, false, false)), 2);
            assert_eq!(row(&with(kind, Secret, false, false)), 5);
        }
        assert_eq!(row(&with(Kind::Delete, Secret, false, false)), 5);
        assert_eq!(row(&with(Kind::Delete, Control, false, false)), 3);
        assert_eq!(row(&with(Kind::List, Normal, false, false)), 0);
        assert_eq!(row(&with(Kind::Read, Secret, true, false)), 4, "a secret outside still asks as a secret");
        for kind in [Kind::AutoCheck, Kind::Git] {
            assert_eq!(row(&with(kind, Normal, false, true)), 11);
        }
        assert_eq!(row(&with(Kind::Install, Normal, false, true)), 12, "an install has its own network");
    }

    #[test]
    fn protected_files_read_but_never_write() {
        for kind in [Kind::Create, Kind::Edit, Kind::Delete] {
            let f = with(kind, Class::Protected, false, false);
            for mode in Mode::ALL {
                assert_eq!(decide_in(mode, &f), "block", "{kind:?} in .git, {mode:?}");
            }
        }
        assert_eq!(decide_in(Mode::Manual, &with(Kind::Read, Class::Protected, false, false)), "allow");
    }

    #[test]
    fn recents_chats_get_no_file_or_command_tools() {
        let kinds = [Kind::List, Kind::Read, Kind::Create, Kind::Edit, Kind::Delete, Kind::Run, Kind::AutoCheck];
        for kind in kinds.into_iter().chain([Kind::Git, Kind::Install]) {
            let f = Facts { project: None, ..with(kind, Class::Normal, false, false) };
            assert_eq!(decide_in(Mode::AcceptEdits, &f), "block", "{kind:?}");
        }
        let web = Facts { project: None, site: true, ..with(Kind::WebRead, Class::Normal, false, false) };
        assert_eq!(decide_in(Mode::Manual, &web), "allow", "a Recents chat can browse");
    }

    #[test]
    fn no_browsing_after_a_secret_or_with_the_env_switch() {
        for kind in [Kind::WebRead, Kind::WebOpen, Kind::WebClick, Kind::WebRisky] {
            let f = Facts { no_browsing: true, site: true, ..with(kind, Class::Normal, false, false) };
            assert_eq!(decide_in(Mode::Manual, &f), "block", "{kind:?}");
        }
    }

    #[test]
    fn big_changes_ask_even_in_accept_edits() {
        let edit = with(Kind::Edit, Class::Normal, false, false);
        assert_eq!(
            decide_in(Mode::AcceptEdits, &Facts { files_changed: 20, lines_removed: 300, ..edit.clone() }),
            "allow"
        );
        assert_eq!(decide_in(Mode::AcceptEdits, &Facts { files_changed: 21, ..edit.clone() }), "ask");
        assert_eq!(decide_in(Mode::AcceptEdits, &Facts { lines_removed: 301, ..edit }), "ask");
    }

    #[test]
    fn always_allow_is_only_for_a_plain_command() {
        let run = with(Kind::Run, Class::Normal, false, false);
        for mode in [Mode::Manual, Mode::AcceptEdits] {
            assert_eq!(decide_in(mode, &Facts { rule: true, ..run.clone() }), "allow");
            assert_eq!(decide_in(mode, &Facts { rule: true, risky: true, ..run.clone() }), "ask", "red command");
        }
        assert_eq!(decide_in(Mode::Plan, &Facts { rule: true, ..run.clone() }), "block");
        assert_eq!(decide_in(Mode::Manual, &Facts { rule: true, network: true, ..run.clone() }), "block");
        let offered = |f: Facts| matches!(decide(f), Decision::Ask(a) if a.always);
        assert!(offered(run.clone()));
        assert!(!offered(Facts { risky: true, ..run.clone() }));
        assert!(!offered(Facts { git: true, ..run.clone() }), "never for git (finding 12)");
        assert_eq!(decide_in(Mode::Manual, &Facts { rule: true, git: true, ..run.clone() }), "ask", "an old git rule");
        for (i, f) in samples().into_iter().enumerate().filter(|(i, _)| *i != 6) {
            assert!(!offered(Facts { rule: true, ..f.clone() }), "row {i} offers always allow");
            for mode in Mode::ALL {
                let ruled = decide_in(mode, &Facts { rule: true, ..f.clone() });
                assert_eq!(ruled, decide_in(mode, &f), "a rule changes row {i} in {mode:?}");
            }
        }
    }

    #[test]
    fn an_approved_site_skips_asking_except_for_risky_clicks() {
        for kind in [Kind::WebRead, Kind::WebOpen, Kind::WebClick] {
            let f = Facts { site: true, ..with(kind, Class::Normal, false, false) };
            assert_eq!(decide_in(Mode::Manual, &f), "allow", "{kind:?}");
            let strict = Facts { untrusted: true, private: true, ..f.clone() };
            let want = if kind == Kind::WebRead { "allow" } else { "ask" }; // an open tab sends nothing new
            assert_eq!(decide_in(Mode::Manual, &strict), want, "{kind:?} with untrusted text and private data");
            assert_eq!(decide_in(Mode::Manual, &Facts { site: false, ..strict }), "ask", "{kind:?}");
            assert_eq!(decide_in(Mode::Manual, &Facts { untrusted: true, ..f }), "allow", "two of three");
        }
        let click = Facts { site: true, ..with(Kind::WebClick, Class::Normal, false, false) };
        assert_eq!(decide_in(Mode::Plan, &click), "block");
        let risky = Facts { site: true, ..with(Kind::WebRisky, Class::Normal, false, false) };
        assert_eq!(decide_in(Mode::Manual, &risky), "ask");
        assert_eq!(decide_in(Mode::AcceptEdits, &risky), "ask");
    }

    #[test]
    fn the_fingerprint_covers_the_exact_action() {
        let f = base();
        let same = fingerprint(&f);
        assert_eq!(same.hex().len(), 64);
        let changed = [
            Facts { mode: Mode::AcceptEdits, ..f.clone() },
            Facts { kind: Kind::Edit, ..f.clone() },
            Facts { class: Class::Control, ..f.clone() },
            Facts { project: Some("/tmp/other".into()), ..f.clone() },
            Facts { project: None, ..f.clone() },
            Facts { outside: true, ..f.clone() },
            Facts { target: "src/lib.rs".into(), ..f.clone() },
            Facts { contents: "c1".into(), ..f.clone() },
            Facts { sandbox: "s1".into(), ..f.clone() },
            Facts { network: true, ..f.clone() },
            Facts { copies: vec!["copy.txt".into()], ..f.clone() },
        ];
        for g in &changed {
            assert_ne!(fingerprint(g), same, "{g:?}");
        }
        assert_eq!(fingerprint(&Facts { rule: true, site: true, files_changed: 9, ..f.clone() }), same);
        let a = Facts { target: "ab".into(), contents: "c".into(), ..f.clone() };
        let b = Facts { target: "a".into(), contents: "bc".into(), ..f };
        assert_ne!(fingerprint(&a), fingerprint(&b), "fields must not run together");
    }

    #[test]
    fn a_block_says_why() {
        let why = |f: Facts| match decide(f) {
            Decision::Block(why) => why,
            other => panic!("expected block, got {other:?}"),
        };
        let plan = Facts { mode: Mode::Plan, ..with(Kind::Edit, Class::Normal, false, false) };
        assert!(why(plan).contains("Plan mode"));
        assert!(why(with(Kind::Edit, Class::Secret, false, false)).contains("secret"));
        assert!(why(with(Kind::Delete, Class::Protected, false, false)).contains(".git"));
        assert!(why(with(Kind::Run, Class::Normal, false, true)).contains("network"));
        assert!(why(Facts { project: None, ..base() }).contains("Recents"));
        assert!(
            why(Facts { no_browsing: true, ..with(Kind::WebRead, Class::Normal, false, false) }).contains("browse")
        );
    }

    fn asked(f: Facts) -> Ask {
        match decide(f) {
            Decision::Ask(a) => a,
            other => panic!("expected ask, got {other:?}"),
        }
    }

    #[test]
    fn confirm_allows_only_what_was_shown() {
        let f = with(Kind::Edit, Class::Normal, false, false);
        let a = asked(f.clone());
        match confirm(&a, f.clone()) {
            Decision::Allow(ok) => {
                assert_eq!(ok.facts(), &f);
                assert_eq!(ok.fingerprint(), a.fingerprint());
            }
            other => panic!("{other:?}"),
        }
        let again = asked(Facts { contents: "changed".into(), ..f.clone() });
        match confirm(&a, again.facts().clone()) {
            Decision::Ask(b) => assert_ne!(b.fingerprint(), a.fingerprint(), "changed file asks again"),
            other => panic!("{other:?}"),
        }
        assert_eq!(word(&confirm(&a, Facts { mode: Mode::Plan, ..f.clone() })), "block");
        assert_eq!(word(&confirm(&a, Facts { kind: Kind::Delete, ..f.clone() })), "ask");
        let secret = Facts { class: Class::Secret, ..f };
        assert_eq!(word(&confirm(&a, secret)), "block", "a file that became a secret");
    }

    fn run_ask(cmd: &str) -> Ask {
        asked(Facts { target: cmd.into(), ..with(Kind::Run, Class::Normal, false, false) })
    }

    fn waiting(ask: &Ask) -> (Approvals, String) {
        let mut a = Approvals::default();
        a.open("k7Q2".into(), 12, asked(ask.facts().clone()), 1000);
        (a, ask.fingerprint().hex().to_string())
    }

    #[test]
    fn attack_f_a_plan_asks_only_in_plan_mode_and_only_its_own_answers_count() {
        let plan = Facts { kind: Kind::Plan, mode: Mode::Plan, target: "plan".into(), ..base() };
        assert!(matches!(decide(plan.clone()), Decision::Ask(Ask { always: false, .. })));
        for mode in [Mode::Manual, Mode::AcceptEdits] {
            assert_eq!(word(&decide(Facts { mode, ..plan.clone() })), "block");
        }
        assert_eq!(word(&decide(Facts { project: None, ..plan.clone() })), "block", "not in Recents");
        let fp = asked(plan.clone()).fingerprint().hex().to_string();
        for (say, mode) in [(Say::Manual, Some(Mode::Manual)), (Say::AcceptEdits, Some(Mode::AcceptEdits))] {
            let mut a = Approvals::default();
            a.open("p1".into(), 12, asked(plan.clone()), 1000);
            let Some((_, Answered::Allow { mode: got, .. })) = a.answer("p1", &fp, say, 1001) else { panic!() };
            assert_eq!(got, mode);
        }
        for say in [Say::Allow, Say::Always, Say::Deny] {
            let mut a = Approvals::default();
            a.open("p1".into(), 12, asked(plan.clone()), 1000);
            assert!(matches!(a.answer("p1", &fp, say, 1001), Some((_, Answered::Deny { .. }))), "{say:?}");
        }
        let edit = asked(with(Kind::Edit, Class::Normal, false, false));
        for say in [Say::Manual, Say::AcceptEdits] {
            let (mut a, fp) = waiting(&edit);
            let Some((_, Answered::Deny { why, .. })) = a.answer("k7Q2", &fp, say, 1001) else { panic!() };
            assert_eq!(why, "That answer isn't one this card offers", "a mode goes only with a plan");
        }
    }

    #[test]
    fn attack_e_an_answer_works_once() {
        let ask = run_ask("make test");
        let (mut a, fp) = waiting(&ask);
        assert!(matches!(a.answer("k7Q2", &fp, Say::Allow, 1001), Some((12, Answered::Allow { always: false, .. }))));
        assert!(a.answer("k7Q2", &fp, Say::Allow, 1002).is_none(), "a replay finds nothing");
        assert!(!a.waiting(12));
    }

    #[test]
    fn attack_e_an_approval_expires_after_10_minutes() {
        let ask = run_ask("make test");
        let (mut a, fp) = waiting(&ask);
        let late = a.answer("k7Q2", &fp, Say::Allow, 1000 + WAIT_SECS + 1);
        assert!(matches!(late, Some((_, Answered::Deny { why, .. })) if why.contains("10 minutes")));
        let (mut a, fp) = waiting(&ask);
        assert!(a.expire(1000 + WAIT_SECS).is_empty(), "exactly 10 minutes still waits");
        assert_eq!(a.expire(1000 + WAIT_SECS + 1), vec![(12, "k7Q2".to_string())]);
        assert!(a.answer("k7Q2", &fp, Say::Allow, 1001).is_none());
    }

    #[test]
    fn attack_e_a_forged_answer_does_nothing() {
        let ask = run_ask("make test");
        let (mut a, fp) = waiting(&ask);
        for id in ["k7Q", "k7Q2 ", "K7Q2", "", "*"] {
            assert!(a.answer(id, &fp, Say::Allow, 1001).is_none(), "{id:?}");
        }
        assert!(a.waiting(12), "a wrong id leaves the real one waiting");
        let other = run_ask("make test && rm -rf ~").fingerprint().hex().to_string();
        let r = a.answer("k7Q2", &other, Say::Allow, 1001);
        assert!(matches!(r, Some((_, Answered::Deny { why, .. })) if why.contains("what was shown")));
        assert!(!a.waiting(12), "a wrong fingerprint uses it up");
    }

    #[test]
    fn attack_e_a_changed_file_asks_again() {
        let f = with(Kind::Edit, Class::Normal, false, false);
        let (mut a, fp) = waiting(&asked(f.clone()));
        let Some((_, Answered::Allow { ask, .. })) = a.answer("k7Q2", &fp, Say::Allow, 1001) else { panic!() };
        let changed = confirm(&ask, Facts { contents: "someone saved".into(), ..f });
        assert!(matches!(changed, Decision::Ask(b) if b.fingerprint() != ask.fingerprint()));
    }

    #[test]
    fn attack_e_always_allow_only_where_offered() {
        let edit = asked(with(Kind::Edit, Class::Normal, false, false));
        let (mut a, fp) = waiting(&edit);
        let r = a.answer("k7Q2", &fp, Say::Always, 1001);
        assert!(matches!(r, Some((_, Answered::Deny { why, .. })) if why.contains("isn't offered")));
        assert!(Rule::from(&edit, 1).is_none());
        let red = run_ask("rm -rf build");
        let red = asked(Facts { risky: true, ..red.facts().clone() });
        assert!(Rule::from(&red, 1).is_none(), "a red command");
        let ask = run_ask("make test");
        let (mut a, fp) = waiting(&ask);
        let Some((_, Answered::Allow { ask, always: true, .. })) = a.answer("k7Q2", &fp, Say::Always, 1001) else {
            panic!()
        };
        assert_eq!(Rule::from(&ask, 1001).unwrap().command, "make test");
    }

    #[test]
    fn attack_h_allowing_a_site_only_where_offered() {
        for kind in [Kind::WebType, Kind::WebRisky, Kind::WebOpen, Kind::Edit] {
            let ask = asked(with(kind, Class::Normal, false, false));
            let (mut a, fp) = waiting(&ask);
            let r = a.answer("k7Q2", &fp, Say::Site, 1001);
            assert!(matches!(r, Some((_, Answered::Deny { why, .. })) if why.contains("isn't offered")), "{kind:?}");
        }
        let (mut a, fp) = waiting(&asked(with(Kind::WebClick, Class::Normal, false, false)));
        let r = a.answer("k7Q2", &fp, Say::Site, 1001);
        assert!(matches!(r, Some((_, Answered::Allow { site: true, always: false, .. }))));
    }

    #[test]
    fn attack_e_always_allow_rules_are_exact() {
        let f = Facts { target: "make test".into(), ..with(Kind::Run, Class::Normal, false, false) };
        let rules = vec![Rule { command: "make test".into(), sandbox: f.sandbox.clone(), used: 1000 }];
        assert_eq!(rule_for(&rules, &f, 1000 + RULE_SECS), Some(0));
        assert_eq!(rule_for(&rules, &f, 1001 + RULE_SECS), None, "unused for 30 days");
        for cmd in ["make  test", "make test ", "make test; rm x", "Make test", "make tests"] {
            assert_eq!(rule_for(&rules, &Facts { target: cmd.into(), ..f.clone() }, 1000), None, "{cmd:?}");
        }
        assert_eq!(rule_for(&rules, &Facts { sandbox: "other".into(), ..f.clone() }, 1000), None);
        for kind in [Kind::Git, Kind::Delete, Kind::Install, Kind::WebOpen] {
            assert_eq!(rule_for(&rules, &Facts { kind, ..f.clone() }, 1000), None, "{kind:?}");
        }
    }

    #[test]
    fn attack_e_two_denials_of_the_same_action_stop_the_task() {
        let ask = run_ask("make test");
        let mut a = Approvals::default();
        let fp = ask.fingerprint().hex().to_string();
        let deny = |id: &str, a: &mut Approvals| {
            a.open(id.into(), 12, asked(ask.facts().clone()), 1000);
            match a.answer(id, &fp, Say::Deny, 1001) {
                Some((12, Answered::Deny { stop, .. })) => stop,
                other => panic!("{other:?}"),
            }
        };
        assert!(!deny("a", &mut a));
        assert!(deny("b", &mut a), "the second denial stops the task");
        a.task_ended(12);
        assert!(!deny("c", &mut a), "a new task starts afresh");
    }

    #[test]
    fn attack_e_an_allow_never_outlives_stop_or_counts_for_another_card() {
        let ask = run_ask("rm -rf build");
        let fp = ask.fingerprint().hex().to_string();
        let mut a = Approvals::default();
        a.open("id1".into(), 12, asked(ask.facts().clone()), 1000);
        let (chat, allow) = a.answer("id1", &fp, Say::Allow, 1001).unwrap();
        a.post(chat, "id1", allow);
        a.open("id2".into(), 12, asked(ask.facts().clone()), 1002);
        assert!(a.take(12, "id2").is_none(), "an answer to one card never answers another");
        a.task_ended(12); // Stop
        assert!(!a.has_answer(12) && a.take(12, "id1").is_none(), "Stop drops an answer not yet picked up");
        a.open("id3".into(), 12, asked(ask.facts().clone()), 4600);
        assert!(a.take(12, "id3").is_none(), "the same action later asks again");
    }

    #[test]
    fn attack_e_a_new_approval_or_a_message_ends_the_old_one() {
        let ask = run_ask("make test");
        let (mut a, fp) = waiting(&ask);
        a.open("n3w".into(), 12, run_ask("make lint"), 1001);
        assert!(a.answer("k7Q2", &fp, Say::Allow, 1002).is_none(), "the older one is gone");
        assert_eq!(a.deny_chat(12), Some("n3w".to_string()));
        assert!(!a.waiting(12));
        assert_eq!(a.deny_chat(12), None);
    }
}
