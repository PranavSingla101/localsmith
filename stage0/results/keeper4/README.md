# Keeper test, run 4 (24 Nov 2026): the script printed 20 of 20, but 3 of those prove nothing

It took 21 seconds. The exact code is beside this file.

**Corrected later the same day:** three "was running first" checks (replacing program, "all three were running first", and the one before the keeper was ended) also matched any program that only *mentions* the name, including the keeper's own command line. So they'd pass anyway. **17 checks count.** The results below still stand, because the keeper's own counts (1, 1, 1, 1, 3) and the checks that each program was gone don't use that match to pass. The weakest is the three-program case: "ended 3" doesn't say *which* three. Test 5 checks this properly.

| Case | Keeper said | Result |
|---|---|---|
| Plain command ends by itself | finished, ended 0 | Passed |
| Leaves a background program | finished, ended 1 | Passed |
| Program that hides itself | finished, ended 1 | Passed |
| Program that replaces itself every 10 ms | finished, ended 1 | Passed, by the count |
| Past the 2-second limit | time limit, ended 1 | Passed |
| Core ended by force | core gone, ended 3 | Passed, by the count; weakest |
| Keeper ended by force, then clean-up | ended 1 | Passed: still there after the keeper was ended, and gone after clean-up |
| Ordinary program, and another sandboxed command | not matched | Both still running at the end |

Cleaning up took about 0.25 s each time, which is the quiet wait itself.

**Clean-up:** checked. No programs or folders left.

## What this doesn't show
It ran once. The times the keeper acted weren't measured, only the reason it gave.

**Gap that matters, found by reading the code afterwards and not tested:** the keeper recognises a program by asking whether it may write `work/marker`. But the command may write the whole `work` folder, so it could replace that marker with a link to somewhere else. macOS might then answer "may not write", and the keeper would miss the program.

**Proposed fix:** put the marker outside `work`, as one file the command may write into but can't delete, rename or replace.

**Smaller gaps, also not tested**
- A program that adds a second, stricter sandbox to itself.
- The core and keeper ended together, with clean-up at the next start.
- The short moment when `sandbox-exec` has started but its rules aren't on yet. The keeper ends that program directly, but the core's clean-up couldn't see it.
- A program starting hundreds of others at once, which needs the process limit.
- If a number is reused between freezing and ending, the wrong program could stay frozen. The real code must unfreeze it.
- Ending a model engine (test 0.5).
