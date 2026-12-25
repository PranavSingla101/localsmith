//! Lays out text for a printer whose letters are all the same width.

mod wrap;
pub use wrap::wrap;

/// `text` in the middle of `width` letters.
pub fn centre(text: &str, width: usize) -> String {
    format!("{text:^width$}")
}
