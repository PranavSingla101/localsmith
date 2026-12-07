//! The Guard: allow, ask or block, from facts alone (GUARDRAILS sections 6, 9, 10, 11, 13).
//! It reads no files, writes nothing and opens no connections, so it can be read and tested whole.
//! Only this file can make an `Authorized` action, and the code that acts accepts nothing else
//! (scripts/shape.py checks both).
#![cfg_attr(not(test), allow(dead_code))] // act() uses it from Stage 2.5

use sha2::{Digest, Sha256};

/// The three modes. There's no fourth (GUARDRAILS section 6); a test checks the table's columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Manual,
    Plan,
    AcceptEdits,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Manual, Mode::Plan, Mode::AcceptEdits];
}

/// What is wanted. Files and commands come from the model's tools; `AutoCheck` is the check
/// command you approved; the web kinds come from the browser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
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
    /// Buy, send, post, delete, submit and the like (section 13).
    WebRisky,
}

impl Kind {
    fn writes(self) -> bool {
        matches!(self, Kind::Create | Kind::Edit | Kind::Delete)
    }
    fn web(self) -> bool {
        matches!(self, Kind::WebRead | Kind::WebOpen | Kind::WebClick | Kind::WebRisky)
    }
}

/// What kind of file the target is, as `secrets.rs` and `paths.rs` found it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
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
#[derive(Debug, Clone, PartialEq, Eq)]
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
    /// You approved this site for this chat, typed this address, or it's a same-site link.
    pub site: bool,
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
        Kind::WebClick => 15,
        Kind::WebRisky => 16,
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
    Decision::Ask(Ask { facts: f, fingerprint, always, why })
}

/// Allow, ask or block.
pub fn decide(f: Facts) -> Decision {
    if f.project.is_none() && !f.kind.web() {
        return Decision::Block("Recents chats have no file or command tools");
    }
    if f.kind.web() && f.no_browsing {
        return Decision::Block("This chat can't browse: it has read a secret, or its project lets commands read .env");
    }
    let column = Mode::ALL.iter().position(|m| *m == f.mode).unwrap_or(0);
    let row = row(&f);
    // Section 12: with untrusted text and private data read, every outside action asks.
    let shortcut = f.site && !(f.untrusted && f.private);
    match TABLE[row].1[column] {
        Yes if row == 1 && (f.files_changed > 20 || f.lines_removed > 300) => {
            ask(f, false, "This task has changed more than 20 files, or this edit removes more than 300 lines")
        }
        Yes | Runs => allow(f),
        Blocked => Decision::Block(blocked_why(row)),
        Asks if row == 6 && f.rule && !f.risky => allow(f),
        Asks if row == 6 => {
            let always = !f.risky;
            ask(f, always, "Run this command?")
        }
        AsksOncePerSite if shortcut => allow(f),
        // An address you typed or a same-site link opens; ordinary clicks on an approved site.
        Asks if (row == 14 || row == 15) && shortcut => allow(f),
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
            site: false,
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
    fn three_modes_and_the_table_match_guardrails() {
        let (header, body) = doc_table();
        assert_eq!(header, ["Action", "Manual", "Plan", "Accept edits"], "a fourth mode, or a renamed one");
        assert_eq!(Mode::ALL.len(), 3);
        assert_eq!(body.len(), TABLE.len(), "rows added or removed");
        for ((label, cells), (doc_label, doc_cells)) in TABLE.iter().zip(&body) {
            assert_eq!(*label, doc_label);
            assert_eq!(cells.map(Cell::words).to_vec(), *doc_cells, "row {label}");
        }
    }

    #[test]
    fn every_cell_decides_as_written() {
        let (_, body) = doc_table();
        for (i, f) in samples().iter().enumerate() {
            assert_eq!(row(f), i, "sample {i} falls in the wrong row");
            for (m, mode) in Mode::ALL.iter().enumerate() {
                let want = match body[i].1[m].as_str() {
                    "Yes" | "Runs" => "allow",
                    "Blocked" => "block",
                    _ => "ask",
                };
                assert_eq!(decide_in(*mode, f), want, "{} in {mode:?}", body[i].0);
            }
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
        assert!(!offered(Facts { risky: true, ..run }));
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
            assert_eq!(decide_in(Mode::Manual, &strict), "ask", "{kind:?} with untrusted text and private data");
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
}
