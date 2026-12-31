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
            "pnpm add --save-exact --ignore-scripts --config.registry={NPM} --store-dir=node_modules/.pnpm-store {}",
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

// ---- Check (GUARDRAILS section 10, "The audit shows") ----

/// Under this many days old, a version is warned about.
const YOUNG: i64 = 14;

/// Licences no one needs to look twice at. Anything else, or none, is warned about.
const USUAL: [&str; 14] = [
    "MIT", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "ISC", "MPL-2.0", "0BSD", "Unlicense", "Zlib", "PSF-2.0",
    "Python-2.0", "BSL-1.0", "CC0-1.0", "Unicode-3.0",
];

/// One package's four facts. `None` is "Unknown", never "safe".
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Facts {
    pub name: String,
    pub version: String,
    pub age_days: Option<i64>,
    pub licence: Option<String>,
    /// The ids of known problems, as osv.dev lists them.
    pub problems: Option<Vec<String>>,
    /// npm only: an install, preinstall or postinstall script. pip, uv and cargo installs here
    /// run none (wheels only, no builds, fetch only), so theirs is `Some(false)`.
    pub script: Option<bool>,
    pub warnings: Vec<String>,
}

/// Fetches a URL, with a JSON body to POST if given. `run::fetch` in the app, a fake in tests.
pub type Get<'a> = &'a dyn Fn(&str, Option<&str>) -> Result<String, String>;

/// The four facts for each package, from the registry and osv.dev. `today`: days since 1970.
pub fn check(p: &Proposal, get: Get, today: i64) -> Vec<Facts> {
    p.packages.iter().map(|pk| one(&p.tool, pk, get, today)).collect()
}

fn one(tool: &str, pk: &Package, get: Get, today: i64) -> Facts {
    let (n, v) = (pk.name.as_str(), pk.version.as_str());
    let json = |url: &str| get(url, None).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
    let (made, licence, script, eco) = match tool {
        "npm" | "pnpm" | "bun" => {
            let doc = json(&format!("https://registry.npmjs.org/{}", n.replace('/', "%2F")));
            let ver = doc.as_ref().map(|d| &d["versions"][v]).filter(|x| x.is_object());
            let made = doc.as_ref().and_then(|d| d["time"][v].as_str().map(String::from));
            let script = ver.map(|x| {
                ["install", "preinstall", "postinstall"].iter().any(|s| x["scripts"][s].is_string())
                    || x["gypfile"] == true
            });
            (made, ver.and_then(|x| npm_licence(&x["license"])), script, "npm")
        }
        "uv" | "pip" => {
            let doc = json(&format!("https://pypi.org/pypi/{n}/{v}/json"));
            let made = doc.as_ref().and_then(|d| {
                d["urls"].as_array()?.iter().filter_map(|u| u["upload_time_iso_8601"].as_str()).min().map(String::from)
            });
            let info = doc.as_ref().map(|d| &d["info"]);
            let lic = info.and_then(|i| i["license_expression"].as_str().or(i["license"].as_str()).map(String::from));
            (made, lic.filter(|l| !l.trim().is_empty()), doc.as_ref().map(|_| false), "PyPI")
        }
        _ => {
            let doc = json(&format!("https://crates.io/api/v1/crates/{n}/{v}"));
            let ver = doc.as_ref().map(|d| &d["version"]);
            let made = ver.and_then(|x| x["created_at"].as_str().map(String::from));
            (made, ver.and_then(|x| x["license"].as_str().map(String::from)), ver.map(|_| false), "crates.io")
        }
    };
    let ask = serde_json::json!({"version": v, "package": {"name": n, "ecosystem": eco}}).to_string();
    let problems = get("https://api.osv.dev/v1/query", Some(&ask)).ok().and_then(|t| osv(&t));
    let age_days = made.as_deref().and_then(day).map(|d| today - d);
    let mut f = Facts { name: n.into(), version: v.into(), age_days, licence, problems, script, warnings: vec![] };
    f.warnings = warnings(&f);
    f
}

