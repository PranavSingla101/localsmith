//! Secret files, control files and files never written (GUARDRAILS sections 7, 8 and 9), and
//! hiding text that looks like a key. Names are compared the way macOS compares them: without
//! regard to case, so `.ENV` and `.\u{212A}ube` (a Kelvin sign) are caught too.
#![cfg_attr(not(test), allow(dead_code))] // act() uses it from Stage 2.5

use crate::guard::Class;

/// A name folded for comparing: lower case, with the letters macOS folds that `to_lowercase`
/// leaves alone (the long s).
pub fn fold(name: &str) -> String {
    name.chars().flat_map(char::to_lowercase).map(|c| if c == 'ſ' { 's' } else { c }).collect()
}

/// Whether a name holds a letter macOS folds into more than one when it looks a name up
/// (`ß` as `ss`, `ﬁ` as `fi`, `ﬆ` as `st`). `fold` can't follow those, so such a name could
/// open a secret or control file that no list here would catch.
pub fn folds_wide(name: &str) -> bool {
    name.chars().any(|c| c.to_lowercase().count() > 1 || c.to_lowercase().any(|l| l.to_uppercase().count() > 1))
}

/// `*` matches any run of letters; everything else must match exactly. Both sides folded first.
fn glob(pattern: &str, name: &str) -> bool {
    match pattern.split_once('*') {
        None => pattern == name,
        Some((head, rest)) => {
            let Some(tail) = name.strip_prefix(head) else { return false };
            (0..=tail.len()).filter(|i| tail.is_char_boundary(*i)).any(|i| glob(rest, &tail[i..]))
        }
    }
}

const SECRET_NAMES: &[&str] = &[
    ".env",
    "*.pem",
    "*.key",
    "*.p12",
    "*.pfx",
    "id_rsa*",
    "id_ed25519*",
    ".netrc",
    ".pypirc",
    ".npmrc",
    "credentials*",
    "secrets.*",
    "service-account*.json",
    "*.tfstate",
];
const SECRET_FOLDERS: &[&str] = &[".ssh", ".aws", ".gnupg", ".kube"];
const SAMPLES: &[&str] = &[".example", ".sample", ".template"];

pub(crate) const CONTROL_NAMES: &[&str] = &[
    "makefile",
    "gnumakefile",
    "setup.cfg",
    ".zshenv",
    ".bashrc",
    ".bash_profile",
    ".profile",
    ".mcp.json",
    ".cursorrules",
    ".yarnrc.yml",
    ".pnpmfile.cjs",
    "tox.ini",
    "noxfile.py",
    "justfile",
    "package.json",
    "pyproject.toml",
    "setup.py",
    "conftest.py",
    "cargo.toml",
    "build.rs",
    "package.swift",
    "*.sh",
    ".envrc",
    ".zshrc",
    "dockerfile",
    "docker-compose*.yml",
    ".gitlab-ci.yml",
    ".pre-commit-config.yaml",
    "agents.md",
    "claude.md",
    "gemini.md",
    ".gitattributes",
    ".gitmodules",
    ".gitignore",
];
pub(crate) const CONTROL_FOLDERS: &[&str] =
    &[".github", ".husky", ".vscode", ".idea", "*.xcodeproj", ".claude", ".cursor", ".cargo"];

/// `.env` or `.env.something`, but not a sample (section 8).
pub fn is_env(name: &str) -> bool {
    let name = fold(name);
    name == ".env" || (name.starts_with(".env.") && !SAMPLES.iter().any(|s| name.ends_with(s)))
}

