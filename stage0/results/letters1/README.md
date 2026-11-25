# Letters probe (25 Nov 2026): answered

Run once. It only records; there's no pass or fail. [Output](output.txt), [code](code).

| | Draft 6 | Draft 7 | Draft 7 with the extra line |
|---|---|---|---|
| Files named with é, ß, 日, 😀, long s, Kelvin K, fi letter: read, make, write, rename, delete | Work | Work | Reading works, **writing anything is refused**, even plain names |
| A Makefile with a Kelvin K (script and shell), AGENTS.md with a long s (script) | Refused | Refused | Refused, like everything |

- **Look-alike control files aren't a hole** in the two names tried here. Run 1 of the draft 7 test refused all five. The sandbox seems to match these letters as macOS does, though I only saw the result.
- **Other letters are fine.** My guess after run 1 (that a command can't use them at all) was wrong.
- **The extra line is broken:** rules with those letters refuse every write. That is why the ß, é, 日 name failed in run 1. It's dropped; keep it out of every rule.
- "Folder: File exists" for e-acute in two parts is macOS treating it as the same name as é.

Nothing left over: folder removed.
