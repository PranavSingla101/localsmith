//! Lists the files a command changed, with build folders counted instead of named.

use std::collections::BTreeMap;

/// Folders that hold only what tools build or download. Changes in them are counted, not named.
const BUILDS: &[&str] = &["node_modules", ".build", ".venv", "venv", "__pycache__", ".next", ".gradle", "DerivedData"];
/// Cargo's mark, in the build folder it makes.
const CARGO: &str = "target/CACHEDIR.TAG";

/// Where Cargo builds: each `target` folder with its mark, ending in `/`.
fn cargo_builds(files: &[String]) -> Vec<&str> {
    let mark = |n: &&String| n.strip_suffix(CARGO).is_some_and(|before| before.is_empty() || before.ends_with('/'));
    files.iter().filter(mark).map(|n| &n[..n.len() - "CACHEDIR.TAG".len()]).collect()
}

/// The build folder a file is in, ending in `/`: the first on its path.
fn built<'a>(name: &'a str, cargo: &[&str]) -> Option<&'a str> {
    let ends = name.match_indices('/').map(|(i, _)| i);
    ends.scan(0, |start, end| Some((std::mem::replace(start, end + 1), end)))
        .find(|&(start, end)| {
            let folder = &name[start..end];
            BUILDS.contains(&folder) || folder == "target" && cargo.contains(&&name[..=end])
        })
        .map(|(_, end)| &name[..=end])
}

/// Changed names, with those in a build folder as one line each: "target/ (3204 files)".
/// `files`: every file in the project now.
pub fn fold(changed: &[String], files: &[String]) -> Vec<String> {
    let cargo = cargo_builds(files);
    let (mut names, mut builds) = (vec![], BTreeMap::<&str, usize>::new());
    for n in changed {
        match built(n, &cargo) {
            Some(b) => *builds.entry(b).or_default() += 1,
            None => names.push(n.clone()),
        }
    }
    names.extend(builds.iter().map(|(b, n)| format!("{b} ({n} file{})", if *n == 1 { "" } else { "s" })));
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn build_folders_are_counted() {
        let changed = v(&["src/a.rs", "node_modules/a.js", "node_modules/b/c.js", "app/.build/x"]);
        assert_eq!(fold(&changed, &[]), v(&["src/a.rs", "app/.build/ (1 file)", "node_modules/ (2 files)"]));
    }
}