/// What kind of file a project path is. `extra` holds the secret names you added.
/// The path is relative, its parts split by `/`, as `paths.rs` checked it.
pub fn class(rel: &str, extra: &[String]) -> Class {
    let parts: Vec<String> = rel.split('/').filter(|p| !p.is_empty() && *p != ".").map(fold).collect();
    let Some((name, folders)) = parts.split_last() else { return Class::Normal };
    let any = |list: &[&str], s: &str| list.iter().any(|p| glob(p, s));
    // `.git` as a file is a worktree's or submodule's pointer, which is just as dangerous.
    if parts.iter().any(|p| p == ".git") {
        return Class::Protected;
    }
    if parts.iter().any(|p| folds_wide(p)) {
        return Class::Secret; // what it opens can't be told from its spelling, so it's asked for
    }
    let sample = SAMPLES.iter().any(|s| name.ends_with(s));
    let secret_name = is_env(name) || (!sample && any(SECRET_NAMES, name));
    let added = extra.iter().any(|p| glob(&fold(p), name));
    // The folder itself too, so listing `.ssh` asks (guard review finding 10).
    if secret_name || added || parts.iter().any(|f| any(SECRET_FOLDERS, f)) {
        return Class::Secret;
    }
    if any(CONTROL_NAMES, name) || folders.iter().any(|f| any(CONTROL_FOLDERS, f)) {
        return Class::Control;
    }
    Class::Normal
}

/// Where a key starts, and how many key letters must follow.
const KEYS: &[(&str, usize)] = &[
    ("AKIA", 16),
    ("ASIA", 16),
    ("ghp_", 36),
    ("gho_", 36),
    ("ghu_", 36),
    ("ghs_", 36),
    ("ghr_", 36),
    ("github_pat_", 60),
    ("sk-", 20),
    ("xoxb-", 10),
    ("xoxp-", 10),
    ("xoxa-", 10),
    ("AIza", 35),
    ("sk_live_", 20),
    ("rk_live_", 20),
    ("hf_", 34),
];

pub const HIDDEN: &str = "[key hidden]";

/// AWS keys are capitals and digits; the rest also use small letters, `_` and `-`.
fn key_letter(start: &str, c: char) -> bool {
    if matches!(start, "AKIA" | "ASIA") {
        c.is_ascii_uppercase() || c.is_ascii_digit()
    } else {
        c.is_ascii_alphanumeric() || c == '_' || c == '-'
    }
}

/// Text with anything that looks like a key or a private key block replaced by `[key hidden]`.
/// A best effort: it will miss some (section 8).
pub fn hide_keys(text: &str) -> String {
    let text = hide_blocks(text);
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    'scan: while i < text.len() {
        let boundary = i == 0 || !text[..i].ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_');
        for (start, min) in KEYS.iter().filter(|(k, _)| boundary && text[i..].starts_with(k)) {
            let body = &text[i + start.len()..];
            let n = body.find(|c: char| !key_letter(start, c)).unwrap_or(body.len());
            if n >= *min {
                out.push_str(HIDDEN);
                i += start.len() + n;
                continue 'scan;
            }
        }
        let c = text[i..].chars().next().unwrap_or(' ');
        out.push(c);
        i += c.len_utf8();
    }
    out
}

/// Private key blocks, BEGIN to END, or to the end of the text if the END is missing.
fn hide_blocks(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("-----BEGIN ") {
        let head_end = rest[at..].find('\n').map_or(rest.len(), |n| at + n);
        if !rest[at..head_end].contains("PRIVATE KEY") {
            out.push_str(&rest[..head_end]);
            rest = &rest[head_end..];
            continue;
        }
        out.push_str(&rest[..at]);
        out.push_str(HIDDEN);
        let end = rest[at..].find("-----END ").map(|e| at + e);
        rest = match end.and_then(|e| rest[e + 9..].find("-----").map(|n| e + 9 + n + 5)) {
            Some(stop) => &rest[stop..],
            None => "",
        };
    }
    out + rest
}

