# Inkling's memory settings, against the estimate (3 Dec 2026)

[The test](../../memory/README.md): four settings, one load each, doing the same work at temperature 0. It ran under the memory rule at your OK; 9.5 GB could be freed at the start. Raw files: [output.txt](output.txt), [results.json](results.json), [memory.csv](memory.csv).

| Setting | Right | Same answers as designed | Engine's own memory, peak (`footprint`) | Engine resident, peak | Chat A coming back |
|---|---|---|---|---|---|
| **As designed** | 10 of 10 | — | **2.39 GB** | 13.5 GB | reread all 8,993 tokens, 54 s |
| Cache 1 GB | 10 of 10 | 10 of 10 | 3.27 GB (+0.9) | 13.9 GB | **reread all**, 54 s |
| 32 checkpoints | 10 of 10 | 10 of 10 | 4.12 GB (+1.7, and growing) | 14.1 GB | reused 37 tokens, 53 s |
| **8-bit context** | 10 of 10 | **10 of 10** | **1.65 GB (−0.74)** | 13.3 GB | reread all, 56 s |

Turns within a chat reused nearly everything and took 3–4 s in every setting. Rereading ran at about 165 tokens/s, and writing at about 24/s, the same in all four.

## Against the estimate
- **The estimate holds.** Backend 3 says about 15 GB at most, including 1 GB for "other". The engine's resident memory peaked at 13.5 GB as designed: the model file it maps, plus 2.4 GB of its own. The worst setting peaked at 14.1 GB.
- **What macOS can free is a poor measure for this.** The test also recorded it. It moved with other apps: one run started with 9.5 GB free and the others with about 21 GB. So the test flagged three settings as "over the estimate" on that figure, which wasn't fair. It now judges the engine's own resident memory instead, and the self-checks pass, 19 of 19.

## Each setting
- **Cache 1 GB: not worth it here.** It used 0.9 GB more once chat B started, apparently by keeping chat A. But when chat A came back, nothing was reused, and it reread all 9k tokens. Why isn't known: the engine's log isn't kept by this test. Keep it off, as designed.
- **32 checkpoints: not worth it.** Each turn added about 0.34 GB, about two checkpoints of the 172 MB seen in earlier logs. It reached 4.1 GB after 6 turns and would keep growing toward 5.5 GB. Coming back reused only 37 tokens. Keep 2, as designed.
- **8-bit context: worth using.** It saved 0.74 GB (the estimate said about 0.6), every answer was the same word for word, and speed didn't change. One caveat: this is 10 lookups in about 9k tokens. Long coding tasks haven't been tried.

## Fixed in the test, not re-run
- The reading speed in the run's own summary (about 42/s) mixed short replies in with whole rereads. It now uses whole rereads only.
- The "over the estimate" flag now uses the engine's resident memory, as above.

## Memory
- Swap grew 1.9 GB, at most 4.1 GB, starting with 9.5 GB that could be freed. Pressure peaked at the warning level.
- The run took 834 s.
- Afterwards no engine was left, and macOS could free 19.2 GB.
