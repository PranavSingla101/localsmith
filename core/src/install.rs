//! Ready-to-run installs (GUARDRAILS section 10, Backend 1 section 12). The model names a
//! tool, packages and exact versions; the command is built here from a fixed pattern, with the
//! official registry named and scripts off. Nothing the model writes becomes a flag, address,
//! git link or registry: names and versions must match strict patterns. Before Run, a project
//! whose files name another registry is refused, and so is a uv project with `dynamic`.

use serde_json::Value;
use std::path::Path;

/// The six tools a card can run (F25). Homebrew and system-wide installs get Copy instead.
pub const TOOLS: [&str; 6] = ["npm", "pnpm", "bun", "uv", "pip", "cargo"];

/// At most this many packages on one card.
const MOST: usize = 10;

const NPM: &str = "https://registry.npmjs.org/";
const PYPI: &str = "https://pypi.org/simple";
const PYTHON: &str = "/opt/homebrew/bin/python3";
const NPM_FLAGS: &str = "--save-exact --ignore-scripts --no-audit --no-fund --no-update-notifier --fetch-retries=0 \
--userconfig=\"$HOME/npm-user\" --globalconfig=\"$HOME/npm-global\"";

/// One package at one exact version.
#[derive(Debug, Clone, PartialEq)]
pub struct Package {
    pub name: String,
    pub version: String,
}

/// What the model proposed, checked.
#[derive(Debug, Clone, PartialEq)]
pub struct Proposal {
    pub tool: String,
    pub packages: Vec<Package>,
}

/// Reads `propose_install`'s inputs. Anything outside the patterns is refused, never cleaned up.
pub fn proposal(tool: &str, packages: &Value) -> Result<Proposal, String> {
    if !TOOLS.contains(&tool) {
        return Err(format!("Installs use one of {}; {tool:?} isn't one", TOOLS.join(", ")));
    }
    let list = packages.as_array().filter(|l| !l.is_empty() && l.len() <= MOST);
    let list = list.ok_or(format!("packages must be a list of 1 to {MOST} {{\"name\", \"version\"}}"))?;
    let mut out: Vec<Package> = vec![];
    for p in list {
        let (Some(name), Some(version)) = (p["name"].as_str(), p["version"].as_str()) else {
            return Err("each package needs a name and an exact version, as text".into());
        };
        if !name_ok(tool, name) {
            return Err(format!("{name:?} isn't a plain {tool} package name"));
        }
        if !version_ok(version) {
            return Err(format!("{version:?} isn't an exact version such as 1.2.3"));
        }
        if out.iter().any(|o| o.name.eq_ignore_ascii_case(name)) {
            return Err(format!("{name} is listed twice"));
        }
        out.push(Package { name: name.into(), version: version.into() });
    }
    Ok(Proposal { tool: tool.into(), packages: out })
}

fn plain(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')
}

/// npm's rules (lower case, an optional `@scope/`), PyPI's and crates.io's. None may start with
/// `-` or `.`, so none can be read as a flag or a path.
fn name_ok(tool: &str, name: &str) -> bool {
    let simple = |n: &str, lower: bool| {
        n.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
            && n.chars().all(plain)
            && (!lower || !n.chars().any(|c| c.is_ascii_uppercase()))
    };
    match tool {
        "npm" | "pnpm" | "bun" => {
            let bare = match name.strip_prefix('@').map(|n| n.split_once('/')) {
                Some(Some((scope, rest))) if simple(scope, true) => rest,
                Some(_) => return false,
                None => name,
            };
            name.len() <= 214 && simple(bare, true)
        }
        "cargo" => {
            name.len() <= 64
                && name.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
                && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        }
        _ => name.len() <= 100 && simple(name, false) && name.chars().last().is_some_and(|c| c.is_ascii_alphanumeric()),
    }
}

/// An exact version: starts with a digit; digits, letters, `.`, `+` and `-` only. No ranges.
fn version_ok(v: &str) -> bool {
    v.len() <= 64
        && v.starts_with(|c: char| c.is_ascii_digit())
        && v.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '+' | '-'))
}