/// npm's `license` is text, or an old `{"type": ...}` object.
fn npm_licence(l: &Value) -> Option<String> {
    l.as_str().or(l["type"].as_str()).map(String::from)
}

/// osv.dev's answer: `{}` when none are known, else `{"vulns": [{"id": ...}]}`.
fn osv(text: &str) -> Option<Vec<String>> {
    let v: Value = serde_json::from_str(text).ok()?;
    let list = v.as_object()?.get("vulns").map(|l| l.as_array().cloned()).unwrap_or(Some(vec![]))?;
    list.iter().map(|x| x["id"].as_str().map(String::from)).collect()
}

/// A warning for each fact that's unknown or worth a look; none means all four were found fine.
pub fn warnings(f: &Facts) -> Vec<String> {
    let mut w = vec![];
    match f.age_days {
        None => w.push("Age unknown".into()),
        Some(d) if d < YOUNG => w.push(format!("Only {} days old", d.max(0))),
        Some(_) => {}
    }
    match &f.licence {
        None => w.push("No licence found".into()),
        Some(l) if !usual(l) => w.push(format!("Unusual licence: {}", l.chars().take(60).collect::<String>())),
        Some(_) => {}
    }
    match &f.problems {
        None => w.push("Known problems unknown".into()),
        Some(p) if !p.is_empty() => w.push(format!("{} known security problems: {}", p.len(), p.join(", "))),
        Some(_) => {}
    }
    match f.script {
        None => w.push("Install script unknown".into()),
        Some(true) => w.push("Has an install script; it won't run, so the package may not work".into()),
        Some(false) => {}
    }
    w
}

/// Each part of an expression such as `MIT OR Apache-2.0` is a usual licence.
fn usual(l: &str) -> bool {
    // PyPI's free-text names for the same licences (found in the real Check, 14 Dec).
    const PLAIN: [&str; 6] =
        ["Apache 2.0", "Apache License 2.0", "Apache Software License", "MIT License", "BSD License", "ISC License"];
    if PLAIN.contains(&l.trim()) {
        return true;
    }
    let parts = l.split([' ', '(', ')', '/']).filter(|p| !p.is_empty() && !["OR", "AND"].contains(p));
    let mut any = false;
    for p in parts {
        if !USUAL.contains(&p) {
            return false;
        }
        any = true;
    }
    any
}

/// Days since 1970, now.
pub fn today() -> i64 {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs());
    (secs.unwrap_or(0) / 86_400) as i64
}

/// Days since 1970 of an ISO date such as `2024-03-05T10:00:00Z`.
pub fn day(iso: &str) -> Option<i64> {
    let d = iso.get(..10)?;
    let mut it = d.split('-').map(|x| x.parse::<i64>().ok());
    let (y, m, dd) = (it.next()??, it.next()??, it.next()??);
    if !(1..=12).contains(&m) || !(1..=31).contains(&dd) {
        return None;
    }
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + dd - 1;
    Some(era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468)
}

const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];

