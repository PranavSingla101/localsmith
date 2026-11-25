# Probe for the environment leak (24 Nov 2026): one rule blocks it

It took 7 seconds. The leak check asks in both ways macOS offers (questions 49 and 38). In version 0 both leaked, so the check works.

| Version | Leak | make, Node, npm, Git, Cargo, Swift file |
|---|---|---|
| 0. As it is now | Leaked | Work |
| 1. Refuse the exact name | Leaked | Work |
| **2. Refuse process information, except about itself** | **Blocked** | **Work** |
| 3. Allow only a list of system questions | Leaked | Work |
| 4. Versions 2 and 3 together | Blocked | Work |
| 5. Refuse every system question | Blocked | Node, npm, Cargo and Swift break |

**Choice: version 2.** It's one short rule, and it's the narrowest that worked.

**Corrected later the same day:** every version was *added to* draft 4, which already had a rule on `kern.procargs`. So version 2 really shows that rule **and** the new one. On its own, near the top, the new rule [didn't block it](../run6/README.md).

**Also found:** Python `multiprocessing` (the column "threads" in the output) fails in versions 0 to 4 with "Operation not permitted", so it was already broken. It most likely needs named semaphores, which the rules refuse.

**Limits:** it ran once, on a Homebrew Python program. A command can't look at its own child programs either, which a few tools may need. That isn't tested.

**Clean-up:** checked. No programs or folders left.
