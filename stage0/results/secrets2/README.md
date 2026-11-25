# Draft 7 test, run 2 (25 Nov 2026): GO, 153 of 153

Run once, 93 seconds. 153 ok, 0 wrong, 0 void, 3 notes. [Output](output.txt), [code](code), rules: [draft 6](six.sb), [draft 7](seven.sb). [Run 1](../secrets1/README.md) had 143 ok, 2 wrong, 5 void.

**Changes since run 1, agreed:** `.pyc` followed by a number counts as code (one rule line). The broken extra line is gone; look-alike names are now checks on draft 7 itself, each with a control.

## What held
| Part | Checks |
|---|---|
| Names: 19 new (each readable under draft 6), 10 old, one file outside | 30 |
| Tricks: rename, copy, link, clone, tar, moving folders, look-alike letters and others | 76 |
| Writing: change, delete, move away, make; control files; network | 22 |
| Normal work: Python, Node, npm, Rust, C, make, git status, folders named `credentials` | 13 |
| Look-alike control files refused; é, ß, 日, 😀 fine | 9 |
| Guardrails, rules and hard link check agree | 3 |

## Costs (notes; reasons not recorded)
A Rust program itself named `credentials`, reading `credentials.json.example`, and a program writing `~/.aws` in its private home don't work.

## Limits
- A code file holding a password, such as `secrets.py`, stays readable, and so does a file with an ordinary name inside a folder called `credentials`.
- Tricks were tried on 5 of the 19 new names.
- "Names you add" needs the app.
- **Draft 6 is still in use.** The earlier tests (sandbox 3 and 4, keeper, installs, attacks) must pass with draft 7 first.

Nothing left over: folder removed, no programs running.
