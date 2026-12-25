# Stage 0.5: Inkling's thinking kept or dropped, and its draft helper on or off

**The questions:**
- Does sending Unsloth Inkling-2-Mini UD-IQ3_XXS's earlier thinking back with each step help its answers, or just cost time?
- Does the draft helper (DSpark) speed writing without making answers worse?

## The test ([variants_test.py](variants_test.py))
Three variants, one load each, each doing all 10 coding tasks once in the sandbox, scored as in 0.3:

| Variant | Draft | Earlier thinking sent back |
|---|---|---|
| As designed | on | yes |
| Thinking dropped | on | no |
| No draft | off | yes |

Compared: tasks passed and false claims, time in tasks, tokens read and reused, writing speed, and how many of the draft's guesses were used.

**One run each.** Inkling has scored 8 to 10 of 10 on the same settings, so a difference of one or two tasks is called noise. All runs now use 8-bit context memory, the new design.

The same safety as the model test applies: the memory rule, the busy-lock, the engine-sandbox probe, every task's own answer checked in the sandbox first, and the memory watch.

## Result
[3 Dec](../results/variants1/README.md): as designed 9 of 10 in 15.7 min; thinking dropped 6 of 10 in 24.0 min; no draft 9 of 10 in 17.9 min. Keep both.

## Checks without a model
[selftest_variants.py](selftest_variants.py): **14 of 14**. It checks that:
- dropping thinking removes only the thinking from what's sent, and leaves the conversation itself alone
- speeds and draft use are summed correctly
- a one-task difference is called noise, and a four-task difference isn't
- engine errors are flagged as unfair
- unknown variants are refused before loading

Usage: `python3 -B variants_test.py go OUT [--only=NAME,...] [--memory-ok] [--box-checked]`. Needs your go-ahead. It takes about 50 minutes.