/// The command, exactly as the card shows it and the sandbox runs it.
pub fn command(p: &Proposal) -> String {
    let specs =
        |sep: &str| p.packages.iter().map(|k| format!("'{}{sep}{}'", k.name, k.version)).collect::<Vec<_>>().join(" ");
    match p.tool.as_str() {
        "npm" => format!("npm install {NPM_FLAGS} --registry={NPM} --cache=\"$TMPDIR/npm\" {}", specs("@")),
        "pnpm" => format!(
            "pnpm add --save-exact --ignore-scripts --config.registry={NPM} --store-dir=\"$TMPDIR/pnpm\" {}",
            specs("@")
        ),
        "bun" => {
            format!("bun add --exact --ignore-scripts --registry={NPM} --cache-dir=\"$TMPDIR/bun\" {}", specs("@"))
        }
        "uv" => format!(
            "uv --no-config --no-python-downloads --cache-dir \"$TMPDIR/uv\" add --python {PYTHON} --no-build \
             --no-install-project --link-mode copy --default-index {PYPI} {}",
            specs("==")
        ),
        "pip" => format!(
            "{PYTHON} -m venv --without-pip .venv && {PYTHON} -m pip --python .venv/bin/python install --isolated \
             --no-input --disable-pip-version-check --no-cache-dir --retries 0 --timeout 15 --only-binary :all: \
             --index-url {PYPI} {}",
            specs("==")
        ),
        _ => format!(
            "CARGO_HOME=\"$TMPDIR/cargo\" cargo add {} && CARGO_HOME=\"$TMPDIR/cargo\" cargo fetch",
            specs("@=")
        ),
    }
}

/// Whether `cmd` is exactly a command this file built: the one check `run.rs` makes before
/// opening the network, so nothing else ever runs with it.
pub fn built(cmd: &str) -> Option<Proposal> {
    let quoted: Vec<&str> = cmd.split('\'').skip(1).step_by(2).collect();
    TOOLS.iter().find_map(|tool| {
        let one = |q: &&str| {
            let (name, version) = match *tool {
                "uv" | "pip" => q.split_once("==")?,
                "cargo" => q.split_once("@=")?,
                _ => q.rsplit_once('@').filter(|(n, _)| !n.is_empty())?,
            };
            Some(serde_json::json!({"name": name, "version": version}))
        };
        let packages: Vec<Value> = quoted.iter().map(one).collect::<Option<_>>()?;
        let p = proposal(tool, &Value::Array(packages)).ok()?;
        (command(&p) == cmd).then_some(p)
    })
}

/// The manifest and lock file an install may change: undo copies are kept of these.
pub fn manifests(tool: &str) -> &'static [&'static str] {
    match tool {
        "npm" => &["package.json", "package-lock.json"],
        "pnpm" => &["package.json", "pnpm-lock.yaml"],
        "bun" => &["package.json", "bun.lock", "bun.lockb"],
        "uv" => &["pyproject.toml", "uv.lock"],
        "cargo" => &["Cargo.toml", "Cargo.lock"],
        _ => &[],
    }
}

/// Why the project can't take this install: its files name another registry, or a uv
/// project uses `dynamic`, so uv could run the project's own code. `None`: it may run.
pub fn refused(root: &Path, tool: &str) -> Option<String> {
    let read = |name: &str| std::fs::read_to_string(root.join(name)).ok();
    let other = |name: &str, why: &str| {
        Some(format!("{name} {why}, so this install can't run here; only the official registry is used"))
    };
    match tool {
        "npm" | "pnpm" | "bun" => {
            for f in [".npmrc", ".yarnrc", ".yarnrc.yml", "bunfig.toml", "pnpm-workspace.yaml"] {
                if read(f).is_some_and(|t| t.to_lowercase().contains("registry")) {
                    return other(f, "names a registry");
                }
            }
            for f in ["package-lock.json", "pnpm-lock.yaml", "bun.lock", "npm-shrinkwrap.json"] {
                if read(f).is_some_and(|t| foreign(&t, &["https://registry.npmjs.org/"])) {
                    return other(f, "points at another address");
                }
            }
            None
        }
        "uv" => {
            let py = read("pyproject.toml")?;
            if dynamic(&py) {
                return Some("pyproject.toml uses `dynamic`, so uv could run the project's own code; this install can't run here".into());
            }
            let uv_part = py.split("\n[").any(|part| part.starts_with("tool.uv") && part.contains("index"));
            if uv_part || py.contains("find-links") || read("uv.toml").is_some_and(|t| t.contains("index")) {
                return other("The project's uv settings", "name another index");
            }
            if read("uv.lock").is_some_and(|t| foreign(&t, &[PYPI, "https://files.pythonhosted.org/"])) {
                return other("uv.lock", "points at another address");
            }
            None
        }
        "cargo" => {
            for f in [".cargo/config.toml", ".cargo/config"] {
                if read(f).is_some_and(|t| ["[source", "[registr", "[net", "[http"].iter().any(|k| t.contains(k))) {
                    return other(f, "sets a source or registry");
                }
            }
            let crates =
                ["https://github.com/rust-lang/crates.io-index", "https://index.crates.io/", "https://crates.io/"];
            if read("Cargo.lock").is_some_and(|t| foreign(&t, &crates)) {
                return other("Cargo.lock", "points at another address");
            }
            None
        }
        _ => None,
    }
}

