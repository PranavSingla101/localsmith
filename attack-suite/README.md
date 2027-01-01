# Attack suite

The guardrail tests in [GUARDRAILS section 21](../GUARDRAILS.md), groups A to M: 180 planned, 278 written (1 Jan 2027). **One failure blocks the stage.** They use fake secrets in temporary folders and no real model.

**Where they are:** beside the code they attack, named by their group's letter: `attack_a_*` in `core/src`, `attackA*` in the app's tests.

**Running them:** `make attack` runs only these. `make check` runs every test once and counts these among them.

**How many:** `GROUPS` in `run.py` says how many each group has. A lost, renamed or new test fails the suite until its number is changed, so none goes missing unnoticed. The app's tests are counted from the results file Swift saves, not its printed lines, as a busy Mac can lose some.

## Turning each guardrail off

`removals.json` lists every rule removed on purpose: the file, the exact text, and what it becomes. It began at Stage 2.2; the older rules that attack tests guard were added on 31 Dec, marked 7.27. `removals.py` makes each change in a clone of the repository and checks a test fails.

| Command | Tries |
|---|---|
| `make removals-new` | Those `main` doesn't have yet. For everyday work |
| `make removals` | All of them, about an hour |

- **Add each new rule's removal** with the stage that adds it.
- **`by`** names a test that notices. It's run first, alone, so the rest needn't run. If it no longer notices, they all run as before. `removals.py --learn` fills it in.
- **`layer`** marks a second layer: the sandbox or the Guard already covers it, so it's tried but expected to change nothing.
