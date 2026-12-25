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

/// Why a command can't run here, if it can't: the first program it starts that can't work.
pub fn refused(cmd: &str) -> Option<&'static str> {
    for words in parts(cmd) {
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