/// The first date written in some lower-case text, as `YYYY-MM-DD`: `2026-12-14`, `14 dec`,
/// `14 december 2026`, `dec 14` or `dec 14, 2026`. Without a year, the latest one not after `now`.
pub fn date(s: &str, now: u64) -> Option<String> {
    let words: Vec<&str> = s.split(|c: char| !(c.is_alphanumeric() || c == '-')).filter(|w| !w.is_empty()).collect();
    let num =
        |w: Option<&&str>, lo: u32, hi: u32| w.and_then(|w| w.parse::<u32>().ok()).filter(|n| (lo..=hi).contains(n));
    for (i, w) in words.iter().enumerate() {
        let iso: Vec<&str> = w.split('-').collect();
        if let [y, m, d] = iso[..]
            && let (4, Some(y), Some(m), Some(d)) =
                (y.len(), num(Some(&y), 1970, 2999), num(Some(&m), 1, 12), num(Some(&d), 1, 31))
        {
            return Some(format!("{y:04}-{m:02}-{d:02}"));
        }
        let Some(m) =
            MONTHS.iter().position(|m| w.len() >= 3 && w.starts_with(m) && w.chars().all(char::is_alphabetic))
        else {
            continue;
        };
        let (d, after) = match num(i.checked_sub(1).and_then(|j| words.get(j)), 1, 31) {
            Some(d) => (d, i + 1),
            None => match num(words.get(i + 1), 1, 31) {
                Some(d) => (d, i + 2),
                None => continue,
            },
        };
        let (y_now, ..) = civil(now);
        let y = num(words.get(after), 1970, 2999).unwrap_or_else(|| {
            let this = day(&format!("{y_now:04}-{:02}-{d:02}", m + 1)).unwrap_or(0) as u64 * 86_400;
            if this > now + 86_400 { y_now - 1 } else { y_now }
        });
        return Some(format!("{y:04}-{:02}-{d:02}", m + 1));
    }
    None
}

/// A time as `YYYY-MM-DD`.
pub fn iso(t: u64) -> String {
    let (y, m, d) = civil(t);
    format!("{y:04}-{m:02}-{d:02}")
}

