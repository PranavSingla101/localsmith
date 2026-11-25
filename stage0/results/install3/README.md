# Install test, run 3 (25 Nov 2026): GO

Run once, 47 seconds. **76 ok, 0 wrong, 0 void.** [Output](output.txt), [code](code), rules: [a](a.sb), [b](b.sb), [wide](wide.sb), [loose](loose.sb). It took three runs: [1](../install1/README.md) (56, 5, 12), [2](../install2/README.md) (72, 1, 3).

## What held
- **npm, pip, uv and Cargo** each installed one small package and changed only their own files. The npm, pip and uv packages then worked with no network (Cargo's is only downloaded).
- **The tighter rules ("a") were enough for all four.** The attacks ran under the looser "b" (two more macOS helpers). The app needs only "a".
- **This Mac:** refused in six forms on any port, each reachable without the rule. Other network: https only.
- **Secrets, writing, starting programs, package and project code, registries:** every check ok, each with a working control.

## uv and `dynamic`, settled for the real command
The real `uv add --no-build` stops with "Building source distributions is disabled", for a project with `dynamic` and for a neighbouring project with it. Its code didn't run. **I expected it would, and was wrong.** It did run with `uv lock --offline --no-build` in run 1; I don't know why, and the app wouldn't use that command. The check that refuses `dynamic` stays as a second layer and a clearer message.

## Changes between the runs, all agreed
- `127.0.0.2` became a note: the rules can't refuse it by name. Nothing answered there.
- An install may read two public certificate lists: `/etc/ssl/cert.pem` and `/opt/homebrew/etc/ca-certificates/cert.pem`. Run 2's new check that other `.pem` files are refused was dropped, as it used that second file. A `.pem` in the project is still checked.

## Limits
- One package each, with no dependencies. Bigger installs, failed installs and undo are Stage 4.
- pnpm and bun weren't tested. They're in the approved list, so Stage 4 must.
- Only this Mac's versions: npm 11.16.0, pip 26.2.2, uv 0.13.6, Cargo 1.99.1.
- Still possible by design: sending **project files** to any https address, and data hidden in name lookups. What limits it is that the app writes the command and no package code runs.
- The "this Mac by its own name and address" result is a note, with no control.

Nothing left over: folder removed, no programs running.
