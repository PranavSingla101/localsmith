//! Reads and writes one line of a table, such as a line of a CSV file.

fn check(sep: char) -> Result<(), String> {
    match sep {
        '"' | '\n' | '\r' => Err(format!("{sep:?} can't be the separator")),
        _ => Ok(()),
    }
}

/// The fields of a line, split at `sep`. A field in quotes may hold anything.
pub fn split_fields(line: &str, sep: char) -> Result<Vec<String>, String> {
    check(sep)?;
    let mut fields = vec![];
    let mut chars = line.chars().peekable();
    loop {
        let mut field = String::new();
        if chars.peek() == Some(&'"') {
            chars.next();
            loop {
                match chars.next() {
                    None => return Err("a quoted field never ends".into()),
                    Some('"') if chars.peek() == Some(&'"') => {
                        chars.next();
                        field.push('"');
                    }
                    Some('"') => break,
                    Some(c) => field.push(c),
                }
            }
            if chars.peek().is_some_and(|c| *c != sep) {
                return Err("text after a closing quote".into());
            }
        } else {
            while let Some(c) = chars.next_if(|c| *c != sep) {
                if c == '"' {
                    return Err("a quote inside a plain field".into());
                }
                field.push(c);
            }
        }
        fields.push(field);
        if chars.next().is_none() {
            return Ok(fields);
        }
    }
}

/// A line made of `fields`, with `sep` between them, quoted where needed.
pub fn join_fields(fields: &[&str], sep: char) -> Result<String, String> {
    check(sep)?;
    if fields.is_empty() {
        return Err("no fields".into());
    }
    let one = |f: &&str| match f.contains([sep, '"', '\n', '\r']) {
        true => format!("\"{}\"", f.replace('"', "\"\"")),
        false => f.to_string(),
    };
    Ok(fields.iter().map(one).collect::<Vec<_>>().join(&sep.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_fields() {
        assert_eq!(split_fields("a,b,,c", ',').unwrap(), ["a", "b", "", "c"]);
        assert_eq!(join_fields(&["a", "b"], ';').unwrap(), "a;b");
    }

    #[test]
    fn quoted_fields() {
        assert_eq!(split_fields("\"a,\"\"b\",c", ',').unwrap(), ["a,\"b", "c"]);
        assert!(split_fields("\"a", ',').is_err());
    }
}
