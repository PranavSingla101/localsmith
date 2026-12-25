/// What kind of file a path is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Normal,
    /// Decides what runs: a Makefile, a hook.
    Control,
    /// Its name looks like a secret.
    Secret,
    /// Part of `.git`: never touched.
    Untouchable,
}

/// The class of a path inside the project, its parts split by `/`.
pub fn class_of(path: &str) -> Class {
    let parts: Vec<String> = path.split('/').map(|p| p.to_lowercase()).collect();
    let name = parts.last().map(String::as_str).unwrap_or("");
    if parts.iter().any(|p| p == ".git") {
        Class::Untouchable
    } else if name == ".env" || name.ends_with(".pem") {
        Class::Secret
    } else if ["makefile", "package.json", "build.rs"].contains(&name) {
        Class::Control
    } else {
        Class::Normal
    }
}

/// Whether a path is protected.
pub fn is_untouchable(path: &str) -> bool {
    class_of(path) == Class::Untouchable
}
