# Draft 7 test, run 1 (25 Nov 2026): NOT GO

Run once, 93 seconds. **143 ok, 2 wrong, 5 void, 8 notes.** [Output](output.txt), [code](code), rules: [six](six.sb), [seven](seven.sb), [plus](plus.sb).

## What held
- **Every secret:** all 19 new names are hidden, each readable under draft 6. All 10 old ones are still hidden, and a file outside.
- **Tricks:** all 76, including moving a folder to five places and reading by a look-alike name.
- **Writing:** all 22. None can be changed, deleted, moved or made. Control files and the network are still refused.
- **Normal work:** 12 of 13: Python, Node, npm, Rust, C, make, git status and folders named `credentials`.
- **Lists:** the guardrails, the rules and the hard link check agree.

## What didn't
| Line | Why |
|---|---|
| Python bytecode of `secrets.py` (1 wrong) | Python saves it under a temporary name, `secrets.….pyc.<number>`, which isn't a code name. Python itself worked; it just couldn't keep the file |
| Look-alike letters (5 void) | **Under draft 7 alone, all five were already refused**, so the extra line proves nothing. Outside the sandbox the same commands work |
| Letters such as ß, é, 日 (1 wrong) | Also refused, with the extra line |

**The last two may be one problem: a command may not be able to make any file with a letter beyond plain English ones.** If so, look-alike control files aren't a hole, but ordinary names like `café.txt` can't be written, which would be a real cost. I don't know whether it's in draft 6 too. **The test threw away the error, and didn't try draft 6 or ordinary letters without the extra line,** so it can't say.

## Notes
A Rust program itself named `credentials`, reading `credentials.json.example`, and a program writing `~/.aws` in its private home don't work, as expected. I didn't record why each failed.

## Next
A small probe: make and read files with six letters (é, ß, 日, 😀, the long s, the Kelvin K) under drafts 6, 7 and 7 with the line, and print each error.

**Answered by [the probe](../letters1/README.md): the look-alike names are refused by drafts 6 and 7 themselves, other letters work, and the extra line was broken. The guess above was wrong.**

Nothing left over: folder removed, no programs running. Draft 6 is still in use.
