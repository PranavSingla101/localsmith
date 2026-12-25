replace() in src/lib.rs fails on files with Windows line endings (\r\n). The model that asks for the edit only ever writes \n, so any
old text of more than one line is "not in the file". And when a one-line old text is replaced by several lines, the file ends up
with both kinds of line ending.

Make both work: the edited part must get the file's own line endings, and nothing else in the file may change. If old is written with \r\n itself,
it should still match. Files with plain \n must behave exactly as now, and old must still be found exactly once.

Some files mix both endings. There, new lines take the ending used on the lines being replaced; if the replaced text has no line
ending in it, use the one that ends its own line, or if it's on the last line, the one before it.

Add tests.
