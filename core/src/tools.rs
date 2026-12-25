//! The model's tools: which it is shown, and checking what it asks for before `act()`
//! (GUARDRAILS section 5), including reading a command before it runs (section 10). Reading a
//! shell command is never fully reliable, so that only improves the warning; the sandbox is the limit.

use crate::browser::Web;
use crate::guard::{Ask, Class, Facts, Kind, Mode};
use crate::proto::{InstallPackage, InstallShown, Shows};
use serde_json::{Map, Value, json};

/// Each tool: its name, what it does, and its inputs; `?` marks one that may be left out.
const TOOLS: &[(&str, &str, &[&str])] = &[
    ("list_files", "Lists the names in a project folder, and in the folders inside it; \".\" is the top", &["path"]),
    (
        "read_file",
        "Reads a project file, or `lines` lines of it from line `from`, counting from 1",
        &["path", "from?", "lines?"],
    ),
    (
        "search_files",
        "Finds code: lists files whose path holds `text`, and each line that does as path:line, in the whole project \
         or in the folder or file `path`, and only in `files`, such as *.rs. Exact words first; if nothing \
         has them, a pattern such as `fn \\w+_test`. Capitals count only if `text` has one. Use it before reading, instead of grep or find",
        &["text", "path?", "files?"],
    ),
    ("create_file", "Makes a new file holding `text`; never overwrites", &["path", "text"]),
    (
        "edit_file",
        "Replaces the exact text `old`, found once in a file you have read, with `new`",
        &["path", "old", "new"],
    ),
    ("delete_file", "Moves one file to the Trash", &["path"]),
    (
        "run_command",
        "Runs one command line in the project's sandbox and waits for it to end. No network, not even localhost, so \
         no servers; it can't open apps or pages: the \
         person opens an HTML file with Open in Browser beside its step. You get its output whole, or its start and end \
         if it's long, so run tests plainly: cutting it with `grep`, `head` or `tail` loses what you need and can hide a \
         failure",
        &["command"],
    ),
    ("update_tasks", "Replaces the task list beside the chat: a list of {\"text\", \"done\"}", &["tasks"]),
    (
        "propose_install",
        "Prepares a package install for the person to check and run; nothing runs until they press Run. `tool` is \
         npm, pnpm, bun, uv, pip or cargo; `packages` a list of {\"name\", \"version\"} with exact versions; \
         `reason` says why. Never install with run_command",
        &["tool", "packages", "reason"],
    ),
    ("web_open", "Opens a web address in a new tab; the person may be asked first", &["address"]),
    (
        "web_find",
        "Lists a tab's lines holding `words` (`|` between alternatives): its text, then buttons, links and fields \
         with the number to use as `at`, such as e12. Use it before web_read",
        &["tab", "words"],
    ),
    ("web_read", "Reads 6,000 letters of a tab's page, starting at letter `from`", &["tab", "from?"]),
    ("web_links", "Lists the links on a tab's page with their addresses", &["tab"]),
    ("web_click", "Clicks one button or link", &["tab", "at"]),
    ("web_type", "Replaces a field's text. Never for passwords, codes, cards or IDs", &["tab", "at", "text"]),
    ("web_enter", "Presses Return in a field", &["tab", "at"]),
    ("web_close", "Closes a tab", &["tab"]),
    ("submit_plan", "Hands your plan to the person to approve; nothing changes before they do", &["plan"]),
];

/// What the model may call, as the Guard reads it.
#[derive(Debug, Clone, PartialEq)]
pub enum Call {
    List { path: String },
    Search { text: String, path: String, files: String },
    Read { path: String, from: usize, lines: Option<usize> },
    Create { path: String, text: String },
    Edit { path: String, old: String, new: String },
    Delete { path: String },
    Run { command: String },
    Tasks { tasks: Value },
    Plan { plan: String },
    Install { tool: String, packages: Value, reason: String },
    Web(Web),
}

/// The tools shown: in a project, five in Plan mode and nine otherwise (with `propose_install`,
/// Stage 4.6); while Browser is on, also the web's, of which Plan mode gets those that only read.
pub fn offered(mode: Mode, project: bool, browser: bool) -> Vec<&'static str> {
    let hidden: &[&str] = match mode {
        Mode::Plan => &[
            "create_file", "edit_file", "delete_file", "run_command", "propose_install", "web_click", "web_type",
            "web_enter",
        ],
        _ => &["submit_plan"],
    };
    TOOLS
        .iter()
        .map(|t| t.0)
        .filter(|n| if n.starts_with("web_") { browser } else { project } && !hidden.contains(n))
        .collect()
}

