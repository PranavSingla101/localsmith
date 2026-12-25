//! Reads a shell command before it runs, to refuse programs that can't work here.

/// Programs that can't work in the sandbox, so they're refused with a clear message.
const CANT: &[(&str, &str)] = &[
    ("sudo", "sudo can't work here: commands never get more rights"),
    ("su", "su can't work here: commands never get more rights"),
    ("ssh", "ssh can't work here: commands have no network"),
    ("scp", "scp can't work here: commands have no network"),
    ("open", "open can't work here: commands can't open apps or files"),
    ("osascript", "osascript can't work here: commands can't control other apps"),
    ("security", "security can't work here: commands can't use the Keychain"),
    ("launchctl", "launchctl can't work here: commands can't start services"),
    ("diskutil", "diskutil can't work here: commands can't change disks"),
];

/// Words before a program that run it: `env FOO=1 npm test`, `time make`.
const WRAPPERS: &[&str] = &["env", "time", "nice", "nohup", "command", "exec", "xargs", "timeout"];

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

/// Why a command can't run here, if it can't: the first program it starts that can't work.
pub fn refused(cmd: &str) -> Option<&'static str> {
    for words in parts(&without_heredocs(cmd)) {
        let Some((prog, _)) = program(&words) else { continue };
        if let Some((_, why)) = CANT.iter().find(|(p, _)| *p == prog) {
            return Some(why);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_that_cant_work_are_refused() {
        assert!(refused("sudo ls").unwrap().starts_with("sudo"));
        assert!(refused("ls && open a.html").is_some());
        assert!(refused("time env A=1 ssh host").is_some());
        assert_eq!(refused("echo 'sudo ls'"), None);
        assert_eq!(refused("cargo test 2>&1 | tail -5"), None);
    }
}
