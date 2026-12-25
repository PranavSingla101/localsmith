# First model try (24 Nov 2026): stopped before loading, not enough memory

**Unsloth Qwen3.6-35B-A3B UD-IQ3_S (Ollama) was not loaded, and no model has tried a task.**

| Check | Result |
|---|---|
| Another project's eval lock, models loaded in Ollama | None |
| Memory macOS can free (free, speculative, purgeable, cached files) | 10.2 GB |
| Needed: 14.58 GB file + 2.5 GB, plus 3 GB to spare | about 20 GB |
| Swap in use already | 3.5 GB |

The rule agreed beforehand was to stop without 3 GB to spare, so it stopped.

**What did run:** the sandbox and keeper inside the runner, with our own code only.

| Check | Result |
|---|---|
| One command (`echo`, exit 3) | Output and exit code came back right |
| Reading and writing outside the project | Both refused |
| Task 1's reference answer, scored in the sandbox | Passed |
| Doing nothing, scored in the sandbox | Failed, as it should |

Only Task 1's scoring was tried in the sandbox. Nothing was left behind.

**Not settled:** macOS's own tool says 76% of memory is "free", because it counts memory it can squeeze or move to disk. My rule doesn't count that. The rule may be too strict; a real load would show.
