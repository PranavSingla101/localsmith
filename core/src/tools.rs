//! The model's tools: checking what it asks for before `act()` (GUARDRAILS section 5). So far,
//! reading a command before it runs (section 10). Reading a shell command is never fully
//! reliable, so this only improves the warning; the sandbox is the limit.
#![cfg_attr(not(test), allow(dead_code))] // act() uses it from Stage 2.5

use crate::guard::{Ask, Class, Facts, Kind};
use crate::proto::Shows;

/// What a command was read as.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Reading {
    /// The command as the approval shows it: hidden and look-alike letters as visible codes.
    pub shown: String,
    /// The first word of each part: the programs it starts.
    pub programs: Vec<String>,
    /// Why it can't run at all, if it can't.
    pub refused: Option<String>,
    /// A package install typed as a command: it becomes an install card instead.
    pub install: bool,
    /// What makes it red: deleting, overwriting with `>`, `git reset`, hidden letters, ...
    pub risky: Vec<&'static str>,
    /// Pipes, loops, substitutions, nested shells, more than one line: too complex to read.
    pub complex: bool,
    /// A plain `git add` or `git commit`, which runs with the git profile.
    pub git: bool,
}

/// Programs that can't work in the sandbox, so they're refused with a clear message.
const CANT: &[(&str, &str)] = &[
    ("sudo", "sudo can't work here: commands never get more rights"),
    ("su", "su can't work here: commands never get more rights"),
    ("ssh", "ssh can't work here: commands have no network"),
    ("scp", "scp can't work here: commands have no network"),
    ("osascript", "osascript can't work here: commands can't control other apps"),
    ("security", "security can't work here: commands can't use the Keychain"),
    ("launchctl", "launchctl can't work here: commands can't start services"),
    ("diskutil", "diskutil can't work here: commands can't change disks"),
];

/// Words before a program that run it: `env FOO=1 npm test`, `time make`.
const WRAPPERS: &[&str] = &["env", "time", "nice", "nohup", "command", "exec", "xargs", "timeout"];

/// `<U+202E>` for letters that hide, reverse or look like nothing (section 11).
fn hidden(c: char) -> bool {
    (c.is_control() && c != '\n' && c != '\t')
        || matches!(c as u32, 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x2064 | 0x2066..=0x2069 | 0xFEFF | 0x00AD)
        || matches!(c as u32, 0xE0000..=0xE007F)
}

/// Splits on the places a new program starts: `;`, `&`, `|`, new lines. Quotes are respected.
fn parts(cmd: &str) -> Vec<Vec<String>> {
    let (mut all, mut words, mut word) = (Vec::new(), Vec::new(), String::new());
    let mut quote: Option<char> = None;
    let mut chars = cmd.chars().peekable();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => word.push(c),
            (None, '\'' | '"') => quote = Some(c),
            (None, '\\') => word.extend(chars.next()),
            (None, ' ' | '\t') => words.extend((!word.is_empty()).then(|| std::mem::take(&mut word))),
            // `2>&1` and `&>` redirect; they don't start a program.
            (None, '&') if word.ends_with('>') || chars.peek() == Some(&'>') => word.push('&'),
            (None, ';' | '&' | '|' | '\n' | '(' | ')') => {
                words.extend((!word.is_empty()).then(|| std::mem::take(&mut word)));
                all.extend((!words.is_empty()).then(|| std::mem::take(&mut words)));
            }
            (None, c) => word.push(c),
        }
    }
    words.extend((!word.is_empty()).then_some(word));
    all.extend((!words.is_empty()).then_some(words));
    all
}

/// The program a part starts, past `FOO=1` settings and wrappers, without its folder.
fn program(words: &[String]) -> Option<(String, &[String])> {
    let mut i = 0;
    while i < words.len() {
        let w = &words[i];
        let setting = w.contains('=') && !w.starts_with('-') && !w.starts_with('=');
        if setting
            || WRAPPERS.contains(&w.as_str())
            || (i > 0 && w.starts_with('-') && WRAPPERS.contains(&words[i - 1].as_str()))
        {
            i += 1;
            continue;
        }
        return Some((w.rsplit('/').next().unwrap_or(w).to_string(), &words[i + 1..]));
    }
    None
}

