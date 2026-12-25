//! Reads a shell command before it runs.

/// Programs that only read what's piped to them, so a pipe into one is still easy to follow.
const READERS: &[&str] =
    &["cat", "cut", "egrep", "fgrep", "grep", "head", "jq", "nl", "sort", "tail", "tr", "uniq", "wc"];

/// Words before a program that run it: `env FOO=1 npm test`, `time make`.
const WRAPPERS: &[&str] = &["env", "time", "nice", "nohup", "command", "exec", "xargs", "timeout"];

/// Splits on the places a new program starts: `;`, `&`, `|`, new lines. Quotes are respected.
pub fn parts(cmd: &str) -> Vec<Vec<String>> {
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
pub fn bare(cmd: &str) -> Option<String> {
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
pub fn joined_simply(bare: &str) -> bool {
    let one = bare.replace("&&", ";").replace("||", ";").replace(">&", "").replace("&>", "");
    let reader = |p: &str| p.split([' ', '\t', ';']).find(|w| !w.is_empty()).is_some_and(|w| READERS.contains(&w));
    !one.contains('&') && one.split('|').skip(1).all(reader)
}

/// The program a part starts, past `FOO=1` settings and wrappers, without its folder.
pub fn program(words: &[String]) -> Option<(String, &[String])> {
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
pub fn subcommand<'a>(prog: &str, rest: &'a [String]) -> Option<&'a str> {
    let takes_value = |w: &str| prog == "git" && matches!(w, "-C" | "-c" | "--git-dir" | "--work-tree" | "--namespace");
    let mut i = 0;
    while i < rest.len() && rest[i].starts_with('-') {
        i += if takes_value(&rest[i]) { 2 } else { 1 };
    }
    rest.get(i).map(String::as_str)
}

/// Whether a command is plain enough to be shown without a warning.
pub fn simple(cmd: &str) -> bool {
    bare(cmd).is_some_and(|b| joined_simply(&b))
}
