# Crashing the core with a model loaded (3 Dec 2026): not passed on memory; nothing left over

[The test](../../switching/README.md): a stand-in core loaded a model, was killed with SIGKILL while idle or mid-reply, and a "next start" clean-up ran. That's 12 crashes over both models. It ran under the memory rule at your OK. Raw files: [output.txt](output.txt), [results.json](results.json), [memory.csv](memory.csv).

| | Unsloth Inkling-2-Mini UD-IQ3_XXS (llama.cpp) (6 crashes) | Unsloth Qwen3.6-35B-A3B UD-IQ3_S (Ollama) (6 crashes) |
|---|---|---|
| Killed mid-reply | 3 times, mid-reply each time | 3 times, mid-reply each time |
| Engine gone after the crash | **by itself, in 0.7–0.8 s** (the keeper) | stays loaded, as designed |
| Killed reply stopped | yes: the engine is gone | yes: a one-token request answered in 0.1 s |
| Recorded folder removed by the clean-up | 6 of 6 | — |
| Expiry still as the core recorded it | — | idle 3 of 3; **after a reply, 0 of 3** |
| Anything left after the clean-up | nothing | nothing |
| Memory back within 30 s | 6 of 6 | **4 of 6** |

**Not passed on the memory check.** The two misses were both Qwen mid-reply crashes. Memory came back to 18.4 GB and 19.1 GB, against 21.9 GB and 21.5 GB just before those loads.

**Nothing was being held:**
- There was no `ollama runner` left, and Ollama's own server was using 24 MB.
- After the first miss, the next crash's figures were back at 21 GB.
- At the start, macOS could free about 18 GB. After the run it could free 19.1 GB, and a few minutes later 17.5 GB, as other apps took their memory back.

The test measured each crash against memory right before that load. That figure is inflated after earlier loads have pushed other apps out. The switching test measured against the run's start instead, which is the fairer bar.

## Worth knowing
- **The keeper works with a real model:** Inkling's engine was gone in under a second after every crash, mid-reply included.
- **A killed reply moves Qwen's expiry** in Ollama, every time (3 of 3). The design says the app asks before unloading a model whose expiry moved, because something else may have used it. So after a mid-reply crash, the app would always ask. That rule needs changing. One option: the core records the expiry after starting each request, not only after loading.
- Swap didn't grow, and pressure peaked at the warning level. The run took 206 s.
