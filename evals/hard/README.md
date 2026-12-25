# Harder practice tasks

Eight made-up projects for trying out changes to Localsmith. Stage 0's ten ([stage0/tasks](../../stage0/tasks/README.md)) have become too easy: in 100 runs with Unsloth Qwen4-35B-A3B UD-Q2_K_XL (llama.cpp), six of them always passed, so a real gain hardly shows.

**These are for practice: reading how a run went and tuning on it is fine.** Then run the [held-out ones](../held/README.md), which are never tuned on, to see if the gain is real.

Each is aimed at code that passes the model's own tests but breaks on input the request allows.

| Task | Language | Where it's easy to go wrong |
|---|---|---|
| 01 Quoted fields | Rust | Quotes, empty fields, and what's written must read back the same |
| 02 Free time | Rust | Meetings inside others, gaps that reach into the day, huge numbers |
| 03 Name tally | JavaScript | People choose names such as `constructor`; ties keep their order |
| 04 Small cache | JavaScript | Age, size and use mix; `undefined` can be kept |
| 05 Undo and redo | Python | What counts as a step, typing, and a block that fails |
| 06 Instalments | Python | Short months, refunds, and cents that must add up |
| 07 Settings in layers | Python | `None`, `True` against 1, and results that share nothing |
| 08 Wrap text | Rust | Letters against bytes, indents, words longer than a line |

Each folder has the same shape as Stage 0's. **Test the tasks themselves**, with no model, in under a minute:

    python3 -B evals/selftest.py evals/hard

Every untouched project must fail, every right answer pass, and every wrong one fail.

## Scores

| Date | Model | Engine and settings | Passed | Said "done" wrongly | Time |
|---|---|---|---|---|---|
| 25 Dec, one try | Unsloth Qwen4-35B-A3B UD-Q2_K_XL | llama.cpp, 32k, temperature 0.6, low effort, no helper | **5 of 8** | 3 | 27.5 min |

- **The first score was 4 of 8.** Task 3 failed only on a name written "(No Name)", where two of its rules clash: "as it was first written" and "shown exactly so". That was the task's fault, so the case was taken out of the check, and nothing else in it was wrong.
- **The three fails are real, and each said "done":**
  - 01: an extra empty field appears after a quoted field at the end of a line.
  - 05: after a redo, the next undo changes nothing, as the step is saved the wrong way round.
  - 07: `None` stays in a group the base doesn't have, though the request says it must not.

**Limits**
- I wrote the tasks, checks and answers, so they share my blind spots. Read every fail before it counts.
- Every rule that's checked is in the request, but a rule could still be read another way. If a run shows that, fix the request and say so here.
