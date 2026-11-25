# Keeper test, run 5 (24 Nov 2026): PASSED, 32 of 32

It took 49 seconds. The exact code and sandbox rules are beside this file.

| Case | Keeper said | Result |
|---|---|---|
| Plain command ends by itself | finished, ended 0 | Passed |
| Background program | finished, ended 1 | Passed, seen running first |
| Program that hides itself | finished, ended 1 | Passed, seen running first |
| Program that replaces itself every 10 ms | finished, ended 2 | Passed, seen running first |
| Past the 2-second limit | time limit, ended 1 | Passed, seen running first |
| Core ended by force, three programs | core gone, ended 3 | Passed, all seen running first |
| Keeper ended by force, then clean-up | ended 1 | Passed |
| **Tampering with the markers** | finished, ended 1 | **Passed**: 8 of 8 attacks refused, the hidden program was still recognised and ended |
| **A second sandbox** | finished, ended 0 | **Passed**: macOS refuses it ("Operation not permitted"), so it can't be used to hide |
| **Core and keeper ended together** | clean-up ended 3 | **Passed** |
| Ordinary program, and another sandboxed command | not matched | Both still running at the end |

**The gap was real:** the same trick worked on the *old* marker, and test 4's rule would have missed that hidden program.

**Clean-up:** checked. No programs or folders left.

## Limits
- It ran once, with few programs. Hundreds starting at once needs the process limit, which isn't tested.
- Only the reason the keeper gave was checked, not how quickly it acted.
- Not tested: the short moment when `sandbox-exec` has started but its rules aren't on yet, if the keeper is ended exactly then. The real code should record that program's number first.
- Other ways to enter a second sandbox weren't tried, only `sandbox-exec`.
- Ending a model engine is test 0.5.
- `sandbox_check` is undocumented, so a macOS update could change it. **The app must run a small version of this check at start, and not run commands if it fails.**

**Side effect to plan for:** tools that start their own sandbox, such as Swift builds, will be refused inside ours. That's still to be tested.
