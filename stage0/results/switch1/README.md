# Model switching, Inkling and Qwen, 10 times each way (3 Dec 2026): passed

[The test](../../switching/README.md): 21 loads, alternating Unsloth Inkling-2-Mini UD-IQ3_XXS (llama.cpp, in its sandbox) and Unsloth Qwen3.6-35B-A3B UD-IQ3_S (Ollama 0.40.18). It ran under the memory rule at your OK; 16.1 GB could be freed at the start. Raw files: [output.txt](output.txt), [results.json](results.json), [memory.csv](memory.csv).

| | Inkling (11 loads) | Qwen (10 loads) |
|---|---|---|
| Load, including the first reply | 11.5–13.4 s, typically 12.5 | 6.1–7.1 s, typically 6.9 |
| Answered `OK` | 11 of 11 | 10 of 10 |
| Unload until every process is gone | typically 0.4 s | typically 0.1 s |
| Left over afterwards | nothing | nothing |
| Memory macOS could free, loaded and unloaded | 2.6–4.4 GB, then 20.7–22.6 GB | 5.0–6.9 GB, then 20.7–22.6 GB |

**Passed.** After every unload there was no `llama-server`, keeper, `ollama runner` or engine folder left, and nothing stayed loaded in Ollama. Memory came straight back each time.

## Worth knowing
- **The 500 MB bar was easy here.** The run started with only 16.1 GB free. The first load pushed other apps' memory out, so afterwards 20–22 GB could be freed. The fairer check is drift: memory after each unload stayed between 20.7 and 22.6 GB from the first switch to the last (20.7, then 22.0 at the end). It did not creep down.
- **Pressure was critical for 1 second,** while Inkling was loading partway through (at 01:17:05). Swap grew 1.2 GB over the whole run.
- **The run took 242 s.**
- **The first load also checked the engine sandbox again,** and it held.
