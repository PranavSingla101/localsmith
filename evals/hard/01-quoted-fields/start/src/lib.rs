//! Reads and writes one line of a table, such as a line of a CSV file.

/// The fields of a line, split at `sep`.
pub fn split_fields(line: &str, sep: char) -> Result<Vec<String>, String> {
    Ok(line.split(sep).map(String::from).collect())
}

/// A line made of `fields`, with `sep` between them.
pub fn join_fields(fields: &[&str], sep: char) -> Result<String, String> {
    Ok(fields.join(&sep.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_fields() {
        assert_eq!(split_fields("a,b,,c", ',').unwrap(), ["a", "b", "", "c"]);
        assert_eq!(join_fields(&["a", "b"], ';').unwrap(), "a;b");
    }
}