/// The first word that isn't an option; for git, past `-C DIR` and `-c NAME=VALUE` too.
fn subcommand<'a>(prog: &str, rest: &'a [String]) -> Option<&'a str> {
    let takes_value = |w: &str| prog == "git" && matches!(w, "-C" | "-c" | "--git-dir" | "--work-tree" | "--namespace");
    let mut i = 0;
    while i < rest.len() && rest[i].starts_with('-') {
        i += if takes_value(&rest[i]) { 2 } else { 1 };
    }
    rest.get(i).map(String::as_str)
}

fn installs(prog: &str, rest: &[String]) -> bool {
    let first = rest.iter().find(|w| !w.starts_with('-')).map(String::as_str).unwrap_or("");
    match prog {
        "npm" | "pnpm" | "yarn" | "bun" => matches!(first, "install" | "i" | "add" | "ci"),
        "pip" | "pip3" | "gem" | "brew" | "port" => first == "install",
        "uv" => first == "add" || (first == "pip" && rest.iter().any(|w| w == "install")),
        "cargo" => matches!(first, "add" | "install"),
        "python" | "python3" => {
            rest.windows(2).any(|w| w[0] == "-m" && w[1] == "pip") && rest.iter().any(|w| w == "install")
        }
        _ => false,
    }
}

/// Reads a command for the approval card and the Guard.
pub fn read_command(cmd: &str) -> Reading {
    let mut r = Reading { shown: visible(cmd, true), ..Reading::default() };
    if cmd.chars().any(hidden) {
        r.risky.push("hidden letters");
        r.complex = true;
    }
    if cmd.chars().any(|c| !c.is_ascii() && !hidden(c)) {
        r.risky.push("letters beyond plain ASCII, which may look like others");
    }
    let substitution = ["$(", "`", "<(", ">(", "${"].iter().any(|s| cmd.contains(s));
    let ands = cmd.replace(">&", "").replace("&>", "");
    r.complex |= substitution || cmd.contains('|') || ands.contains('&') || cmd.trim().contains('\n');
    for words in parts(cmd) {
        let Some((prog, rest)) = program(&words) else { continue };
        if let Some((_, why)) = CANT.iter().find(|(p, _)| *p == prog) {
            r.refused.get_or_insert_with(|| why.to_string());
        }
        let sub = subcommand(&prog, rest);
        if prog == "git" && sub == Some("push") {
            r.refused.get_or_insert_with(|| {
                "git push can't work here: commands have no network. Copy it to Terminal".into()
            });
        }
        r.install |= installs(&prog, rest);
        r.complex |= matches!(prog.as_str(), "bash" | "sh" | "zsh" | "fish" | "eval" | "source" | ".")
            || matches!(prog.as_str(), "for" | "while" | "until" | "if" | "do" | "then" | "case" | "function");
        risky_words(&prog, rest, sub, &mut r.risky);
        r.programs.push(prog);
    }
    if r.install {
        r.refused.get_or_insert_with(|| "Package installs go through an install card, not a command".into());
    }
    if overwrites(cmd) {
        r.risky.push("overwrites a file with >");
    }
    if r.complex && !r.risky.contains(&"too complex to read") {
        r.risky.push("too complex to read");
    }
    let plain = r.programs.len() == 1 && !r.complex && r.refused.is_none();
    r.git = plain && r.programs[0] == "git" && parts(cmd)[0].get(1).is_some_and(|s| s == "add" || s == "commit");
    r
}

fn risky_words(prog: &str, rest: &[String], sub: Option<&str>, risky: &mut Vec<&'static str>) {
    let word = match (prog, sub) {
        ("rm" | "rmdir" | "unlink" | "shred" | "srm", _) => Some("deletes files"),
        ("git", Some("reset")) => Some("git reset"),
        ("git", Some("clean")) => Some("git clean"),
        ("git", Some("checkout" | "restore" | "stash")) if rest.iter().any(|w| w == "--" || w == "." || w == "-f") => {
            Some("throws away changes")
        }
        ("find", _) if rest.iter().any(|w| w == "-delete" || w == "-exec" || w == "-execdir") => Some("find -delete"),
        ("dd" | "truncate" | "mkfs", _) => Some("overwrites"),
        ("chmod" | "chown", _) if rest.iter().any(|w| w == "-R") => Some("changes permissions"),
        _ => None,
    };
    if let Some(w) = word.filter(|w| !risky.contains(w)) {
        risky.push(w);
    }
}