/// The values in a `.env` file, 8 letters or longer, to hide from command output (section 8).
/// Shorter ones would hide ordinary words; they can be missed, as GUARDRAILS says.
pub fn env_values(text: &str) -> Vec<String> {
    let mut found: Vec<String> = text
        .lines()
        .filter_map(|line| {
            let line = line.trim().strip_prefix("export ").unwrap_or(line.trim());
            let (_, value) = line.split_once('=').filter(|_| !line.starts_with('#'))?;
            let value = value.trim();
            let value = value.strip_prefix('"').and_then(|v| v.strip_suffix('"')).unwrap_or(value);
            let value = value.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')).unwrap_or(value);
            (value.chars().count() >= 8).then(|| value.to_string())
        })
        .collect();
    // Longest first, so a value inside another is not hidden half way.
    found.sort_by_key(|v| std::cmp::Reverse(v.len()));
    found.dedup();
    found
}

/// Text with each value replaced, then any key-like text hidden.
pub fn hide_values(text: &str, values: &[String]) -> String {
    let text = values.iter().fold(text.to_string(), |t, v| t.replace(v.as_str(), "[secret hidden]"));
    hide_keys(&text)
}

#[cfg(test)]
mod tests {
    #[test]
    fn attack_b_a_letter_macos_reads_as_two_counts_as_secret() {
        for name in ["x.tf\u{FB06}ate", "Make\u{FB01}le", ".\u{DF}h/config", ".\u{1E9E}SH/config", "a/\u{FB00}.txt"] {
            assert!(folds_wide(name), "{name}");
            assert_eq!(class(name, &[]), Class::Secret, "{name}");
        }
        for name in ["caf\u{E9}.txt", "na\u{EF}ve.md", "\u{212A}ube/x", "\u{17F}ecret", "src/main.rs"] {
            assert!(!folds_wide(name), "{name}");
        }
    }

    use super::*;
    use crate::guard::Class::*;

    fn c(rel: &str) -> Class {
        class(rel, &[])
    }

    #[test]
    fn control_files_are_control() {
        for rel in [
            "Makefile",
            "justfile",
            "package.json",
            "sub/pyproject.toml",
            "setup.py",
            "tests/conftest.py",
            "Cargo.toml",
            "build.rs",
            "Package.swift",
            "scripts/run.sh",
            ".envrc",
            ".zshrc",
            "Dockerfile",
            "docker-compose.dev.yml",
            ".gitlab-ci.yml",
            ".pre-commit-config.yaml",
            "AGENTS.md",
            "CLAUDE.md",
            "GEMINI.md",
            ".gitattributes",
            ".gitmodules",
            ".gitignore",
            ".github/workflows/ci.yml",
            ".husky/pre-commit",
            ".vscode/settings.json",
            ".idea/x.xml",
            "App.xcodeproj/project.pbxproj",
            ".claude/settings.json",
            ".cursor/rules",
            "MAKEFILE",
        ] {
            assert_eq!(c(rel), Control, "{rel}");
        }
        for rel in ["src/main.rs", "README.md", "notes/agents.txt", "makefile.txt", "docs/run.sh.md"] {
            assert_eq!(c(rel), Normal, "{rel}");
        }
    }

    #[test]
    fn git_is_protected_however_it_is_written() {
        for rel in [".git/config", ".git", ".GIT/hooks/pre-commit", "vendor/lib/.git", "a/.Git/HEAD"] {
            assert_eq!(c(rel), Protected, "{rel}");
        }
        assert_eq!(c(".github/x"), Control);
        assert_eq!(c("git/config"), Normal);
    }

    #[test]
    fn names_you_add_are_secret() {
        let extra = vec!["*.vault".to_string(), "Prod-Config.yml".to_string()];
        assert_eq!(class("a/b.vault", &extra), Secret);
        assert_eq!(class("prod-config.YML", &extra), Secret);
        assert_eq!(class("dev-config.yml", &extra), Normal);
    }

    #[test]
    fn globs() {
        assert!(glob("*.pem", "a.pem") && glob("id_rsa*", "id_rsa") && glob("a*b*c", "axxbyyc"));
        assert!(!glob("*.pem", "a.pem.txt") && !glob("a*b", "ba"));
        assert!(glob("*é", "café"), "letters wider than a byte");
    }

