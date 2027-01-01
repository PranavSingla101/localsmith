# The runner for the model test (Stage 0.3)

A throwaway program that lets a model work on [the ten tasks](../../evals/basic/README.md) and records what happened. **Unsloth Qwen3.6-35B-A3B UD-IQ3_S (Ollama), three tries: [8, 6 and 7 of 10](../results/model6/README.md)** (24 Nov).

| File | Job |
|---|---|
| [run.py](run.py) | The loop, the limits, and scoring |
| [tools.py](tools.py) | The model's 7 tools; checks every path |
| [box.py](box.py) | Runs commands in the sandbox, under the keeper. Refuses without a go-ahead |
| [keeper.rs](keeper.rs) | The keeper with limits, plus a report file |
| [start.py](start.py) | Checks memory and locks, loads a real model for one task, unloads it |
| [selftest_parts.py](selftest_parts.py) | The pretend model |
| [engine.py](engine.py) | Talks to Ollama on this Mac only; refuses cloud models |
| [selftest.py](selftest.py) | The pretend-model checks |
| [speed.py](speed.py) | Engine speed and Stop; checked by [selftest_speed.py](selftest_speed.py), 17 of 17 |

## Same as the design
- Tools: list, read, create, edit, delete, run a command, update tasks. No code search, no browser, no installs.
- Limits: 30 steps, same call 3 times, 5 broken replies in a row, 8 steps with nothing new, 2 minutes per command, 4,096 tokens per reply, and 2,048 tokens or 2 minutes of thinking.
- Context 32,768. Ollama is told not to cut long prompts.

## Different from the design
| Here | Why |
|---|---|
| Commands and ordinary edits are allowed without asking | Nobody is there to click. The project is a copy |
| Changing a control file is always denied | The same |
| Commands that plainly write files are refused, with a pointer to the edit tools | Unsloth Inkling-2-Mini UD-IQ3_XXS (llama.cpp) kept avoiding them. A nudge, not a limit |
| 15 minutes per task, not 60 | Enough for small tasks |
| Plain replace instead of swap-saving | It's a copy in a temporary folder |
| Deleted files go to the test's own folder | So your Trash isn't used |
| Thinking is counted by pieces of the reply | Ollama doesn't report thinking tokens while it streams |
| No counting before a prompt is sent | Ollama refuses a prompt that's too long |

## Pretend-model checks: 153 of 153, and 43 of 43 for Inkling's part (24 Nov)
Fixed replies we wrote, no model, no sandbox; commands "from the model" are never run.
- All ten reference answers pass through the tools, and doing nothing fails all ten.
- 27 reads, 14 creates and 5 deletes it must refuse, and 6 commands.
- Every limit stops it. Calls written as text aren't run.
- 15 commands that write files are refused, and 13 harmless ones aren't.
- A pretend Ollama checks the settings sent, the thinking limit, and refusing cloud models.

**They found one bug:** reading a folder crashed the runner. Fixed.
**Found while writing:** the scorer could have written through a link a model left behind. It now refuses links, and two checks cover it.

## Not done
- **Switching off each protection to see that a check notices.** The command was denied. So it's not shown that every check can fail.
- Whether Ollama really refuses long prompts. (Tool calls and thinking arrived as expected.)
- Inkling: its engine part is written ([engine_llama.py](engine_llama.py), rules in [engine.sb](engine.sb)) and passed 44 of 44 checks with a pretend engine ([selftest_llama.py](selftest_llama.py)). The checks found one bug: a failed start left its private folder behind. Fixed. The sandbox probe [held, 21 of 21](../results/engine1/README.md), and Inkling, three tries: [8, 9 and 8 of 10](../results/model10/README.md), and one with a stronger edit-tool instruction: [9 of 10](../results/model11/README.md), then with file-writing commands refused: [10 of 10](../results/model12/README.md). [Speed and Stop](../results/speed1/README.md): 97% and 100% of the speed outside the sandbox; Stop in 0.24 s while writing, 7.8 s while reading; with a 512 block, [0.34 s](../results/speed2/README.md) (worst case estimated at 2.4 to 2.8 s). Not measured: its real memory.
- A model's code could, in theory, read a hidden check while it runs. Read the logs before trusting a pass.
