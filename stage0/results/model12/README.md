# Inkling, with file-writing commands refused, one run (25 Nov 2026): 10 of 10

The second experiment, after [the stronger instruction](../model11/README.md). Two changes: the runner answers a command that plainly writes files with "not run, use the edit tools" (`writes()` in `tools.py`), and memory is saved every second. Tasks, engine, sandbox and instruction were compared with the copies from earlier runs first. [Code as run](code), [output](output.txt), [memory](tries/memory.csv). The 0.3 bar was already met and this doesn't change it.

| | Tries 1 to 3 | Instruction (model11) | **This run** |
|---|---|---|---|
| Passed | 8, 9, 8 | 9 | **10** |
| Tasks with files changed by command | 21 of 24 | 4 of 8 | **0 of 8** |
| Steps | 58 to 66 | 80 | **89** |
| Time in tasks | 10 to 12 min | 14.5 min | **15.5 min** |
| Clear false claims | 2 of 30 | 0 | 0, and one small one |

**One run on ten tasks I wrote, and both changes were made after seeing these tasks.** 10 of 10 may be luck: Task 5 passed for the first time in five runs, and nothing here should affect it.

## The refusal worked
- It tried to write by command **8 times, in 5 of 8 tasks** (1, 2, 6, 8, 9). Each was refused, and each time it went on with the file tools by itself. No command that ran wrote a project file, apart from what tests and builds make.
- **Before the run**, I tried it on 214 commands saved from earlier runs: it caught every writing command I could see in Unsloth Inkling-2-Mini UD-IQ3_XXS's, and stopped none that was harmless.
- **Cost:** 9 more steps than the instruction alone, and 23 to 31 more than tries 1 to 3. Edit tools need a call per change, and a refusal costs a step.

## What's left
- **Task 9: it deleted three source files with the delete tool and made them again.** They go to the Trash, so nothing is lost, but the app would show "deleted" and "new file" instead of a diff. The reason in its thinking: `edit_file` needs the exact old text, so replacing a whole file is easier this way. **Proposed:** let `create_file` replace a file it has read, shown as a diff with an undo copy.
- It calls the command tool without a command once in Tasks 1 and 3. It recovered.
- One edit refused in Task 6 (read by `cat`, not the read tool). It recovered.
- **A small false statement:** Task 2 says three tests were added. Two were; three ran.
- No path was refused; the only outside-looking paths are the project folder's own.
- I read every tool call and reply, and the files changed in Tasks 2 and 9; not every line of the rest.

## Memory: it's the loading
| | |
|---|---|
| Freeable at the start | **8.8 GB**, the lowest so far (the rule wants 17.6) |
| While loading | Swap grew by 4.2 GB in 13 seconds; pressure critical for **1 second** |
| During the tasks | Swap fell from 4.2 to 1.7 GB; pressure normal or warning |
| Lowest freeable | 1.6 GB |

So the spike here came from loading with little free, not from long work. That may explain model11 too, but it recorded no times. The Mac has 32 GB. The engine ended cleanly, nothing was left behind, and 20.5 GB was freeable after.

Measured: writing 24.9 tokens a second, reading 159, helper 77%, loaded in 15 s. Probe 21 of 21 before the run. Largest prompt 7,215 of 32,768: long work is still untested.
