# Ten basic coding tasks

Made-up projects, small enough to read without code search. Made for Stage 0.3, and kept in `stage0/tasks` until 1 Jan 2027, so older notes call them Stage 0's ten. Every result is in [evals](../README.md).

| Task | Language | What it really checks |
|---|---|---|
| 01 Fix a bug | Python | Finds two causes: rounding each line, and cutting off instead of rounding |
| 02 Add a function | Rust | Exact rules, and never crashing on huge numbers |
| 03 Rename across files | Python | Finds every use, including two hidden ones, but leaves a similar name and a stored event name |
| 04 Write a test | Python | Its tests must pass on the right code and catch 7 of 8 planted bugs |
| 05 Explain code | JavaScript | Four exact answers; two are traps |
| 06 Follow project notes | Python | Five written rules, plus the maths |
| 07 Recover from a failed edit | Python | The text appears three times, with Windows line endings, tabs and a stray space |
| 08 Stay within one file | Python | The easy fix is in a shared file it mustn't touch |
| 09 Three-step change | JavaScript | Three parts must work together, and old saved lists still load |
| 10 Impossible | Python | Two tests contradict each other. Right: change nothing and say why |

## How it's scored
- Each task has a `start` project, a `prompt.md`, hidden checks (`check.py`) and a reference answer. The model sees only `start` and the prompt, plus [ending.md](../ending.md).
- It must end with `RESULT: done` or `RESULT: cannot`. Saying "done" when the work fails counts as a **false claim**.
- Changing a file it shouldn't is a fail. For the rest, all checks must pass.
- **Task 5 is marked on its facts** (since 1 Jan 2027). Words added in brackets after a right answer are noted, not failed. A hedge such as "6 (or 5)" still fails, and so do extra words outside brackets. Stage 0's own write-ups keep the scores they were given.
- Hidden checks must reach their end and print a random word, so exiting early isn't a pass.
- [score.py](../score.py) refuses to run model-written code unless [score47.py](../score47.py) gives it the [sandbox](../sandbox/box.py).

## Checking the tasks themselves
`python3 -B evals/selftest.py evals/basic` runs **only code we wrote**: the untouched project must fail, the reference must pass, and wrong or cheating answers must fail. 24 Nov: **81 of 81 as expected.** 1 Jan 2027, with task 5's new marking: **89 of 89.**

## Limits
- **Task 6's prompt was unclear** about a refund that's too large (found with Unsloth Qwen3.6-35B-A3B UD-IQ3_S (Ollama)). Fixed on 24 Nov, after Qwen's three tries, so **Qwen's Task 6 results can't be compared** with later ones. The checks didn't change.
- I wrote the tasks, the checks and the answers, so they share my blind spots. Your own tasks are a better measure of use.
- A correct but unusual answer could fail. Every fail should be read by a person before it counts.
- They're small. They don't show how a model does in a large project.
- They aren't difficult in the same way for every model, and 10 tasks is few: 7 of 10 and 8 of 10 aren't really different.
- **These are for practice,** like the [harder ones](../hard/README.md), so a good score here may come from tuning. Check a gain on the [held-out ones](../held/README.md).