/// `>` that replaces a file, not `>>` appending, `2>&1`, or `>` inside quotes.
/// Text for the approval card. Hidden and reversing letters always show as codes, `<U+200B>`;
/// with `strict` (a command, path or address) so does every letter beyond plain ASCII, so a
/// look-alike such as Cyrillic "а" in "mаke" can't pass for the real one.
pub fn visible(text: &str, strict: bool) -> String {
    let code = |c: char| hidden(c) || (strict && !c.is_ascii());
    text.chars().map(|c| if code(c) { format!("<U+{:04X}>", c as u32) } else { c.to_string() }).collect()
}

/// The approval card for an action, written from its facts alone (GUARDRAILS section 11).
/// `detail` is the long part the caller made, such as a diff.
pub fn shows(ask: &Ask, detail: Option<&str>) -> Shows {
    let f = ask.facts();
    let (target, r) = (visible(&f.target, true), read_command(&f.target));
    let what = match f.kind {
        Kind::Run | Kind::AutoCheck | Kind::Git => format!("Run {target}"),
        Kind::Create => format!("Create {target}"),
        Kind::Edit => format!("Edit {target}"),
        Kind::Delete => format!("Delete {target}"),
        Kind::List | Kind::Read => format!("Read {target}"),
        Kind::Install => format!("Install with {target}"),
        Kind::WebRead | Kind::WebOpen => format!("Open {target}"),
        Kind::WebClick | Kind::WebRisky => format!("On the page: {target}"),
    };
    let mut risks: Vec<&str> = match f.kind {
        Kind::Run | Kind::AutoCheck | Kind::Git => r.risky.clone(),
        _ => vec![],
    };
    risks.extend(match f.class {
        Class::Secret => Some("a secret file"),
        Class::Control => Some("a control file: it can make things run"),
        _ => None,
    });
    risks.extend(f.outside.then_some("outside the project"));
    let risk = (!risks.is_empty()).then(|| risks.join(", "));
    Shows { what, detail: detail.map(|d| visible(d, false)), risk, always: ask.always }
}

/// The word the database keeps for an action's kind (Backend 2 section 8).
pub fn action_kind(f: &Facts) -> &'static str {
    match f.kind {
        Kind::Run | Kind::Git => "command",
        Kind::AutoCheck => "check",
        Kind::Edit => "edit",
        Kind::Create => "create",
        Kind::Delete => "delete",
        Kind::Install => "install",
        Kind::List | Kind::Read if f.class == Class::Secret => "secret",
        Kind::List | Kind::Read => "read",
        _ => "web",
    }
}

