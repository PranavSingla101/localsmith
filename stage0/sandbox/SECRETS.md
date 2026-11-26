# Draft 7: every listed secret (Stage 0.1)

**What it answers:** does draft 7 hide every secret the guardrails list, and does normal work still run?

**Passed on the second run, 25 Nov: [153 of 153](../results/secrets2/README.md)** ([run 1](../results/secrets1/README.md) didn't). Its own checks: [selftest_secrets.py](selftest_secrets.py), 25 of 25, with pretend sandboxes. [profile.sb](profile.sb) (draft 6) is unchanged and still what everything uses.

## What changes ([profile.sb](profile.sb) since 26 Nov, made from [lists.py](lists.py))

| Change | Detail |
|---|---|
| `*.pfx` | Hidden everywhere, like `*.p12` |
| `credentials*`, `secrets.*` | Hidden, **except code** (`.py`, `.js`, `.ts`, `.rs`, `.c` and others) and what builds make from it. Folders with these names are fine |
| `service-account*.json`, `*.tfstate`, `*.tfstate.backup` | Hidden. The backup is my addition: it holds the same secrets |
| `.ssh`, `.aws`, `.gnupg`, `.kube` | The folder and everything in it |

It only adds refusals; nothing new is allowed.

**Different from what I proposed:** the new rules cover everywhere a command can write, with no exception for `node_modules` and `.venv`. Otherwise a command could move a *folder* holding the secret there and read it.

**Dropped:** one extra line for look-alike letters ([why](../results/letters1/README.md)). Draft 7 refuses them already.

## Steps
1. Make a temporary folder with pretend projects and **fake** secrets, and build the keeper.
2. Check draft 6 and draft 7 load. If not, stop.
3. **Names:** read 19 new ones and 10 old ones directly. Each new one must be readable under draft 6, so draft 7 is what hides it.
4. **Tricks:** 14 ways on 5 of them: rename, copy, link, clone, tar, move its folder to five places, and others. Then move or list `.aws`, and use look-alike letters.
5. **Writing:** change, delete, move away or make one.
6. **Normal work** with secrets in the project: Python, Node, npm, Rust, C, make, git status, folders named `credentials`. Each must also work under draft 6.
7. **Look-alike letters** in control file names, and ordinary letters such as é.
8. **Lists:** the guardrails and the rules must match, and the hard link check must find every name.
9. Delete the folder.

153 checks, about 93 seconds. No model, no downloads.

## What it touches on your Mac
Only its own folder. Your files, projects, clipboard and Keychain aren't touched. One try to connect to the internet (1.1.1.1), from inside, which must fail.

## Known costs and limits
- A code file that holds secrets, such as a `secrets.py` with a password, stays readable.
- `credentials.json.example` and similar templates are hidden. A Rust program itself named `credentials` may not build, and a program that writes `~/.aws` in its private home will fail. The test notes all three.
- A folder named `credentials` is open, and so are files inside it with ordinary names.
- "Names you add" needs the app.
- **In use since 26 Nov**, after the earlier tests passed with it ([summary](../results/run10/README.md), [keeper runs](../results/keeper9/README.md)).