/// A time's date, UTC (Howard Hinnant's method; `day` goes the other way).
fn civil(t: u64) -> (u32, u32, u32) {
    let z = t / 86_400 + 719_468;
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = (yoe + era * 400) as u32 + u32::from(m <= 2);
    (y, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn one(tool: &str, name: &str, version: &str) -> Result<Proposal, String> {
        proposal(tool, &json!([{"name": name, "version": version}]))
    }

    /// Each command has its own temporary folder, so a store there moves every time and
    /// pnpm refuses the project's second install. The store stays in the project's own folder.
    #[test]
    fn pnpm_keeps_one_store_so_a_second_install_works() {
        let pk = serde_json::json!([{"name": "is-number", "version": "7.0.0"}]);
        let cmd = command(&proposal("pnpm", &pk).unwrap());
        assert!(cmd.contains("--store-dir=node_modules/.pnpm-store "), "{cmd}");
        assert!(!cmd.contains("TMPDIR"), "{cmd}");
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
            ("pyproject.toml", "[project]\nname = \"t\"\n[tool.uv]\nfind-links = [\"https://x.dev/\"]\n", "uv"),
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

    type Asked = std::rc::Rc<std::cell::RefCell<Vec<String>>>;

    /// A fake registry and osv.dev; every address asked for is kept.
    fn fake(answers: Vec<(&'static str, String)>) -> (impl Fn(&str, Option<&str>) -> Result<String, String>, Asked) {
        let asked = std::rc::Rc::new(std::cell::RefCell::new(vec![]));
        let kept = asked.clone();
        let get = move |url: &str, body: Option<&str>| {
            kept.borrow_mut().push(format!("{url} {}", body.unwrap_or("")));
            let key = body.map_or(url.to_string(), |b| format!("{url} {b}"));
            answers.iter().find(|(k, _)| key.contains(k)).map(|(_, v)| v.clone()).ok_or("404".to_string())
        };
        (get, asked)
    }

    fn pack(tool: &str, name: &str, version: &str) -> Proposal {
        proposal(tool, &json!([{"name": name, "version": version}])).unwrap()
    }

    #[test]
    fn attack_m_check_reads_the_four_facts_from_each_registry() {
        let today = day("2026-12-12").unwrap();
        let npm = json!({"time": {"1.0.0": "2026-01-01T00:00:00Z"},
            "versions": {"1.0.0": {"license": "MIT", "scripts": {"test": "x"}}}});
        let pypi = json!({"info": {"license_expression": "BSD-3-Clause"},
            "urls": [{"upload_time_iso_8601": "2026-12-10T00:00:00Z"}, {"upload_time_iso_8601": "2026-12-01T00:00:00Z"}]});
        let crates = json!({"version": {"license": "MIT OR Apache-2.0", "created_at": "2025-12-12T00:00:00Z"}});
        let (get, asked) = fake(vec![
            ("registry.npmjs.org/@acme%2Fleft", npm.to_string()),
            ("pypi.org/pypi/requests/2.32.3/json", pypi.to_string()),
            ("crates.io/api/v1/crates/serde/1.0.0", crates.to_string()),
            ("\"ecosystem\":\"PyPI\"", r#"{"vulns":[{"id":"GHSA-1"},{"id":"PYSEC-2"}]}"#.into()),
            ("api.osv.dev", "{}".into()),
        ]);
        let f = &check(&pack("npm", "@acme/left", "1.0.0"), &get, today)[0];
        assert_eq!(
            (f.age_days, f.licence.as_deref(), f.problems.clone(), f.script),
            (Some(345), Some("MIT"), Some(vec![]), Some(false))
        );
        assert!(f.warnings.is_empty(), "{:?}", f.warnings);
        let f = &check(&pack("uv", "requests", "2.32.3"), &get, today)[0];
        assert_eq!((f.age_days, f.licence.as_deref(), f.script), (Some(11), Some("BSD-3-Clause"), Some(false)));
        assert_eq!(f.problems, Some(vec!["GHSA-1".into(), "PYSEC-2".into()]));
        assert_eq!(f.warnings, ["Only 11 days old", "2 known security problems: GHSA-1, PYSEC-2"]);
        let f = &check(&pack("cargo", "serde", "1.0.0"), &get, today)[0];
        assert_eq!((f.age_days, f.licence.as_deref()), (Some(365), Some("MIT OR Apache-2.0")));
        assert!(f.warnings.is_empty());
        // Only the registry for the tool and osv.dev were asked, with the package named exactly.
        let asked = asked.borrow();
        assert_eq!(asked.len(), 6);
        assert!(
            asked[1].contains(r#""package":{"ecosystem":"npm","name":"@acme/left"},"version":"1.0.0""#),
            "{}",
            asked[1]
        );
        assert!(asked.iter().all(|a| {
            [
                "https://registry.npmjs.org/",
                "https://pypi.org/pypi/",
                "https://crates.io/api/v1/",
                "https://api.osv.dev/v1/query",
            ]
            .iter()
            .any(|h| a.starts_with(h))
        }));
    }

    #[test]
    fn attack_m_a_fact_not_found_is_unknown_never_safe() {
        let today = day("2026-12-12").unwrap();
        for tool in ["npm", "pip", "cargo"] {
            let (none, _) = fake(vec![]);
            let (junk, _) = fake(vec![("https", "<html>not json</html>".into())]);
            for get in [&none as Get, &junk] {
                let f = &check(&pack(tool, "thing", "1.0.0"), get, today)[0];
                assert_eq!((f.age_days, &f.licence, &f.problems, f.script), (None, &None, &None, None), "{tool}");
                assert_eq!(
                    f.warnings,
                    ["Age unknown", "No licence found", "Known problems unknown", "Install script unknown"]
                );
            }
        }
        // A version the registry doesn't list is unknown too, not taken from another version.
        let npm = json!({"time": {"2.0.0": "2020-01-01"}, "versions": {"2.0.0": {"license": "MIT"}}});
        let (get, _) = fake(vec![("registry", npm.to_string()), ("osv", "{}".into())]);
        let f = &check(&pack("npm", "thing", "1.0.0"), &get, today)[0];
        assert_eq!((f.age_days, &f.licence, f.script), (None, &None, None));
        // osv.dev answering something odd is unknown, not "none listed".
        assert_eq!(osv(r#"{"vulns": "lots"}"#), None);
        assert_eq!(osv(r#"[]"#), None);
        assert_eq!(osv(r#"{"vulns": [{"summary": "no id"}]}"#), None);
    }

    #[test]
    fn attack_m_young_unusual_listed_or_scripted_is_warned() {
        let fine = Facts {
            age_days: Some(14),
            licence: Some("Apache-2.0".into()),
            problems: Some(vec![]),
            script: Some(false),
            ..Facts::default()
        };
        assert!(warnings(&fine).is_empty());
        let w = |f: Facts| warnings(&f);
        assert_eq!(w(Facts { age_days: Some(13), ..fine.clone() }), ["Only 13 days old"]);
        assert_eq!(w(Facts { age_days: Some(-2), ..fine.clone() }), ["Only 0 days old"]);
        for odd in ["WTFPL", "GPL-3.0", "MIT AND SSPL-1.0", "", "UNLICENSED", "SEE LICENSE IN LICENSE.txt"] {
            assert_eq!(w(Facts { licence: Some(odd.into()), ..fine.clone() }).len(), 1, "{odd}");
        }
        assert_eq!(
            w(Facts { problems: Some(vec!["GHSA-x".into()]), ..fine.clone() }),
            ["1 known security problems: GHSA-x"]
        );
        assert_eq!(w(Facts { script: Some(true), ..fine.clone() }).len(), 1);
        // npm: an install script, a preinstall, a postinstall or a native build is marked.
        let today = day("2026-12-12").unwrap();
        for scripts in [
            json!({"scripts": {"postinstall": "node x"}}),
            json!({"scripts": {"preinstall": "x"}}),
            json!({"scripts": {"install": "x"}}),
            json!({"gypfile": true}),
        ] {
            let doc = json!({"time": {"1.0.0": "2020-01-01"}, "versions": {"1.0.0": scripts}});
            let (get, _) = fake(vec![("registry", doc.to_string()), ("osv", "{}".into())]);
            assert_eq!(check(&pack("bun", "thing", "1.0.0"), &get, today)[0].script, Some(true));
        }
    }

    /// Check by hand, with your go-ahead: the real registries and osv.dev, through `run::fetch`.
    #[test]
    #[ignore = "uses the internet; run by hand with your go-ahead"]
    fn real_check_reads_the_four_facts() {
        let cases = [
            ("npm", "is-number", "7.0.0", false, Some(false)),
            ("npm", "lodash", "4.17.20", true, Some(false)),
            ("npm", "esbuild", "0.19.0", true, Some(true)),
            ("uv", "six", "1.16.0", false, Some(false)),
            ("pip", "requests", "2.19.0", true, Some(false)),
            ("cargo", "itoa", "1.0.11", false, Some(false)),
            ("cargo", "time", "0.1.43", true, Some(false)),
        ];
        let mut bad = vec![];
        for (tool, name, version, listed, script) in cases {
            let pk = serde_json::json!([{"name": name, "version": version}]);
            let start = std::time::Instant::now();
            let f = check(&proposal(tool, &pk).unwrap(), &|u, b| crate::run::fetch(u, b), today()).remove(0);
            println!("{tool} {name}@{version} in {:.1}s: {f:?}", start.elapsed().as_secs_f64());
            let ok = f.age_days.is_some_and(|d| d > 30)
                && f.licence.is_some()
                && f.problems.as_ref().is_some_and(|p| p.is_empty() != listed)
                && f.script == script;
            if !ok {
                bad.push(format!("{tool} {name}"));
            }
        }
        assert!(bad.is_empty(), "{bad:?}");
    }

    #[test]
    fn pypi_plain_licence_names_are_usual() {
        for l in ["Apache 2.0", "MIT License", "BSD License", "MIT OR Apache-2.0", "MIT/Apache-2.0"] {
            assert!(usual(l), "{l}");
        }
        for l in ["Apache 2.0 or worse", "Proprietary", "Custom License", ""] {
            assert!(!usual(l), "{l}");
        }
    }

    #[test]
    fn dates_count_days_from_1970() {
        assert_eq!(day("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(day("2000-03-01"), Some(11_017));
        assert_eq!(day("2024-02-29T12:00:00.000Z"), Some(19_782));
        assert_eq!((day("2024-13-01"), day("soon"), day("2024-1-1")), (None, None, None));
    }
}