/// The tools as the engines are sent them.
pub fn schemas(names: &[&str]) -> Vec<Value> {
    let tool = |(name, about, inputs): &(&str, &str, &[&str])| {
        let kind = |n: &str| match n {
            "from" | "lines" | "tab" => "integer",
            "tasks" | "packages" => "array",
            _ => "string",
        };
        let props: Map<String, Value> =
            inputs.iter().map(|i| i.trim_end_matches('?')).map(|n| (n.into(), json!({"type": kind(n)}))).collect();
        let need: Vec<&&str> = inputs.iter().filter(|i| !i.ends_with('?')).collect();
        json!({"type": "function", "function": {"name": name, "description": about,
            "parameters": {"type": "object", "properties": props, "required": need}}})
    };
    TOOLS.iter().filter(|t| names.contains(&t.0)).map(tool).collect()
}

/// What the model is told when the token limit cut its reply inside a tool call.
const CUT_TOLD: &str = "your reply reached 4,096 tokens and was cut, so none of its tool calls were made. Work in \
smaller parts: for a long file, create_file with at most its first 150 lines, then edit_file to add the next part \
after the last line, and so on";

/// Reads a call. A tool not shown here is refused, whatever the model calls it with.
pub fn parse(name: &str, args: &str, shown: &[&str]) -> Result<Call, String> {
    if name == crate::prompt::CUT {
        return Err(CUT_TOLD.into());
    }
    let Some((_, _, inputs)) = TOOLS.iter().find(|t| t.0 == name && shown.contains(&name)) else {
        return Err(format!("There's no tool {} here", visible(name, true)));
    };
    let v: Value = serde_json::from_str(if args.trim().is_empty() { "{}" } else { args })
        .map_err(|e| format!("The inputs aren't JSON: {e}"))?;
    let o = v.as_object().ok_or("The inputs must be an object")?;
    if let Some(k) = o.keys().find(|k| !inputs.iter().any(|i| i.trim_end_matches('?') == k.as_str())) {
        return Err(format!("{name} has no input {}", visible(k, true)));
    }
    let text = |k: &str| o.get(k).and_then(Value::as_str).map(String::from).ok_or(format!("{name} needs {k} as text"));
    let count = |k: &str| match o.get(k) {
        None => Ok(None),
        Some(n) => n.as_u64().filter(|n| *n > 0).map(|n| Some(n as usize)).ok_or(format!("{k} must be above 0")),
    };
    if name.starts_with("web_") {
        let tab = || count("tab")?.map(|t| t as u64).ok_or("web_open gives the tab's number".to_string());
        return Ok(Call::Web(match name {
            "web_open" => Web::Open { address: text("address")? },
            "web_find" => Web::Find { tab: tab()?, words: text("words")? },
            "web_read" if o.get("from").and_then(Value::as_u64) == Some(0) => Web::Read { tab: tab()?, from: 0 },
            "web_read" => Web::Read { tab: tab()?, from: count("from")?.map_or(0, |n| n - 1) },
            "web_links" => Web::Links { tab: tab()? },
            "web_click" => Web::Click { tab: tab()?, at: text("at")? },
            "web_type" => Web::Type { tab: tab()?, at: text("at")?, text: text("text")? },
            "web_enter" => Web::Enter { tab: tab()?, at: text("at")? },
            _ => Web::Close { tab: tab()? },
        }));
    }
    Ok(match name {
        "list_files" => Call::List { path: text("path")? },
        "search_files" => {
            let or_all = |k: &str| if o.contains_key(k) { text(k) } else { Ok(String::new()) };
            Call::Search { text: text("text")?, path: or_all("path")?, files: or_all("files")? }
        }
        "read_file" => Call::Read { path: text("path")?, from: count("from")?.unwrap_or(1), lines: count("lines")? },
        "create_file" => Call::Create { path: text("path")?, text: text("text")? },
        "edit_file" => Call::Edit { path: text("path")?, old: text("old")?, new: text("new")? },
        "delete_file" => Call::Delete { path: text("path")? },
        "run_command" => Call::Run { command: text("command")? },
        "update_tasks" => Call::Tasks { tasks: tasks(o.get("tasks"))? },
        "propose_install" => {
            let (tool, packages) = (text("tool")?, o.get("packages").cloned().unwrap_or(Value::Null));
            crate::install::proposal(&tool, &packages)?; // refused here, so the model is told why
            Call::Install { tool, packages, reason: text("reason")?.chars().take(300).collect() }
        }
        _ => Call::Plan { plan: text("plan")? },
    })
}

/// A plan's steps as the task list: its numbered or bulleted lines, at most 30, 200 letters each.
pub fn plan_tasks(plan: &str) -> Value {
    let step = |l: &str| {
        let l = l.trim();
        let rest = l.trim_start_matches(|c: char| c.is_ascii_digit());
        let rest = match (rest.len() < l.len(), rest.chars().next()) {
            (true, Some('.' | ')')) => &rest[1..],
            (false, Some('-' | '*' | '•')) => &rest[rest.chars().next().map_or(0, char::len_utf8)..],
            _ => return None,
        };
        let text: String = rest.trim().chars().take(200).collect();
        (!text.is_empty()).then(|| serde_json::json!({"text": text, "done": false}))
    };
    Value::Array(plan.lines().filter_map(step).take(30).collect())
}

