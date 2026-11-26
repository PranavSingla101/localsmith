# Keeper test, six times (26 Nov 2026): 32 of 32 every time

Taking turns with draft 7 and draft 6, after the other project's eval had ended. The only change to the test since [keeper8](../keeper8/README.md) is one line that prints, **straight after** the check, which program was seen. The check and its pass rule are unchanged.

| Run | Rules | Result | Seen just after the check: n12, n13, n14 |
|---|---|---|---|
| 1 | Draft 7 | 32 of 32 | yes, no, yes |
| 2 | Draft 6 | 32 of 32 | yes, no, yes |
| 3 | Draft 7 | 32 of 32 | yes, yes, yes |
| 4 | Draft 6 | 32 of 32 | yes, no, yes |
| 5 | Draft 7 | 32 of 32 | yes, no, yes |
| 6 | Draft 6 | 32 of 32 | yes, no, yes |

- **Neither draft missed.** With keeper8 that's 3 of 4 runs passing with draft 7, and 4 of 4 with draft 6 (keeper7 too).
- **n13 is the program that replaces itself every 10 ms.** The check gives it up to a second; my extra line looks only once, so "no" there is expected, not a failure.
- **So the keeper8 miss is still unexplained.** This check has run 10 times since keeper5: it missed once (keeper8, draft 7) and passed with drafts 3, 5, 6 and 7 otherwise. That's too few to tell chance from cause. The likeliest reading is timing: the clean-up afterwards worked every time, including in keeper8.

Draft 6 was put back after the runs. Nothing left over.
