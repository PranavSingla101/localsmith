# Stage 0.5: model switching, first part

**The question:** can the app switch between Inkling (llama.cpp, in its sandbox) and Qwen (Ollama) over and over, with nothing left behind and memory coming back each time?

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

## Not in this part
These remaining 0.5 items come later:
- cache settings and 8-bit context memory
- memory against the estimate
- keeping or dropping Inkling's thinking
- with and without the draft
- Ollama's too-long prompt and stop words
- crashing the core with a model loaded
