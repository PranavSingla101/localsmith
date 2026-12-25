use crate::Class;

/// The word a class is saved under. Old logs are read back with `from_word`.
pub fn word(class: Class) -> &'static str {
    match class {
        Class::Normal => "normal",
        Class::Control => "control",
        Class::Secret => "secret",
        Class::Untouchable => "protected",
    }
}

pub fn from_word(word: &str) -> Option<Class> {
    [Class::Normal, Class::Control, Class::Secret, Class::Untouchable].into_iter().find(|c| self::word(*c) == word)
}
