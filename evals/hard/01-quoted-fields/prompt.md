Teach split_fields and join_fields in src/lib.rs about quotes. Keep their signatures.

Reading, split_fields:
- A field that starts with " is quoted. It ends at the next " that isn't doubled. Inside it, the separator and line breaks are ordinary text, and "" means one ".
- After a quoted field's closing quote there must be a separator or the end of the line.
- A " anywhere in a field that doesn't start with one is an error. So is a quoted field that never ends.
- Spaces are kept as they are, and never skipped.
- An empty line is one empty field.

Writing, join_fields:
- A field is quoted only if it holds the separator, a ", a \n or a \r. Every " inside is doubled.
- With no fields at all, it's an error.
- Reading a written line must give the same fields back.

For both, the separator can be any character except ", \n and \r, which are errors. Nothing may panic.

Add tests beside the existing one.
