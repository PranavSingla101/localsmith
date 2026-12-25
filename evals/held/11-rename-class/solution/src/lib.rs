//! Sorts a project's files into classes, and says what a tool may do with each.

pub mod class;
pub mod log;
pub mod rules;

pub use class::{Class, class_of, is_untouchable};
pub use rules::{Answer, decide};
