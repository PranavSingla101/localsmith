# Crashing the core with a model loaded, re-run (3 Dec 2026): passed

The same 12 crashes as [the first run](../crash1/README.md). Memory is now judged against the run's start, as in the switching test. It ran under the memory rule at your OK. Raw files: [output.txt](output.txt), [results.json](results.json), [memory.csv](memory.csv).

| | Unsloth Inkling-2-Mini UD-IQ3_XXS (llama.cpp) (6 crashes) | Unsloth Qwen3.6-35B-A3B UD-IQ3_S (Ollama) (6 crashes) |
|---|---|---|
| Killed mid-reply | 3 of 3 | 3 of 3 |
| Engine gone after the crash | **by itself, in 0.7–0.8 s** (the keeper) | stays loaded, as designed |
| Killed reply stopped | yes | yes: a one-token request answered in 0.1 s |
| Expiry still as the core recorded it | — | idle 3 of 3; **after a reply, 0 of 3** |
| Left after the clean-up | nothing | nothing |
| Memory after the clean-up | 19.6–21.3 GB | 20.8–21.6 GB |

**Passed.** The keeper ended Inkling's engine after every crash, mid-reply included. Qwen's killed reply stopped, and the clean-up left nothing behind.

## Worth knowing
- **The memory bar was easy here.** The run started with only 12.5 GB free, so "back within 500 MB of the start" was met with room to spare. The fairer check is drift: after every crash, memory came back to 19.6–21.6 GB, with no downward trend. This time the three Qwen mid-reply crashes came back within 0.7 GB of the figure just before each load. In the first run, two of them fell 2.4–3.5 GB short of that figure.
- **A killed reply moves Qwen's expiry every time** (3 of 3, as in the first run), so the design's "ask if the expiry moved" rule would always ask after a mid-reply crash. It needs changing, for example by recording the expiry after starting each request.
- Swap grew 0.75 GB, and pressure peaked at the warning level. The run took 147 s.
