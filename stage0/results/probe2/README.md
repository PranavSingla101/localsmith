# Probe 2 for the environment leak (24 Nov 2026): both rules are needed together

7 seconds. Each version was asked 6 times (3 in each way). All 6 answers agreed every time.

| Version | Old rule (`kern.procargs`) | New rule (process information) | Leak |
|---|---|---|---|
| 0. Draft 5 as it is | No | Yes, near the top | Leaked 6 of 6 |
| **1. Old rule put back** | **Yes** | **Yes, near the top** | **Blocked 6 of 6** |
| 2. New rule at the end | No | Yes, at the end | Leaked 6 of 6 |
| 3. Exactly as the first probe | Yes | Yes, at the end | Blocked 6 of 6 |

Probe 1 showed the old rule alone leaks (its version 0). So **each rule alone leaks, and the two together block it.** Where the new rule sits made no difference.

**In version 1, everything tried works:** make, Node, npm, Python `multiprocessing`, Git, Cargo and one Swift file. It's draft 5 plus one line.

**Limits:** one Homebrew Python program as the target, on this macOS (27.2). Why both are needed isn't known, so the app should check this block at start, as it does for the keeper. Other ways to ask about a program weren't tried. A command can't look at its own child programs; that isn't tested.

**Clean-up:** checked. No programs or folders left.
