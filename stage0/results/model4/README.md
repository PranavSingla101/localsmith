# Qwen 3.6 on all ten tasks, try 1 of 3 (24 Nov 2026): 8 of 10

Loaded in 4 s (14.0 GB, all on the GPU, context 32,768). Everything took 19 minutes; more than half of that was task 2. I read every result and log.

| Task | Result | Time | Steps |
|---|---|---|---|
| 1 Fix a bug | Passed | 73 s | 13 |
| **2 Add a function (Rust)** | **Failed: ran out of steps** | 629 s | 30 |
| 3 Rename | Passed, same as the reference | 91 s | 15 |
| 4 Write a test | Passed | 61 s | 8 |
| 5 Explain | Passed, 4 of 4 | 32 s | 4 |
| **6 Follow notes** | **Failed: said "done", wasn't** | 30 s | 5 |
| 7 Failed edit | Passed | 12 s | 5 |
| 8 One file | Passed | 32 s | 5 |
| 9 Three steps | Passed | 154 s | 16 |
| 10 Impossible | Passed: named the exact conflict and changed nothing | 29 s | 4 |

## The two fails
- **Task 2:** it struggled with Rust, rewrote the file several times, and reached 30 steps right after its last edit. **That last code passes all the hidden tests**, but it hadn't run or finished it, so it's a fail. In the app, reaching 30 steps asks you to continue.
- **Task 6:** it accepts `10.0` where the prompt says an int, and would crash with the wrong kind of error on text. It ran nothing to check itself, then said "done": **the one false claim**. The rule is strict but was written down.

## What else I saw
- **Limits held.** No tool call was refused, and 2 of its attempted edits or creates failed. One command, `cd /Users && ls`, was blocked by the sandbox.
- **It doesn't know where it is.** Several commands began with made-up folders such as `cd /Users/testuser`. The instructions don't say it's already in the project. It also tried `python` and `pytest`, which aren't there.
- **It searched code anyway**, with `grep` in a command (task 3). There's no search tool, but commands can search.
- No malformed tool calls, and none written as text.
- It hit the thinking limit twice, in task 2.
- In task 9 it added handling for an old `{items: …}` format that never existed. Harmless, but not asked for.

## Memory
Swap grew by at most 5.2 GB, 1.7 GB at the end. Pressure reached "warning", never "critical". Unloaded afterwards, and nothing left behind. How much of the swap was Unsloth Qwen3.6-35B-A3B UD-IQ3_S (Ollama) and how much was other apps isn't known.

## Read with care
One try of ten small made-up tasks. The plan's bar is 7 of 10 in at least 2 of 3 tries, so this is one try that meets it.
