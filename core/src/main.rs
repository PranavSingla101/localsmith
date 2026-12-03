//! localsmith-core: the one Rust program behind the app.
//! Its 24 files are listed in docs/backend/0-MAP.md section 4.

#[allow(dead_code)] // read and written by the pipe, from Stage 1.3
mod pipe;
#[allow(dead_code)]
mod proto;

const NAME: &str = env!("CARGO_PKG_NAME");
const VERSION: &str = env!("CARGO_PKG_VERSION");

fn version_line() -> String {
    format!("{NAME} {VERSION}")
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("{}", version_line());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_line_names_the_core() {
        assert_eq!(version_line(), "localsmith-core 0.1.0");
    }
}
