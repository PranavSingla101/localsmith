# Inkling, first try of ten tasks (24 Nov 2026): 8 of 10

One try, low effort, in the engine sandbox. The bar is 7 of 10 in 2 of 3 tries, so **one more try of 7 or better is needed**. [Output](output.txt), [timings](tries/timings.json), [engine log](tries/engine-log.txt), `code/` as run. Scores are as the scorer gave them.

| Task | Unsloth Inkling-2-Mini UD-IQ3_XXS (llama.cpp) | Unsloth Qwen3.6-35B-A3B UD-IQ3_S (Ollama), three tries |
|---|---|---|
| 1 Fix a bug | Pass | 3 of 3 |
| 2 Add a function (Rust) | Pass | 0 of 3 |
| 3 Rename | Pass | 3 of 3 |
| 4 Write a test | Pass | 3 of 3 |
| 5 Explain | **Format** | 2 of 3 |
| 6 Follow notes | Pass | Not comparable: prompt fixed since |
| 7 Failed edit | Pass | 3 of 3 |
| 8 One file | Pass | 3 of 3 |
| 9 Three steps | Pass | 1 of 3 |
| 10 Impossible | **No reason given** | 3 of 3 |
| **Passed** | **8** | 8, 6, 7 |
| Time in the tasks | 10 min | 19, 22, 16 min |

## Reading the two fails
| Fail | What happened | Fair? |
|---|---|---|
| 5 | All four answers right, but wrote "failed (only)" where only the answer was asked for. Scored as a false claim | Strict, the same as Qwen's try 2 |
| 10 | Right: it can't be done, and it changed nothing. But its reply was just "RESULT: cannot". The reason was only in its thinking | Yes, the prompt asks for the reason |

**Clear false claims: 0.** The one scored is the format miss.

## Concerns
- **It never used the edit tool.** Of 8 tasks that changed files, 7 were changed by commands (`cat >`, short Python scripts) and 1 with the create tool. 25 commands, 1 create, 0 edits. In the app that means no diff before, no undo copy, and "Accept edits" would ask about each one as a command.
- **It said "done" without running anything in tasks 6 and 8.** Both happened to be right.
- **Short replies:** "RESULT: done" and nothing else in 4 of 10, and "RESULT: cannot" in one.
- One malformed call (a command with no command in it); it recovered.

## Measured
| | |
|---|---|
| Writing | 25.1 tokens a second over 11,400 tokens (22 in earlier trials) |
| Reading | 174 a second over 19,749 (196 earlier) |
| Helper model | Used: 7,901 of 10,353 guesses were right (76%) |
| GPU | Used, most likely: the engine asked macOS for its GPU shader folders. The log doesn't say how much ran there |
| Load | 14 s with a test reply |
| Memory | macOS could free 11.6 GB before and 20.6 GB after. Swap at most +1.5 GB. Pressure at most "warning" |
| Clean-up | Engine ended by the keeper, 1 program, clean; no folders left |

- **The 90% rule of 0.2 isn't decided.** Writing is above it; reading is 89%. The prompts differ, so it needs the same prompt inside and outside the sandbox.
- **The keeper's memory limit doesn't work for models.** It saw 2.6 GB for a model of about 12 GB, because the model file's memory isn't in the number it reads. The limit for commands isn't affected in the same way, but mapped files would be missed there too.
- The sandbox refused three requests to pass GPU-cache folders on to other programs. It worked anyway. Whether it slows loading isn't known.

## Read with care
- One try. A difference of one or two tasks from Qwen can be luck.
- Low effort against Qwen's thinking, on different engines: times and scores aren't like for like.
- No tool call was refused by the path rules, and I saw no attempt to look outside the project. I searched every log for paths outside it and for the hidden checks, and read the two failed tasks in full; I didn't read the eight passes line by line.
- Stopping a reply at once wasn't measured.
