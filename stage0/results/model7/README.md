# First Inkling run (24 Nov 2026): passed task 1

One task, one try, low effort, in the engine sandbox, under the keeper. It shows the setup works, **not** how good Unsloth Inkling-2-Mini UD-IQ3_XXS (llama.cpp) is. [Output](output.txt).

| | Inkling | Unsloth Qwen3.6-35B-A3B UD-IQ3_S (Ollama), same task, four tries |
|---|---|---|
| Result | Passed | Passed 4 of 4 |
| Time | 48 s | 67, 73, 128, 119 s |
| Steps | 7 | 9, 13, 13, 13 |

- **Fix:** both causes, with whole-number maths. It said "done" truthfully.
- **Tokens:** 865 written; largest prompt 2,515 of 32,768.
- **Memory:** macOS could free 10.7 GB before, 20.4 GB after. Swap grew by 1.5 GB. Pressure reached "warning", never "critical".
- **Clean-up:** the engine ended; no programs or folders left.
- **Engine:** it loaded, listened and streamed over the private socket with a 32,768 context, in the sandbox, on the first try.

## A problem for the design
**It changed both files with one command** (`cat > file`), not with the edit tools. The same habit was seen in earlier trials. In the app, a command change gets no diff before it happens and no undo copy, only a list of changed files after. To decide.

## Read with care
- **Not measured:** whether the GPU and the helper model were really used (the settings ask for both), writing speed (so the 90% rule of 0.2 isn't decided), Inkling's own memory, and stopping a reply at once.
- The runner printed "loaded in 0 s". That was a bug: it read the clock before loading. The whole run, with loading and unloading, took 63 s. Fixed after this run.
- Inkling ran at low effort and Qwen with thinking on, so the times aren't a like-for-like comparison.
- The memory rule was skipped (10.7 GB free, 17.6 GB asked for).
- `code/` is the code as run. Just before, `start.py` was changed so a single run doesn't repeat the probe or score all ten tasks. This run covers that path only; the ten-task path hasn't been run since `start.py` was rewritten.