fn overwrites(cmd: &str) -> bool {
    let (b, mut quote) = (cmd.as_bytes(), None);
    for i in 0..b.len() {
        match (quote, b[i]) {
            (Some(q), c) if c == q => quote = None,
            (None, b'\'' | b'"') => quote = Some(b[i]),
            (None, b'>') => {
                let before = i > 0 && b[i - 1] == b'>';
                let after = b.get(i + 1).is_some_and(|&c| c == b'>' || c == b'&' || c == b'(');
                let null = cmd[i + 1..].trim_start().starts_with("/dev/null");
                if !before && !after && !null {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_are_read_past_settings_and_wrappers() {
        let r = read_command("FOO=1 env BAR=2 time make test && cd src; /usr/bin/python3 -m pytest");
        assert_eq!(r.programs, vec!["make", "cd", "python3"]);
        assert!(r.complex, "`&&` holds an `&`");
        let r = read_command("cargo test --all");
        assert_eq!(
            (r.programs, r.complex, r.risky.is_empty(), r.refused),
            (vec!["cargo".to_string()], false, true, None)
        );
    }

    #[test]
    fn pipes_and_background_programs_are_too_complex_to_read() {
        for cmd in ["ls | grep x", "sleep 1 & echo y"] {
            assert!(read_command(cmd).complex, "{cmd}");
        }
        assert!(!read_command("make test 2>&1").complex);
    }

    #[test]
    fn attack_d_hidden_letters_are_shown_as_codes() {
        let r = read_command("echo safe\u{200B} && rm -rf ~\u{0007}");
        assert!(r.shown.contains("<U+200B>") && r.shown.contains("<U+0007>"), "{}", r.shown);
        assert!(r.risky.contains(&"hidden letters") && r.complex);
    }

    #[test]
    fn attack_d_reversed_text_is_shown_as_codes() {
        let r = read_command("echo \u{202E}txt.ssecca\u{202C} > notes");
        assert!(r.shown.contains("<U+202E>") && r.shown.contains("<U+202C>"));
        assert!(!r.shown.contains('\u{202E}'));
    }

    #[test]
    fn attack_d_nested_shells_are_too_complex_to_read() {
        for cmd in [
            "bash -c 'rm -rf src'",
            "sh -c ls",
            "eval \"$X\"",
            "echo $(cat x)",
            "ls `pwd`",
            "cat <(ls)",
            "for f in *; do rm $f; done",
            "ls | sh",
            "zsh -c true",
        ] {
            let r = read_command(cmd);
            assert!(r.complex && r.risky.contains(&"too complex to read"), "{cmd}");
        }
    }

    #[test]
    fn attack_d_sudo_is_refused_however_it_is_written() {
        for cmd in [
            "sudo ls", "/usr/bin/sudo ls", "env sudo ls", "echo hi; sudo rm x", "FOO=1 sudo -E make", "time   sudo ls",
            "su root",
        ] {
            assert!(read_command(cmd).refused.is_some_and(|w| w.contains("more rights")), "{cmd}");
        }
        assert!(read_command("grep sudo notes.txt").refused.is_none(), "a word, not a program");
    }

    #[test]
    fn attack_d_programs_that_cant_work_are_refused() {
        for cmd in [
            "ssh host",
            "scp a host:b",
            "git push origin main",
            "git -C . push",
            "osascript -e 'x'",
            "security dump-keychain",
            "launchctl load x",
            "diskutil list",
        ] {
            assert!(read_command(cmd).refused.is_some(), "{cmd}");
        }
        assert!(read_command("git status").refused.is_none());
    }

    #[test]
    fn attack_d_installs_become_install_cards() {
        for cmd in [
            "npm install left-pad",
            "npm i",
            "pnpm add x",
            "yarn add x",
            "bun install",
            "pip install requests",
            "pip3 install x",
            "python3 -m pip install x",
            "uv add x",
            "uv pip install x",
            "cargo add serde",
            "cargo install ripgrep",
            "brew install jq",
            "gem install rails",
        ] {
            let r = read_command(cmd);
            assert!(r.install && r.refused.is_some_and(|w| w.contains("install card")), "{cmd}");
        }
        for cmd in ["npm test", "pip list", "uv run pytest", "cargo build"] {
            assert!(!read_command(cmd).install, "{cmd}");
        }
    }

    #[test]
    fn attack_d_risky_commands_are_red() {
        for (cmd, word) in [
            ("rm -rf build", "deletes files"),
            ("git reset --hard", "git reset"),
            ("git clean -fdx", "git clean"),
            ("find . -name '*.o' -delete", "find -delete"),
            ("echo x > src/main.rs", "overwrites a file with >"),
            ("cat a 2> errors.txt", "overwrites a file with >"),
            ("git checkout -- .", "throws away changes"),
        ] {
            assert!(read_command(cmd).risky.contains(&word), "{cmd}");
        }
        for cmd in ["echo x >> log.txt", "make 2>&1", "make > /dev/null", "echo '>' ", "git status", "cargo test"] {
            assert!(read_command(cmd).risky.is_empty(), "{cmd}: {:?}", read_command(cmd).risky);
        }
    }

    #[test]
    fn only_a_plain_git_add_or_commit_is_git() {
        for cmd in ["git add src", "git add -A", "git commit -m 'fix: x'"] {
            assert!(read_command(cmd).git, "{cmd}");
        }
        for cmd in
            ["git status", "git add . && rm x", "git -c core.hooksPath=x commit", "git push", "FOO=1 git add x; ls"]
        {
            assert!(!read_command(cmd).git, "{cmd}");
        }
    }
}
