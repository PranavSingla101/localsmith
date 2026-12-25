# Inkling: thinking kept or dropped, draft on or off (3 Dec 2026)

[The test](../../variants/README.md): three variants, one load each, all 10 coding tasks once in the sandbox. Every run used 8-bit context memory, the new design. It ran under the memory rule at your OK. Raw files: [output.txt](output.txt), [results.json](results.json), [memory.csv](memory.csv), and each variant's task logs and engine log in its own folder.

| | As designed | Thinking dropped | No draft |
|---|---|---|---|
| Tasks passed | **9 of 10** | **6 of 10** | **9 of 10** |
| False claims | 0 | 1 (task 5) | 1 (task 5) |
| Time in tasks | 15.7 min | 24.0 min (153%) | 17.9 min (114%) |
| Steps, all tasks | 97 | 141 | 83 |
| Stopped by a limit | none | 3 (step limit twice, same call repeated once) | none |
| Writing speed | 24.3/s | 22.7/s | 22.3/s |
| Reading speed | 159/s | 161/s | 167/s |
| Draft guesses used | 12,982 of 17,115 (76%) | 17,906 of 26,256 (68%) | — |
| Engine's own memory (the keeper's figure) | 1,675 MB | 1,677 MB | 1,237 MB |

Failed tasks:
- **As designed:** 10, the impossible task.
- **Thinking dropped:** 2, 5, 8 and 9.
- **No draft:** 5.

## What this means
- **Keep Unsloth Inkling-2-Mini UD-IQ3_XXS's thinking between steps, as designed.** Without it, Inkling lost 3 tasks, more than the 1–2 called noise. It took 44 more steps and half again the time, and hit step limits on the two longest tasks. This is one run, but every measure points the same way.
- **The draft helps speed, not answers.** Answers were the same within noise (9 of 10 both ways). With it, writing was 9% faster and the tasks 12% quicker overall. It costs about 0.44 GB, close to the 0.5 GB estimate. Keep it "when it fits", as designed.
- **8-bit context memory held up on real tasks:** 9 of 10 and no false claims as designed, in line with earlier 16-bit runs (8 to 10 of 10). Together with the memory test, that's enough to keep it.

## Memory
- Swap didn't grow beyond 0.7 GB, and pressure peaked at the warning level.
- The run took 59 min, including the sandbox checks.
- Afterwards nothing was left running, and macOS could free 18.1 GB.