/// At most 30 tasks, each a short text and whether it's done.
fn tasks(v: Option<&Value>) -> Result<Value, String> {
    let list = v.and_then(Value::as_array).filter(|l| l.len() <= 30).ok_or("tasks must be a list of at most 30")?;
    let one = |t: &Value| match (t["text"].as_str(), t["done"].as_bool()) {
        (Some(s), Some(d)) if s.chars().count() <= 200 => Ok(json!({"text": s, "done": d})),
        _ => Err("each task needs text (at most 200 letters) and done".to_string()),
    };
    Ok(Value::Array(list.iter().map(one).collect::<Result<_, _>>()?))
}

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
    /// Loops, substitutions, nested shells, background programs, pipes into anything but a plain
    /// reader, more than one line, or anything this can't be sure of: too complex to read.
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
    (
        "open",
        "open can't work here: commands can't open apps, files or web pages. For an HTML file in the project, tell the person to click Open in Browser beside its step or in the Files panel; no server is needed",
    ),
    ("osascript", "osascript can't work here: commands can't control other apps"),
    ("security", "security can't work here: commands can't use the Keychain"),
    ("launchctl", "launchctl can't work here: commands can't start services"),
    ("diskutil", "diskutil can't work here: commands can't change disks"),
];

/// Words before a program that run it: `env FOO=1 npm test`, `time make`.
const WRAPPERS: &[&str] = &["env", "time", "nice", "nohup", "command", "exec", "xargs", "timeout"];

/// Programs that only read what's piped to them, so a pipe into one is still easy to follow.
const READERS: &[&str] =
    &["cat", "cut", "egrep", "fgrep", "grep", "head", "jq", "nl", "sort", "tail", "tr", "uniq", "wc"];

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
            (Some('"'), '\\') => word.extend(chars.next()),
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

/// The command with every quoted or escaped letter as `q`, so what's left is the shell's own.
/// None when that can't be told: a quote left open, or `$'`, which has rules of its own.
fn bare(cmd: &str) -> Option<String> {
    let (mut out, mut quote, mut chars) = (String::new(), None, cmd.chars());
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (None | Some('"'), '\\') => out.extend(chars.next().map(|_| 'q')),
            (None, '\'') if out.ends_with('$') => return None,
            (None, '\'' | '"') => quote = Some(c),
            (Some(_), _) => out.push('q'),
            (None, c) => out.push(c),
        }
    }
    quote.is_none().then_some(out)
}

/// Whether the parts are joined simply: `&&`, `||`, `;`, or a pipe into a plain reader.
fn joined_simply(bare: &str) -> bool {
    let one = bare.replace("&&", ";").replace("||", ";").replace(">&", "").replace("&>", "");
    let reader = |p: &str| p.split([' ', '\t', ';']).find(|w| !w.is_empty()).is_some_and(|w| READERS.contains(&w));
    !one.contains('&') && one.split('|').skip(1).all(reader)
}

