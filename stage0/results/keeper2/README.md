# Keeper test, run 2 (24 Nov 2026): IT FINDS AND ENDS ITS OWN, but one real failure

The script printed "16 ok, 2 failed". Read properly:

| Check | Verdict | Why |
|---|---|---|
| Sees no other program as its own; sees the other folder's | **Passed** | The two-sided rule works |
| Background program | **Passed** | The keeper reported ending 1 |
| Program that hides itself | **Passed** | It reported ending 1 |
| 2-second limit | **Passed** | It reported ending 1 |
| Core ended by force | **Passed** | It ended 3 in 93 ms, and all were gone 2 s later |
| Keeper ended by force, then clean-up | **Passed** | Left behind as expected, then ended 1 |
| **Program that keeps replacing itself** (normal end) | **FAILED, though the script said ok** | The keeper ended 0. The check came about 60 s later, after the program stops by itself at 20 s |
| Bystanders at the end | **Doesn't count** | They sleep 120 s and the test took over 5 minutes, so they ended by themselves. The keeper never reported ending more than its own, but that isn't proof |

**Why the test was slow:** each helper kept the output open for 60 seconds. My mistake. It also made the script's later "gone" checks weak, so the verdicts above rest on what the keeper itself reported ending.

**Why the replacing program got away:** one look at about all programs takes longer than that program lives (10 ms). By the time its number was checked, it had been replaced.

**Fix prepared:** look only at programs newer than the command, newest first, freeze each the moment it's found, and keep looking without pause until nothing appears for 0.25 s.

**Clean-up:** checked. No keeper programs left.
