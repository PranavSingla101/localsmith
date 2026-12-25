# gate

Sorts a project's files into classes, and says what a tool may do with each.

- `Class::Untouchable`: `.git`. Nothing may touch it.
- `Class::Secret`: asked about each time.
- `Class::Control`: files that decide what runs. Asked about before a change.
- `Class::Normal`: the rest.

The log keeps each class as one word. Old logs hold "protected", "secret", "control" and "normal".