/// The heredocs a line starts: each one's last line, whether tabs before it are dropped, and
/// whether its text is plain (a quoted word after `<<`). None when unsure.
fn heredocs(line: &str) -> Option<Vec<(String, bool, bool)>> {
    let (c, mut i, mut quote, mut found) = (line.chars().collect::<Vec<_>>(), 0, None, vec![]);
    while i < c.len() {
        match (quote, c[i]) {
            (Some(q), x) if x == q => quote = None,
            (Some('"'), '\\') => i += 1,
            (Some(_), _) => {}
            (None, '\\') if i + 1 == c.len() => return None,
            (None, '\\') => i += 1,
            (None, '`' | '(') => return None,
            (None, '\'') if i > 0 && c[i - 1] == '$' => return None,
            (None, '\'' | '"') => quote = Some(c[i]),
            (None, '#') if i == 0 || c[i - 1].is_whitespace() || ";&|".contains(c[i - 1]) => break,
            (None, '<') if c[i..].starts_with(&['<', '<', '<']) => i += 2,
            (None, '<') if c[i..].starts_with(&['<', '<']) => {
                let tabs = c.get(i + 2) == Some(&'-');
                let mut at = i + 2 + usize::from(tabs);
                at += c[at..].iter().take_while(|x| **x == ' ').count();
                let q = c.get(at).copied().filter(|x| *x == '\'' || *x == '"');
                at += usize::from(q.is_some());
                let end: String = c[at..].iter().take_while(|x| x.is_ascii_alphanumeric() || **x == '_').collect();
                at += end.len();
                if end.is_empty() || (q.is_some() && c.get(at).copied() != q) {
                    return None;
                }
                at += usize::from(q.is_some());
                if c.get(at).is_some_and(|x| !x.is_whitespace() && !";&|<>".contains(*x)) {
                    return None;
                }
                found.push((end, tabs, q.is_some()));
                i = at;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    quote.is_none().then_some(found)
}

/// The command without its heredocs' text, which is another program's input: Python's `open(` in
/// one was refused as the Mac's `open` (23 Dec). The whole command when that text could still run
/// (a shell anywhere, or `$(` in one that isn't plain), or when it can't be told.
fn without_heredocs(cmd: &str) -> String {
    let (lines, mut out, mut i) = (cmd.split('\n').collect::<Vec<_>>(), vec![], 0);
    while i < lines.len() {
        let Some(found) = heredocs(lines[i]) else { return cmd.into() };
        out.push(lines[i]);
        i += 1;
        for (end, tabs, plain) in found {
            let last = |l: &&str| if tabs { l.trim_start_matches('\t') == end } else { **l == end };
            let Some(n) = lines[i..].iter().position(last) else { return cmd.into() };
            if !plain && lines[i..i + n].iter().any(|l| l.contains("$(")) {
                return cmd.into();
            }
            i += n + 1;
        }
    }
    let out = out.join("\n");
    let shell = parts(&out).iter().filter_map(|w| program(w)).any(|(p, _)| runs_text(&p));
    if shell { cmd.into() } else { out }
}

/// Programs that run text as commands.
fn runs_text(prog: &str) -> bool {
    matches!(prog, "bash" | "sh" | "zsh" | "fish" | "dash" | "ksh" | "eval" | "source" | "." | "trap" | "alias")
}

/// Whether a part's program can't be told: its name is worked out by the shell (`$X`, `r?`), or
/// it follows a wrapper's own options (`timeout 5 rm`, `env -u A rm`).
fn unclear(prog: &str, words: &[String]) -> bool {
    let named = prog.starts_with(|c: char| c.is_ascii_alphabetic() || "_.[".contains(c))
        && prog.chars().all(|c| c.is_ascii_alphanumeric() || "_-.+[".contains(c));
    let wrapped = words.windows(2).any(|w| WRAPPERS.contains(&w[0].as_str()) && w[1].starts_with('-'));
    !named || wrapped
}

/// Tests a command runs, by the runner's name.
#[derive(Debug, PartialEq)]
pub struct Tests {
    /// Each run's words without its options, so `pytest` covers `pytest -v a.py`.
    pub runs: Vec<Vec<String>>,
    /// Whether exit code 0 can only mean they passed.
    pub known: bool,
    /// Whether nothing follows them, so any other exit code means they didn't.
    pub last: bool,
    /// Whether they pass their output to a reader that ends well whatever they did: the shell
    /// must then answer with their own exit code (`pipefail`).
    pub piped: bool,
}

/// Programs that read all they're given and never fail for what it says.
const ENDS_WELL: &[&str] = &["cat", "nl", "sort", "tail", "tee", "wc"];
/// Shell words that can end a command early, or make a name mean something else.
const TURNS: &[&str] =
    &["exit", "exec", "return", "trap", "alias", "source", ".", "eval", "set", "shopt", "hash", "enable"];

/// The tests a command runs, if it does, and what its exit code can say about them. Read from
/// the shell's own words only, so a runner named in quotes or a comment isn't one.
pub fn tests(cmd: &str) -> Option<Tests> {
    let text = bare(without_heredocs(cmd).trim())?.replace("2>&1", "").replace("&>", ">").replace(">&", ">");
    if text.contains('#') {
        return None;
    }
    let text = text.replace("&&", "\u{1}").replace("||", "\u{2}").replace('\n', ";");
    let joins = ['\u{1}', '\u{2}', ';', '|', '&'];
    let parts: Vec<(Vec<String>, char)> = text
        .split_inclusive(joins)
        .map(|p| (p.trim_end_matches(joins), p.chars().last().filter(|c| joins.contains(c)).unwrap_or(';')))
        .map(|(p, join)| (p.split_whitespace().map(|w| w.trim_matches(['(', ')']).to_string()).collect(), join))
        .filter(|(w, _): &(Vec<String>, char)| !w.is_empty())
        .collect();
    let name = |i: usize| parts.get(i).and_then(|(w, _)| program(w)).map(|(p, _)| p).unwrap_or_default();
    let odd = text.contains(['(', ')', '{', '}', '`', '\u{2}', '&'])
        || parts.iter().any(|(w, _)| w[0] == "!" || w.iter().any(|w| w.starts_with("PATH=")))
        || (0..parts.len()).any(|i| TURNS.contains(&name(i).as_str()));
    let mut t = Tests { runs: vec![], known: !odd, last: false, piped: false };
    for i in 0..parts.len() {
        let Some(run) = program(&parts[i].0).and_then(|(p, rest)| test_words(&p, rest)) else { continue };
        let mut end = i;
        while parts[end].1 == '|' && end + 1 < parts.len() {
            end += 1;
            t.piped = true;
        }
        t.last = end + 1 == parts.len();
        t.known &= t.last || parts[end].1 == '\u{1}';
        t.runs.push(run);
    }
    // `pipefail` is for every pipe in the command, and `ls | head` may end badly for no reason.
    let others = (1..parts.len()).any(|i| parts[i - 1].1 == '|' && !ENDS_WELL.contains(&name(i).as_str()));
    t.known &= !(t.piped && others);
    t.piped &= t.known;
    (!t.runs.is_empty()).then_some(t)
}

/// A part's words without its options, if it runs tests: not if it only lists or builds them.
fn test_words(prog: &str, rest: &[String]) -> Option<Vec<String>> {
    let rest: Vec<&str> = rest.iter().map(String::as_str).take_while(|w| !w.contains(['>', '<'])).collect();
    let shows =
        ["--version", "-V", "--help", "-h", "--collect-only", "--co", "--no-run", "--list", "--listTests", "-list"];
    let dry = matches!(prog, "make" | "just") && rest.iter().any(|w| matches!(*w, "-n" | "--dry-run" | "-q" | "-t"));
    if dry || rest.iter().any(|w| shows.contains(w)) {
        return None;
    }
    let plain: Vec<&str> = rest.iter().filter(|w| !w.starts_with('-')).copied().collect();
    let (first, second) = (plain.first().copied().unwrap_or(""), plain.get(1).copied().unwrap_or(""));
    let inner = |from: usize| {
        let words: Vec<String> = rest.iter().skip(from).map(|w| w.to_string()).collect();
        words.split_first().and_then(|(p, rest)| test_words(p, rest))
    };
    let runs = match prog {
        "pytest" | "jest" | "vitest" | "mocha" | "ctest" | "tox" | "phpunit" | "rspec" => true,
        "cargo" => matches!(first, "test" | "nextest"),
        "go" | "swift" | "dotnet" | "mvn" | "gradle" | "gradlew" | "deno" => first == "test",
        "npm" | "pnpm" | "yarn" | "bun" => first == "test" || (first == "run" && second.starts_with("test")),
        "npx" | "bunx" => return inner(0),
        "uv" | "poetry" | "pipenv" if rest.first() == Some(&"run") => return inner(1),
        "node" => rest.contains(&"--test"),
        "make" | "just" => plain.iter().any(|w| matches!(*w, "test" | "tests" | "check")),
        p if p.starts_with("python") => rest.windows(2).any(|w| w[0] == "-m" && matches!(w[1], "pytest" | "unittest")),
        _ => false,
    };
    runs.then(|| std::iter::once(prog).chain(plain).map(String::from).collect())
}

/// A few words for you from what the model was told: its first sentence, on one line.
pub fn first_words(told: &str) -> String {
    let told = ["Refused: ", "Blocked: "].iter().fold(told, |t, p| t.strip_prefix(p).unwrap_or(t));
    let one = told.lines().next().unwrap_or("");
    let one = one.split(". ").next().unwrap_or("").trim_end_matches('.');
    let cut: String = one.chars().take(200).collect();
    visible(&if cut.len() < one.len() { cut + "…" } else { cut }, false)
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
    r.complex |= substitution || cmd.trim().contains('\n');
    let text = without_heredocs(cmd);
    r.complex |= !bare(&text).is_some_and(|b| joined_simply(&b));
    for words in parts(&text) {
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
        r.complex |= runs_text(&prog)
            || unclear(&prog, &words)
            || matches!(prog.as_str(), "for" | "while" | "until" | "if" | "do" | "then" | "case" | "function");
        risky_words(&prog, rest, sub, &mut r.risky);
        r.programs.push(prog);
    }
    if r.install {
        r.refused.get_or_insert_with(|| "Package installs go through an install card, not a command".into());
    }
    if overwrites(&text) {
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
        ("git", Some("restore")) => Some("throws away changes"),
        ("git", Some("rm")) => Some("deletes files"),
        ("git", Some("checkout" | "stash")) if rest.iter().any(|w| w == "--" || w == "." || w == "-f") => {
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
        Kind::WebClick | Kind::WebType | Kind::WebRisky => target,
        Kind::Plan => "Approve this plan?".into(),
    };
    let mut risks: Vec<&str> = match f.kind {
        Kind::Run | Kind::AutoCheck | Kind::Git => r.risky.clone(),
        _ => vec![],
    };
    risks.extend((f.kind == Kind::Install).then_some("uses the internet, for this command only"));
    risks.extend(match f.class {
        Class::Secret => Some("a secret file"),
        Class::Control if f.kind == Kind::Install => Some("changes the manifest, a control file"),
        Class::Control => Some("a control file: it can make things run"),
        _ => None,
    });
    risks.extend(f.outside.then_some("outside the project"));
    let copies = (!f.copies.is_empty())
        .then(|| format!("a value from .env is in {}", visible(&crate::run::named(&f.copies), true)));
    risks.extend(copies.as_deref());
    risks.extend(match f.kind {
        Kind::WebRisky => Some("may send, buy or change something, or its name doesn't say"),
        Kind::WebOpen if f.target.starts_with("http://") => Some("not encrypted: others can read or change the page"),
        _ => None,
    });
    let risk = (!risks.is_empty()).then(|| risks.join(", "));
    let install = (f.kind == Kind::Install).then(|| crate::install::built(&f.target)).flatten().map(|p| {
        let packages = p.packages.iter().map(|k| InstallPackage { name: k.name.clone(), version: k.version.clone() });
        let files = crate::install::manifests(&p.tool).iter().map(|m| m.to_string()).collect();
        InstallShown { packages: packages.collect(), files, tool: p.tool }
    });
    Shows {
        what,
        detail: detail.map(|d| visible(d, false)),
        risk,
        always: ask.always,
        site: ask.site.then(|| f.place.clone()),
        install,
    }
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
        Kind::Plan => "plan",
        Kind::List | Kind::Read if f.class == Class::Secret => "secret",
        Kind::List | Kind::Read => "read",
        _ => "web",
    }
}

/// `>` that replaces a file, not `>>` appending, `2>&1`, or `>` inside quotes. When the quotes
/// can't be told, any `>` counts.
fn overwrites(cmd: &str) -> bool {
    let text = bare(cmd).unwrap_or_else(|| cmd.into());
    let rest = text.replace(">>", "").replace(">&", "").replace(">(", "");
    rest.split('>').skip(1).any(|after| !after.trim_start().starts_with("/dev/null"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_are_read_past_settings_and_wrappers() {
        let r = read_command("FOO=1 env BAR=2 time make test && cd src; /usr/bin/python3 -m pytest");
        assert_eq!(r.programs, vec!["make", "cd", "python3"]);
        assert!(!r.complex, "`&&` and `;` join parts that are each read");
        let r = read_command("cargo test --all");
        assert_eq!(
            (r.programs, r.complex, r.risky.is_empty(), r.refused),
            (vec!["cargo".to_string()], false, true, None)
        );
    }

    #[test]
    fn pipes_and_background_programs_are_too_complex_to_read() {
        for cmd in ["ls | python3", "ls | xargs rm", "sleep 1 & echo y", "ls |& cat", "sleep 9 &"] {
            assert!(read_command(cmd).complex, "{cmd}");
        }
        assert!(!read_command("make test 2>&1").complex);
    }

    /// 23 Dec: all 9 commands of a small project were red, down to `cd x && python3 -m unittest`.
    #[test]
    fn everyday_commands_are_not_red() {
        for cmd in [
            "cd spendwise && python3 -m unittest test_spendwise -v",
            "cd spendwise && python3 -m unittest -v 2>&1 | tail -25",
            "cd a && sed -i '' 's/line 4/line 5/' t.py && python3 t.py",
            "grep -n \"a\\|b\" x.py | head; tail -5 y.py",
            "make test || echo failed",
            "test -f a.py && [ -d src ] && ./run.sh",
            "npm test 2>&1 | grep -v 'a & b' | sort | uniq -c",
            "echo \"say \\\"hi\\\" => $HOME\"",
        ] {
            let r = read_command(cmd);
            assert!(r.risky.is_empty() && !r.complex && r.refused.is_none(), "{cmd}: {:?} {:?}", r.risky, r.refused);
        }
    }

    #[test]
    fn attack_d_a_chain_hides_nothing() {
        for (cmd, word) in [
            ("cd a && rm -rf src", "deletes files"),
            ("make test; git reset --hard", "git reset"),
            ("cat a | head && echo x > b", "overwrites a file with >"),
            (r#"echo "a\"" && rm -rf src #""#, "deletes files"),
            (r#"echo "\\" && rm -rf src #""#, "deletes files"),
            ("X=rm; $X -rf src", "too complex to read"),
            ("cd a && \"$X\" -rf src", "too complex to read"),
            ("ls && /bin/r? -rf src", "too complex to read"),
            ("ls && timeout 5 rm -rf src", "too complex to read"),
            ("ls && env -u A rm -rf src", "too complex to read"),
            ("ls && trap 'rm -rf src' EXIT", "too complex to read"),
            (r"echo $'\'' && rm -rf src #'", "too complex to read"),
            ("echo 'a && rm -rf src", "too complex to read"),
            ("f() { rm -rf src; } && f", "too complex to read"),
        ] {
            let r = read_command(cmd);
            assert!(r.risky.contains(&word), "{cmd}: {:?}", r.risky);
        }
    }

    /// 23 Dec: two harmless edits were refused for Python's `open(`, and called an overwrite with `>`.
    #[test]
    fn a_heredocs_text_is_not_read_as_commands() {
        for cmd in [
            "cd a && python3 - <<'EOF'\nopen('a.py','w').write('x')\nsudo = 1\nEOF\ngrep -n x a.py",
            "cat >> t.py <<EOF\nopen(out)\n<b>x</b>\nEOF",
            "cat <<<hi; python3 - <<'EOF'\nopen('a')\nEOF",
            "cat <<-\"END\" | head\n\tit's; open x\n\tEND",
        ] {
            let r = read_command(cmd);
            assert_eq!((r.refused, r.risky), (None, vec!["too complex to read"]), "still red, as a script: {cmd}");
        }
    }

    #[test]
    fn attack_d_a_heredoc_hides_no_command() {
        for cmd in [
            "cat <<'EOF'\nx\nEOF\nsudo ls",
            "bash <<'EOF'\nsudo ls\nEOF",
            "cat <<'EOF' | sh\nsudo ls\nEOF",
            "cat > a.sh <<'EOF'\nsudo ls\nEOF\nsh a.sh",
            "cat <<EOF\n$(sudo ls)\nEOF",
            "true # <<EOF\nsudo ls\nEOF",
            "# <<EOF\nsudo ls\nEOF",
            "echo '<<EOF'\nsudo ls\nEOF",
            "echo \"<<EOF\"\nsudo ls\nEOF",
            "echo \\<<EOF\nsudo ls\nEOF",
            "cat <<<EOF\nsudo ls\nEOF",
            "echo $((1<<EOF))\nsudo ls\nEOF",
            "cat <<EOF\nsudo ls",
            "cat <<E'O'F\nsudo ls\nE",
            "echo 'a\n<<EOF\n'\nsudo ls\nEOF",
        ] {
            assert!(read_command(cmd).refused.is_some(), "{cmd}");
        }
    }

    #[test]
    fn tests_are_known_by_their_runner() {
        for cmd in [
            "cd spendwise && python3 -m unittest test_spendwise -v 2>&1 | tail -25",
            "sed -i '' 's/a/b/' t.py && python3 -m pytest -q",
            "ls; npm run test:unit",
            "uv run pytest tests | cat",
            "npx jest && cargo test --quiet",
            "CI=1 make test > out.txt",
            "PYTHONPATH=src pytest",
            "python3 - <<'EOF'\nopen('a')\nEOF\npython3 -m unittest | tail -20",
        ] {
            let t = tests(cmd).expect(cmd);
            assert!(t.known && t.last, "{cmd}: {t:?}");
        }
        for cmd in ["python3 app.py", "echo 'make test'", "ls # ; make test", "grep pytest a.py", "npm install", ""] {
            assert_eq!(tests(cmd), None, "{cmd}");
        }
        for cmd in
            ["pytest --version", "pytest --collect-only", "cargo test --no-run", "make -n test", "npx jest --help"]
        {
            assert_eq!(tests(cmd), None, "runs none: {cmd}");
        }
        let t = tests("pytest -q tests/a.py | tail").unwrap();
        assert!(t.piped && t.runs == [["pytest", "tests/a.py"]]);
        assert!(!tests("pytest").unwrap().piped && !tests("pytest && ls").unwrap().last);
    }

    #[test]
    fn attack_k_an_exit_code_that_isnt_the_tests_own_is_not_known() {
        for cmd in [
            "pytest || true",
            "pytest; echo done",
            "pytest\necho done",
            "pytest | head",
            "pytest | grep -c passed",
            "ls | head && pytest | tail",
            "pytest &",
            "exit 0; pytest",
            "trap 'exit 0' EXIT; pytest",
            "! pytest && pytest",
            "(pytest)",
            "true || pytest",
            "PATH=. pytest",
            "set +e; pytest",
        ] {
            let t = tests(cmd).expect(cmd);
            assert!(!t.known && !t.piped, "{cmd}: {t:?}");
        }
    }

    #[test]
    fn your_few_words_are_the_first_sentence() {
        let told = "Refused: open can't work here: commands can't open apps, files or web pages. For an HTML file, tell the person";
        assert_eq!(first_words(told), "open can't work here: commands can't open apps, files or web pages");
        assert_eq!(first_words("Blocked: no a.py\u{202e}\nmore"), "no a.py<U+202E>");
        assert!(first_words(&"x".repeat(999)).chars().count() == 201);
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
            ("git restore src/x.rs", "throws away changes"),
            ("git rm x", "deletes files"),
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

    #[test]
    fn every_tool_is_sent_with_its_inputs_and_only_the_shown_ones() {
        let all = offered(Mode::Manual, true, false);
        let sent = schemas(&all);
        assert_eq!(sent.len(), 9);
        let install = &schemas(&["propose_install"])[0]["function"]["parameters"]["properties"];
        assert_eq!(install["packages"]["type"], "array");
        let edit = sent.iter().find(|t| t["function"]["name"] == "edit_file").unwrap();
        assert_eq!(edit["function"]["parameters"]["required"], json!(["path", "old", "new"]));
        let read = &schemas(&["read_file"])[0]["function"]["parameters"];
        assert_eq!(
            (read["required"].clone(), read["properties"]["from"]["type"].clone()),
            (json!(["path"]), json!("integer"))
        );
        assert!(offered(Mode::AcceptEdits, false, false).is_empty(), "Recents chats get none");
    }

    #[test]
    fn a_call_is_read_strictly() {
        let shown = offered(Mode::Manual, true, false);
        let ok = parse("read_file", r#"{"path": "a.rs", "from": 3}"#, &shown).unwrap();
        assert_eq!(ok, Call::Read { path: "a.rs".into(), from: 3, lines: None });
        for (args, why) in [
            ("[1]", "an object"),
            ("{", "aren't JSON"),
            (r#"{"path": 3}"#, "needs path as text"),
            (r#"{"path": "a", "from": 0}"#, "above 0"),
            (r#"{"path": "a", "from": -2}"#, "above 0"),
            (r#"{"path": "a", "sudo": true}"#, "no input sudo"),
        ] {
            let e = parse("read_file", args, &shown).unwrap_err();
            assert!(e.contains(why), "{args}: {e}");
        }
        assert!(parse("list_files", "", &shown).unwrap_err().contains("needs path"), "no inputs at all");
        let all = parse("search_files", r#"{"text": "a"}"#, &shown).unwrap();
        assert_eq!(all, Call::Search { text: "a".into(), path: "".into(), files: "".into() }, "the whole project");
        assert!(parse("search_files", r#"{"text": "a", "path": 1}"#, &shown).is_err());
        assert!(parse("submit_plan", r#"{"plan": "x"}"#, &shown).unwrap_err().contains("no tool"));
    }

    #[test]
    fn a_plans_numbered_and_bulleted_lines_become_its_tasks() {
        let plan = "Plan:\n1. Read cart.py\n 2) Fix it\n- Test\n* Ship\n• Tell\n2024 was a year\n3.\nnotes";
        let texts: Vec<String> =
            plan_tasks(plan).as_array().unwrap().iter().map(|t| t["text"].as_str().unwrap().to_string()).collect();
        assert_eq!(texts, ["Read cart.py", "Fix it", "Test", "Ship", "Tell"]);
        let long = format!("1. {}", "x".repeat(300));
        assert_eq!(plan_tasks(&long)[0]["text"].as_str().unwrap().len(), 200);
        let many: String = (1..=40).map(|i| format!("{i}. step\n")).collect();
        assert_eq!(plan_tasks(&many).as_array().unwrap().len(), 30);
        assert_eq!(plan_tasks(&many)[0]["done"], false);
    }

    #[test]
    fn the_task_list_is_short_and_plain() {
        let shown = offered(Mode::Plan, true, false);
        let ok = parse("update_tasks", r#"{"tasks": [{"text": "Read", "done": true}]}"#, &shown).unwrap();
        assert_eq!(ok, Call::Tasks { tasks: json!([{"text": "Read", "done": true}]) });
        let many = json!({"tasks": vec![json!({"text": "x", "done": false}); 31]}).to_string();
        let long = json!({"tasks": [{"text": "x".repeat(201), "done": false}]}).to_string();
        let odd = json!({"tasks": [{"text": "x"}]}).to_string();
        for args in [many, long, odd] {
            assert!(parse("update_tasks", &args, &shown).is_err(), "{args}");
        }
    }

    #[test]
    fn attack_h_web_tools_show_only_while_browser_is_on_and_plan_mode_only_reads() {
        let web = |mode, project, browser| -> Vec<&str> {
            offered(mode, project, browser).into_iter().filter(|n| n.starts_with("web_")).collect()
        };
        assert!(web(Mode::Manual, true, false).is_empty());
        assert_eq!(web(Mode::AcceptEdits, true, true).len(), 8);
        assert_eq!(web(Mode::Plan, true, true), ["web_open", "web_find", "web_read", "web_links", "web_close"]);
        assert_eq!(offered(Mode::Manual, false, true).len(), 8, "Recents gets the web's tools and no others");
        let shown = offered(Mode::Plan, true, true);
        assert!(parse("web_click", r#"{"tab": 2, "at": "e1"}"#, &shown).is_err());
        let read = parse("web_read", r#"{"tab": 2, "from": 6001}"#, &shown).unwrap();
        assert_eq!(read, Call::Web(Web::Read { tab: 2, from: 6000 }));
        assert!(parse("web_read", r#"{"tab": "2"}"#, &shown).is_err());
        for start in [r#"{"tab": 2, "from": 0}"#, r#"{"tab": 2, "from": 1}"#, r#"{"tab": 2}"#] {
            let read = parse("web_read", start, &shown).unwrap();
            assert_eq!(read, Call::Web(Web::Read { tab: 2, from: 0 }), "models start at 0 or 1: {start}");
        }
        assert!(parse("web_read", r#"{"tab": 2, "from": -1}"#, &shown).is_err());
        assert!(schemas(&shown).iter().any(|s| s["function"]["parameters"]["properties"]["tab"]["type"] == "integer"));
    }
}
