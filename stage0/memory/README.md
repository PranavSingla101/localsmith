# Stage 0.5: Inkling's memory settings, against the estimate

**The questions:**
- How much memory does Unsloth Inkling-2-Mini UD-IQ3_XXS (llama.cpp) really take, against Backend 3's estimate of about 15 GB at most?
- What do a prompt cache, more checkpoints and 8-bit context memory change, in memory, speed and answers?

## The test ([memory_test.py](memory_test.py))
Four settings, one load each:

| Setting | Engine options |
|---|---|
| As designed | `--cache-ram 0 --ctx-checkpoints 2`, 16-bit context memory |
| Cache 1 GB | `--cache-ram 1024`: other chats kept ready in memory |
| 32 checkpoints | `--ctx-checkpoints 32`, llama.cpp's default |
| 8-bit context | `--cache-type-k q8_0 --cache-type-v q8_0` |

**The same work each time, at temperature 0:**
1. Chat A reads a list of 700 lockers, each holding a colour and an object, about 8,000–10,000 tokens. It answers 6 questions over 6 turns.
2. Chat B reads another list and answers 2 questions.
3. Chat A comes back for 2 more.

**Measured after every reply:**
- the engine's own memory: macOS `footprint` and its resident size
- what macOS can still free
- speed
- answers: right or not, and the same as "as designed" or not

**Also measured:** how much of chat A's prompt is reused when it comes back. Without a cache it must reread everything, about 50 s at 10k tokens.

This is a comparison, not a pass or fail. It flags any setting that takes more than the 15 GB estimate, and any with fewer right answers than "as designed".

## Result
[3 Dec](../results/memory1/README.md): every setting got all 10 right with the same answers. The engine peaked at 13.5 GB as designed, within the 15 GB estimate. 8-bit context saved 0.74 GB. The 1 GB cache and 32 checkpoints cost memory for no gain.

## Checks without a model
[selftest_memory.py](selftest_memory.py): **19 of 19**, with a pretend engine. It checks:
- the order of the work
- that the document is sent once per chat
- that a cache keeping chat A shows as reused
- that a setting over the estimate, or with fewer right answers, is flagged
- that each setting reaches the engine's command, replacing the default rather than being added twice
- that a never-used flag is refused

The engine settings now accept these Stage 0 changes (`engine_llama.arguments(..., override)`). The engine's own self-checks still pass, 44 of 44 and 153 of 153.

Usage: `python3 -B memory_test.py go OUT [--only=NAME,...] [--memory-ok] [--box-checked]`. Needs your go-ahead.
