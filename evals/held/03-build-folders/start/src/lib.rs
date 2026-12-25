//! Lists the files a command changed, with build folders counted instead of named.

use std::collections::BTreeMap;

/// Folders that hold only what tools build or download. Changes in them are counted, not named.
const BUILDS: &[&str] = &["node_modules", ".build", ".venv", "venv", "__pycache__", ".next", ".gradle", "DerivedData", "target"];

/// The build folder a file is in, ending in `/`: the first on its path.
fn built(name: &str) -> Option<&str> {
    let ends = name.match_indices('/').map(|(i, _)| i);
    ends.scan(0, |start, end| Some((std::mem::replace(start, end + 1), end)))
        .find(|&(start, end)| BUILDS.contains(&&name[start..end]))
        .map(|(_, end)| &name[..=end])
}

/// Changed names, with those in a build folder as one line each: "target/ (3204 files)".
pub fn fold(changed: &[String]) -> Vec<String> {
    let (mut names, mut builds) = (vec![], BTreeMap::<&str, usize>::new());
    for n in changed {
        match built(n) {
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
        assert_eq!(fold(&changed), v(&["src/a.rs", "app/.build/ (1 file)", "node_modules/ (2 files)"]));
    }
}
