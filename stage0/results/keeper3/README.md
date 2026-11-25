# Keeper test, run 3 (24 Nov 2026): the replacing program IS caught, but part of the run doesn't count

The script printed "16 ok, 3 failed". Read properly:

| Check | Verdict | Why |
|---|---|---|
| Sees no other program as its own | **Passed** | |
| **Both bystanders still running at the end** | **Passed** | They sleep 600 s; the run took 19 s |
| **Core ended by force: main, hidden and replacing programs** | **Passed** | All three were seen running, the keeper ended 4, and none was seen in 100 looks starting 2 s later. The replacing one would have lived 20 s |
| Normal end, time limit, keeper ended by force | **Doesn't count** | The pretend core closed at once, so the keeper ended every command early ("core gone") |

**What I got wrong:** to fix run 2's slowness I closed the helper's output, which was the pretend core's pipe.

**What's known so far, across runs**

| Case | Run 2 (older code) | Run 3 (newer code) |
|---|---|---|
| Background, hidden | Ended | Ended, by the "core gone" path |
| Replacing program | Missed | Ended, by the "core gone" path |
| 2-second limit | Ended | Not tested |
| Keeper ended, then clean-up | Ended | Not tested |
| Bystanders survive | Didn't count | Yes |

All paths use the same `sweep` function, so the rest should work, but that isn't shown yet.

**Clean-up:** checked. No programs or folders left.