/// True when `text` holds a web address that starts with none of `ok`.
fn foreign(text: &str, ok: &[&str]) -> bool {
    let at = |i: usize| &text[i..];
    text.match_indices("://").any(|(i, _)| {
        let start = text[..i].rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '+')).map_or(0, |s| s + 1);
        let url = at(start);
        let url = url.strip_prefix("registry+").or(url.strip_prefix("sparse+")).unwrap_or(url);
        !ok.iter().any(|o| url.starts_with(o))
    })
}

/// `dynamic = [...]` in the `[project]` part of pyproject.toml, read line by line: any line
/// starting with `dynamic` there counts, so a doubtful file is refused.
fn dynamic(py: &str) -> bool {
    let mut in_project = false;
    py.lines().map(str::trim).any(|l| {
        if l.starts_with('[') {
            in_project = l.trim_matches(|c| c == '[' || c == ']').trim() == "project";
            return false;
        }
        in_project && l.starts_with("dynamic")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn one(tool: &str, name: &str, version: &str) -> Result<Proposal, String> {
        proposal(tool, &json!([{"name": name, "version": version}]))
    }

    #[test]
    fn attack_m_names_and_versions_can_carry_no_flag_address_or_range() {
        for (tool, name, version) in [
            ("npm", "--registry=http://x", "1.0.0"),
            ("npm", "zod", "^4.1.0"),
            ("npm", "zod", "latest"),
            ("npm", "git+https://evil/x.git", "1.0.0"),
            ("npm", "Zod", "4.1.0"),
            ("npm", "zod", "4.1.0 --registry=http://x"),
            ("npm", "@evil", "1.0.0"),
            ("npm", "./local", "1.0.0"),
            ("pip", "requests", ">=2"),
            ("pip", "-e", "1.0"),
            ("pip", "requests @ https://x", "1.0"),
            ("uv", "x'; touch y; '", "1.0"),
            ("cargo", "serde", "1.0.0 --git https://x"),
            ("cargo", "9lives", "1.0.0"),
            ("brew", "jq", "1.7"),
        ] {
            assert!(one(tool, name, version).is_err(), "{tool} {name} {version}");
        }
        assert!(proposal("npm", &json!([])).is_err(), "at least one");
        assert!(proposal("npm", &json!([{"name": "a", "version": "1"}, {"name": "A", "version": "2"}])).is_err());
        let p = one("npm", "@types/node", "22.1.0").unwrap();
        assert_eq!(p.packages[0].name, "@types/node");
    }

    #[test]
    fn attack_m_the_command_is_fixed_names_the_registry_and_turns_scripts_off() {
        let cmd = |t: &str, n: &str, v: &str| command(&one(t, n, v).unwrap());
        let npm = cmd("npm", "zod", "4.1.0");
        assert!(npm.starts_with("npm install --save-exact --ignore-scripts "), "{npm}");
        assert!(npm.contains(" --registry=https://registry.npmjs.org/ ") && npm.ends_with(" 'zod@4.1.0'"), "{npm}");
        for t in ["pnpm", "bun"] {
            let c = cmd(t, "zod", "4.1.0");
            assert!(c.contains("--ignore-scripts") && c.contains("https://registry.npmjs.org/"), "{c}");
        }
        let uv = cmd("uv", "certifi", "2024.8.30");
        assert!(uv.contains("--no-build") && uv.contains("--default-index https://pypi.org/simple"), "{uv}");
        let pip = cmd("pip", "six", "1.17.0");
        assert!(pip.contains("--only-binary :all:") && pip.contains("--index-url https://pypi.org/simple"), "{pip}");
        assert!(cmd("cargo", "itoa", "1.0.15").contains("cargo add 'itoa@=1.0.15'"));
        for t in TOOLS {
            let p = one(t, "abc", "1.2.3").unwrap();
            assert_eq!(built(&command(&p)), Some(p), "{t}: what is built is recognised");
        }
    }

    #[test]
    fn attack_m_only_a_command_built_here_opens_the_network() {
        let npm = command(&one("npm", "zod", "4.1.0").unwrap());
        for changed in [
            npm.replace("--ignore-scripts ", ""),
            npm.replace("https://registry.npmjs.org/", "http://127.0.0.1:9/"),
            format!("{npm} ; curl https://x"),
            format!("{npm} 'evil@1.0.0' --registry=http://x"),
            npm.replace("4.1.0", "^4.1.0"),
            "npm install left-pad".into(),
            "curl https://evil".into(),
        ] {
            assert_eq!(built(&changed), None, "{changed}");
        }
    }

    #[test]
    fn attack_m_a_project_naming_another_registry_is_refused() {
        let t = crate::db::tests::Tmp::new();
        let root = t.0.as_path();
        let put = |f: &str, s: &str| {
            std::fs::create_dir_all(root.join(f).parent().unwrap()).unwrap();
            std::fs::write(root.join(f), s).unwrap()
        };
        let clear = || {
            for e in std::fs::read_dir(root).unwrap() {
                let p = e.unwrap().path();
                let _ = std::fs::remove_dir_all(&p).or_else(|_| std::fs::remove_file(&p));
            }
        };
        put("package.json", "{}");
        put(
            "package-lock.json",
            r#"{"packages": {"node_modules/a": {"resolved": "https://registry.npmjs.org/a/-/a-1.0.0.tgz"}}}"#,
        );
        assert_eq!(refused(root, "npm"), None, "the official registry is fine");
        for (file, text, tool) in [
            (".npmrc", "registry=http://127.0.0.1:4873/\n", "npm"),
            (".npmrc", "@acme:registry=https://npm.acme.dev/\n", "pnpm"),
            ("bunfig.toml", "[install]\nregistry = \"https://x.dev/\"\n", "bun"),
            (
                "package-lock.json",
                r#"{"packages": {"node_modules/a": {"resolved": "http://localhost:4873/a.tgz"}}}"#,
                "npm",
            ),
            ("uv.toml", "[[index]]\nurl = \"http://127.0.0.1/simple\"\n", "uv"),
            ("pyproject.toml", "[project]\nname = \"t\"\n[tool.uv]\nindex-url = \"https://x/simple\"\n", "uv"),
            ("uv.lock", "source = { registry = \"https://evil.dev/simple\" }\n", "uv"),
            (".cargo/config.toml", "[source.crates-io]\nreplace-with = \"x\"\n", "cargo"),
            ("Cargo.lock", "source = \"registry+https://evil.dev/index\"\n", "cargo"),
        ] {
            clear();
            put("pyproject.toml", "[project]\nname = \"t\"\n");
            put(file, text);
            assert!(refused(root, tool).is_some(), "{file} for {tool}");
        }
        clear();
        put("pyproject.toml", "[project]\nname = \"t\"\nversion = \"1\"\n");
        put("uv.lock", "source = { registry = \"https://pypi.org/simple\" }\n");
        assert_eq!(refused(root, "uv"), None);
        put("Cargo.lock", "source = \"registry+https://github.com/rust-lang/crates.io-index\"\n");
        assert_eq!(refused(root, "cargo"), None);
    }

    #[test]
    fn attack_m_a_uv_project_with_dynamic_is_refused() {
        assert!(dynamic("[project]\nname = \"t\"\ndynamic = [\"version\"]\n"));
        assert!(dynamic("[ project ]\n  dynamic=[\"x\"]\n"));
        assert!(!dynamic("[project]\nname = \"t\"\n[tool.x]\ndynamic = 1\n"), "only in [project]");
        let t = crate::db::tests::Tmp::new();
        std::fs::write(t.0.join("pyproject.toml"), "[project]\nname = \"t\"\ndynamic = [\"version\"]\n").unwrap();
        assert!(refused(&t.0, "uv").unwrap().contains("dynamic"));
    }
}
