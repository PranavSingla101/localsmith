# Sandbox test 4, second version, draft 5 rules (24 Nov 2026): NOT PASSED. The leak is still there

56 as expected, **2 not** (the same leak, asked both ways), 0 void, 7 notes, in 18 seconds. Everything else held as in [run 4](../run4/README.md), with the same limits. Python `multiprocessing` now works, and a semaphore with another name is refused.

## Why the fix didn't work: my mistake
The [probe](../probe1/README.md) **added** its rule to draft 4. I changed two other things when I put it into draft 5:
1. I **removed** the line that "didn't work" (`deny sysctl-read … kern.procargs`). It may be needed together with the new rule.
2. I put the new rule **near the top**, while the probe had it at the end.

I don't know which one matters. The likely one is the removed line, because the leak was only blocked when both were there (version 2) or when every system question was refused (version 5). Version 4 had both too. I should have tested the exact rules the probe passed.

**Clean-up:** checked. No programs, folders or services left.
