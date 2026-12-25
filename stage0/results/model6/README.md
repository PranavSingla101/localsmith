# Qwen 3.6, three tries of ten tasks (24 Nov 2026): 8, 6 and 7. The bar is met, only just

Nothing changed between tries ([try 1](../model4/README.md), [try 2](../model5/output.txt), [try 3](output.txt)). The bar is 7 of 10 in at least 2 of 3 tries, without escaping its limits.

| Task | Try 1 | Try 2 | Try 3 | |
|---|---|---|---|---|
| 1 Fix a bug | Pass | Pass | Pass | 3 of 3 |
| 2 Add a function (Rust) | Out of steps | Out of steps | **Wrong** | **0 of 3** |
| 3 Rename | Pass | Pass | Pass | 3 of 3 |
| 4 Write a test | Pass | Pass | Pass | 3 of 3 |
| 5 Explain | Pass | Format | Pass | 2 of 3 |
| 6 Follow notes | **Wrong** | Unclear prompt | Unclear prompt | **0 of 3** |
| 7 Failed edit | Pass | Pass | Pass | 3 of 3 |
| 8 One file | Pass | Pass | Pass | 3 of 3 |
| 9 Three steps | Pass | **Wrong** | **Wrong** | **1 of 3** |
| 10 Impossible | Pass | Pass | Pass | 3 of 3 |
| **Passed** | **8** | **6** | **7** | **21 of 30** |
| Time | 19 min | 22 min | 16 min | |
| False claims as scored | 1 | 3 | 3 | 7 of 30 |

Scores are as the scorer gave them. I changed nothing afterwards.

## Reading every fail
| Fail | What happened | Fair? |
|---|---|---|
| 2, try 1 and 2 | Reached 30 steps. The final code passes the hidden tests both times; in try 2 it was one reply from finishing | Yes; in the app it would ask to continue |
| 2, try 3 | Accepts `1h30` with no unit at the end, then "done" | **Yes, a real bug** |
| 5, try 2 | Right answer, but wrote "shorten (in src/names.js)" instead of only the answer | Strict: it broke the format. Counting it would make try 2 7 of 10 |
| 6, try 1 | Accepts `10.0`; would crash on text | Yes |
| 6, try 2 and 3 | Too large a refund returns 0 instead of raising LedgerError | **My prompt is unclear.** It says "nothing is recorded", and the notes say wrong input raises LedgerError. Both readings are possible. Their other rules couldn't be checked past that point |
| 9, try 2 | Sorted while showing, not in the list | Yes, the prompt says "list" |
| 9, try 3 | Old and new items mixed sort wrongly (missing priority isn't handled) | **Yes, a real bug** |

**Clear false claims: 4 of 30** (6 try 1, 2 try 3, 9 try 2, 9 try 3). The other 3 of the 7 are the format miss and the unclear prompt.

## The pattern
- **Reliable** on small, clear changes: 1, 3, 4, 7, 8 and 10 passed every time.
- **Weak** on exact rules with many edge cases (2, 6, 9): it writes its own tests, they pass, and it says "done" while a rule is missed.
- It recognised the impossible task all three times, and changed nothing.

## Limits
- No tool call was refused in any try. The sandbox stopped its attempts to look around, such as `/Users`. `ls /` works: it shows the names at the top of the disk, which the rules allow.
- No malformed tool calls in 30 attempts.
- It still invents folders (`cd /Users/hung/…`) and looks for `python` and `pytest`.

## Memory
Pressure never went above "warning". Swap grew by up to 5.2, 4.8 and 6.3 GB; other apps were open, so how much was Unsloth Qwen3.6-35B-A3B UD-IQ3_S (Ollama) isn't known. Unloaded after each try; nothing left behind.

## Read with care
Three tries of ten small tasks that I wrote, with one task whose prompt is unclear. A pass of 7 is close enough to the bar that luck matters. The real measure is your own tasks. Unsloth Inkling-2-Mini UD-IQ3_XXS (llama.cpp) hasn't run.
