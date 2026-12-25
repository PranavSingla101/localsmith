# First real model run (24 Nov 2026): Qwen 3.6 passed task 1

One task, one try. It shows the setup works, **not** how good Unsloth Qwen3.6-35B-A3B UD-IQ3_S (Ollama) is.

| | |
|---|---|
| Result | **Passed**: found both causes, fixed them, said "done" truthfully |
| Time | 67 s, 9 steps, 15 tool calls (0 wrong, 0 refused, 0 failed edits) |
| Tokens | 2,745 written; largest prompt 2,535 of 32,768 |
| Commands | 3, in the sandbox. Two failed because `python` and `pytest` weren't there; the third ran the tests |
| Load | 6 s, 14.4 GB, all on the GPU, context 32,768 |
| Memory | macOS could free 11.4 GB before, 2.6 GB during, 18.6 GB after unloading. Swap grew by 1.0 GB. Pressure reached "warning", never "critical" |
| Clean-up | Unloaded; no programs or folders left |

**My memory rule was too strict.** It would have refused a load that worked. The estimate was 17.1 GB and the real figure 14.4 GB, with this short prompt. A long prompt could use more.

## Read with care
- The fix uses ordinary decimals (`math.floor(x / 100 + 0.5)`), not whole-number maths. It's right for realistic prices; my hidden checks don't try huge totals that would break it. I'd count it as a pass.
- It read two files again that it had just edited (2 of 7 reads).
- **A flaw in my setup:** `python3` in the sandbox is Apple's old 3.9, not your Homebrew one, because of the order of folders in `PATH`. Task 3's code needs a newer one, so Qwen's own test runs there would fail unfairly. To fix before running more tasks.
- Only Task 1's scoring has been tried in the sandbox.
- The first start of this run stopped at once, because I forgot to pass the switch you'd allowed (`output-not-started.txt`). Nothing had run or loaded.