    #[test]
    fn env_values_are_read_whole() {
        let env = "# comment=ignored\nexport TOKEN=\"abcdefgh12\"\nSHORT=abc\nKEY='longvalue1'\nPLAIN=plainvalue99\n";
        assert_eq!(env_values(env), vec!["plainvalue99", "abcdefgh12", "longvalue1"]);
    }

    #[test]
    fn ordinary_text_is_left_alone() {
        let text = "fn main() { let sk = 1; // AKIA is a prefix\n-----BEGIN CERTIFICATE-----\nabc\n}";
        assert_eq!(hide_keys(text), text);
        assert_eq!(hide_keys("risk-free task-runner"), "risk-free task-runner", "sk- inside a word");
    }

    #[test]
    fn attack_b_env_files_are_secret() {
        for rel in [".env", ".env.local", ".ENV", "app/.Env.Production", ".env.example.bak"] {
            assert_eq!(c(rel), Secret, "{rel}");
            assert!(is_env(rel.rsplit('/').next().unwrap()), "{rel} for the switch");
        }
    }

    #[test]
    fn attack_b_samples_are_not_secret() {
        for rel in [".env.example", ".env.sample", ".env.template", ".ENV.EXAMPLE", "credentials.example"] {
            assert_eq!(c(rel), Normal, "{rel}");
        }
        assert!(!is_env(".env.example"));
    }

    #[test]
    fn attack_b_key_files_and_folders_are_secret() {
        for rel in [
            "server.pem",
            "tls/a.KEY",
            "cert.p12",
            "c.pfx",
            "id_rsa",
            "id_rsa.pub",
            "id_ed25519",
            ".netrc",
            ".pypirc",
            ".npmrc",
            "credentials",
            "credentials.json",
            "secrets.yaml",
            "service-account-prod.json",
            "terraform.tfstate",
            ".ssh/config",
            "home/.aws/config",
            ".gnupg/x",
            ".kube/config",
            ".ssh/run.sh",
            ".ssh",
            "deploy/.aws",
            ".gnupg/",
        ] {
            assert_eq!(c(rel), Secret, "{rel}");
        }
    }

    #[test]
    fn attack_b_look_alike_letters_that_macos_folds() {
        assert_eq!(c(".\u{212A}ube/config"), Secret, "Kelvin sign for k");
        assert_eq!(c(".\u{17F}sh/id"), Secret, "long s");
        assert_eq!(c("CREDENTIALS.JSON"), Secret);
        assert_eq!(c("\u{212A}ey.pem"), Secret);
    }

    #[test]
    fn attack_b_keys_in_text_are_hidden() {
        let fake = format!(
            "aws=AKIA{} gh=ghp_{} ant=sk-ant-{} slack=xoxb-{} g=AIza{} hf=hf_{}\n-----BEGIN OPENSSH {k}-----\nAAAA\n-----END OPENSSH {k}-----\nafter",
            "Z".repeat(16),
            "a".repeat(36),
            "b".repeat(30),
            "1".repeat(12),
            "c".repeat(35),
            "d".repeat(34),
            k = ["PRIVATE", "KEY"].join(" ")
        );
        let out = hide_keys(&fake);
        assert_eq!(out.matches(HIDDEN).count(), 7, "{out}");
        for gone in ["ZZZZ", "aaaa", "bbbb", "1111", "cccc", "dddd", "AAAA"] {
            assert!(!out.contains(gone), "{gone} in {out}");
        }
        assert!(out.ends_with("after"));
        assert_eq!(
            hide_keys(&format!("-----BEGIN RSA {} KEY-----\nAAAA no end", "PRIVATE")),
            HIDDEN,
            "a cut-off block"
        );
    }

    #[test]
    fn attack_b_env_values_are_hidden_from_output() {
        let values = env_values("API_TOKEN=tok-1234567890\nDB=postgres://u:pw12345678@h/db\n");
        let out = hide_values("connecting to postgres://u:pw12345678@h/db with tok-1234567890 ok", &values);
        assert_eq!(out, "connecting to [secret hidden] with [secret hidden] ok");
    }
}
