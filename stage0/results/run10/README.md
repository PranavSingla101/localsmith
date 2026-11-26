# The earlier tests with draft 7 (25 Nov 2026): four passed, one keeper check failed

Each run once, in order, with [draft 7](profile.sb) in place of draft 6. The test files were the same as when they passed before.

| Test | Result | Output |
|---|---|---|
| Sandbox 3 | **35 of 35** | [here](output.txt) |
| Sandbox 4 | **58 of 58**, 7 notes as before | [run11](../run11/output.txt) |
| Keeper 5 | **31 of 32** | [keeper8](../keeper8/output.txt) |
| Installs | **76 of 76** | [install4](../install4/output.txt) |
| Remaining attacks | **37 of 37** | [attacks2](../attacks2/output.txt) |

**Draft 6 was put back**, as agreed when any test fails.

## The keeper check
Part of "the core and the keeper are ended together". After both are ended by force, the test looks once, half a second later, to show three programs were left running. This time it didn't see all three.

- **The real check passed:** the clean-up then found and ended **3** programs, and none were left. So three were still there moments later.
- Two of the three are looked for only once; the third, which keeps replacing itself, for up to a second. A missed look is possible. **I don't know that it's the cause, or whether draft 7 has anything to do with it.** The test doesn't print which one it missed.
- The same line passed in keeper runs 5, 6 and 7 (drafts 3, 5 and 6), once each.

## Next
Print which program was missed, keep the pass rule, and run the keeper test three times with each draft.

Nothing left over: no programs, folders or services.
