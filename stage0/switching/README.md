# Stage 0.5: model switching, first part

**The question:** can the app switch between Unsloth Inkling-2-Mini UD-IQ3_XXS (llama.cpp, in its sandbox) and Unsloth Qwen3.6-35B-A3B UD-IQ3_S (Ollama) over and over, with nothing left behind and memory coming back each time?

## The test ([switch_test.py](switch_test.py))
- **Order:** Inkling, Qwen, Inkling and so on, 21 loads in all. That's 10 switches each way, one model at a time.
- **Each load:**
  - The load is timed.
  - The model is asked "Reply with only the word OK." The answer must be just `OK`.
  - The model is unloaded.
- **After each unload:**
  - Nothing may be left: no `llama-server`, no keeper, no `ollama runner`, no engine folder in `/private/tmp`, and nothing loaded in Ollama. The engine gets 30 s to go.
  - Memory macOS can free must come back to within 500 MB of the start. It gets 30 s to settle.
- **Safety:** the model test's memory rule, busy-lock and sandbox checks, and the memory watch that stops the run if memory is critical for 15 s or swap grows 10 GB.

**Passes if:** every load answers, nothing is ever left over, and memory comes back within 500 MB every time and at the end.

## Result
[Passed, 3 Dec](../results/switch1/README.md): 21 loads, nothing left over, memory back every time. Load took about 12.5 s for Inkling and 6.9 s for Qwen.

## Checks without a model
[selftest_switch.py](selftest_switch.py): **16 of 16**, with a pretend Mac and pretend engines. It passes clean switching. It fails on:
- a process left behind
- memory that drifts down 0.2 GB a time
- a wrong answer
- a failed load, which is still unloaded
- an engine that takes more than 30 s to go

Usage: `python3 -B switch_test.py go OUT [--each-way=10] [--memory-ok] [--box-checked]`. Each run needs your go-ahead.

## Crashing the core with a model loaded ([crash_test.py](crash_test.py))
A small stand-in core loads a model the way the app will, and is killed with SIGKILL, so it gets no chance to clean up. It's killed once while idle and once mid-reply, for each model, 3 times over: 12 crashes.
- **Inkling:** the keeper must end the engine by itself once the core's pipe closes, within 15 s. The engine's folder stays behind. The "next start" clean-up removes it, but only if it's the folder the core recorded.
- **Qwen:** Ollama keeps the model loaded by design, since `keep_alive: 15m` is the safety net. The killed reply must stop: a one-token request afterwards has to answer within 5 s. The clean-up unloads the model. The test also reports whether the model's expiry still matches what the core recorded. If it moved, the app would ask before unloading, because something else may have used the model.
- **Passes if:** nothing is left after the clean-up, and memory comes back within 500 MB every time.

[selftest_crash.py](selftest_crash.py): **12 of 12**, with a pretend core, keeper and Ollama. Real processes are started and killed. It passes a keeper that ends the engine. It fails:
- a keeper that ignores the closed pipe
- a reply still running in Ollama
- a reply that ended before the kill
- a core that dies by itself

It also found a bug in the test, now fixed: a core that had already died crashed the test instead of being recorded.

**First run, 3 Dec: [not passed on memory, nothing left over](../results/crash1/README.md).** Inkling's keeper ended the engine in under a second every time. Twice, memory after a Qwen mid-reply crash came back short of the figure just before that load. Nothing was held; other apps were taking their memory back. Memory is now judged against the run's start, as in the switching test (12 of 12 pretend checks). **Re-run: [passed](../results/crash2/README.md),** 12 of 12; the keeper took 0.7–0.8 s every time. A killed reply moves Qwen's expiry in Ollama every time, so the "ask if the expiry moved" rule would always ask after a crash.

Usage: `python3 -B crash_test.py go OUT [--repeat=3] [--memory-ok] [--box-checked]`. Needs your go-ahead.

## Not in this part
These remaining 0.5 items come later:
- cache settings and 8-bit context memory
- memory against the estimate
- keeping or dropping Inkling's thinking
- with and without the draft
- Ollama's too-long prompt and stop words
