# Inkling with a stronger edit-tool instruction, one run (25 Nov 2026): 9 of 10

An experiment. The 0.3 bar was already met by [three tries](../model10/README.md) and this doesn't change it. Only the wording in `run.py` (the model's instructions) and `tools.py` (three tool descriptions) changed; tasks, engine, sandbox and scoring were compared with try 1's copy first. [Code as run](code), [output](output.txt).

| | Tries 1 to 3 | This run |
|---|---|---|
| Passed | 8, 9, 8 | **9** (within the same range) |
| Clear false claims | 2 of 30 | **0 of 10** |
| Tasks with files changed by command | 21 of 24 | **4 of 8** |
| Tasks changed only with edit tools | 3 of 24 | **4 of 8** (1, 3, 4, 7) |
| Steps | 58, 65, 66 | **80** |
| Time in tasks | 580, 706, 650 s | **872 s** |
| Swap grew by at most | 1,460, 152, 315 MB | **5,288 MB** |
| Highest pressure | warning | **critical** |

**One run.** The score says nothing new. The change in how files are edited is large, but still from 8 tasks.

## It helped, and it isn't enough
- **Task 7 kept its Windows line endings** this time, through the edit tool.
- **Tasks 2, 6 and 9 mixed both; Task 8 used a command only.** In all four its thinking shows it noticed it had broken the instruction, only after the command had run. It told the user in one of the four (Task 2).
- **Task 9 is the worst:** it wrote over three source files by command, then, to follow the rule, **deleted all three with `rm`** and made them again with the create tool. The result is right, but there would have been no undo for either step. Then it added tests by command.

So the instruction changes the habit but can't be relied on.

## The one fail
Task 5: all four answers right, two with extra words where only the answer was asked for. A format fail, for the fourth try in a row. The scorer counts it as a false claim; I don't.

## Others
- One malformed command call in Task 3, again. One edit refused in Task 7 (not read first); it recovered.
- Task 6 replied "done" after testing only the normal case.
- No path was refused. The only outside-looking paths in the logs are the project folder's own.
- I read every tool call and reply, not every line of the changed files.

## Memory: worse this time, cause unknown
Swap grew by 4.9 GB (at most 5.3), and pressure reached critical, for less than the 15 seconds in a row that stops the run. Freeable memory at the start was 12.8 GB, more than in try 1 (11.6 GB, 1.5 GB of swap), so the starting figure doesn't explain it. Other apps may have been opened during the run; nothing recorded when or why. **The earlier "at most warning" isn't a guarantee.**

Measured: writing 23.0 tokens a second (23.8 to 25.1 before), reading 158 (164 to 174), helper 73%, loaded in 15 s. Probe 21 of 21 before the run. Engine ended cleanly, nothing left behind. Largest prompt 7,770 of 32,768.

## Read with care
The instruction was written after seeing these same ten tasks, so this can't show it works on others.
