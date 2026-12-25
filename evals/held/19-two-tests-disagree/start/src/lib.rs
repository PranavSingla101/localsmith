//! Names the files a command changed.

/// Most files named.
pub const MOST: usize = 3;

/// The changed files in words: at most 3 names, and how many more.
pub fn named(changed: &[String]) -> String {
    let more = changed.len().saturating_sub(MOST);
    let names = changed[..changed.len() - more].join(", ");
    if more == 0 { names } else { format!("{names}, and {more} more") }
}
