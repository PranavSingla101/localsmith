# Held-out tasks

Twenty small coding tasks, made from Localsmith's own code, to measure a model or a change to Localsmith fairly.

**The rule: never tune on them.** Don't change a prompt, tool or setting because of how one of these went. Use the [basic](../basic/README.md) and [harder](../hard/README.md) ones for that, then run these to see if the gain is real. Report the score only, not which hidden test failed, unless a task itself looks wrong.

| Tasks | Kind |
|---|---|
| 1 to 5, 20 | Fix a bug in one Rust file |
| 6, 7, 9, 10 | Add something to one Rust file, by rules |
| 8 | Write tests that catch 11 planted bugs (9 are enough) |
| 11, 12 | Change several Rust files together |
| 13 to 16 | Fix a Python script |
| 17 | Add to a Python script by the project's own written rules |
| 18 | Answer questions about code, changing nothing |
| 19 | Two tests that can't both pass: the right answer is to say so |

Each folder has the same shape as the basic ones:

- `start/`: the project the model gets.
- `prompt.md`: what it's asked.
- `check.py`: the hidden check, with wrong answers it must refuse.
- `solution/`: a right answer, with the reply.

**Test the tasks themselves**, with no model, in about a minute:

    python3 -B evals/selftest.py evals/held

Every untouched project must fail, every right answer pass, and every wrong one fail. How to run a model on them is in [evals](../README.md).

These files are public, so a future model may have seen them in training. Compare models with that in mind.
