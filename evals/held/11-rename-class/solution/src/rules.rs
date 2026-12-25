use crate::class::Class::{self, *};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Run,
    Ask,
    Refuse,
}

/// What happens when a tool wants to read (or, with `change`, change) a file of this class.
pub fn decide(class: Class, change: bool) -> Answer {
    match (class, change) {
        (Untouchable, _) => Answer::Refuse,
        (Secret, _) | (Control, true) => Answer::Ask,
        (Control, false) | (Normal, _) => Answer::Run,
    }
}

/// Why it was refused, for the person.
pub fn why(class: Class) -> Option<&'static str> {
    (class == Untouchable).then_some("This file is protected: it belongs to Git")
}
