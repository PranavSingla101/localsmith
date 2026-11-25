# Stop with the 512 block (25 Nov 2026): met, with a limit on what it shows

One load, **inside the sandbox only**, run once. [Code](code), [figures](result.json), [output](output.txt), [memory](memory.csv), [engine log](engine-log-inside.txt). Limits were written in `speed.py` before running. Compared with the inside run of [speed1](../speed1/README.md), which used the engine's default of 2,048.

| Test | Limit | 2,048 | 512 |
|---|---|---|---|
| Stop while writing | 1 s | 0.24 s | **0.24 to 0.26 s**: met |
| Stop while reading a long prompt | 5 s (my aim) | 7.8 s | **0.34 to 0.35 s**: met |
| Reading | 90% of 181.4 | 181.4 | **177.8** (98.0%): met |
| Writing | 90% of 18.7 | 18.7 | **18.3** (97.8%): met |

All nine replies were identical to speed1's, with the same helper guesses used.

## What 0.34 s does and doesn't show
- The test cuts 2 s after sending. A block now takes about 2.3 s, so the cut always fell near a block's end. The log agrees each time: cancel noted at once, 524 tokens read, let go 0.33 s later.
- **The worst case wasn't measured.** The log's gaps between blocks on the 2,007-token prompt are 2.4 to 2.8 s, so a cut just after a block starts should wait about that. That is an estimate, and still within 5 s.
- Cuts were in the first block only. Blocks deep in a long prompt may be slower.

## Speed
The 2% is for both reading and writing. Block size shouldn't change writing, and this run had warning-level memory pressure for 151 of 164 seconds, so I can't say the block caused it.

## Memory
Only 9.1 GB could be freed (14.6 GB + 3 GB wanted; run under the user's exception). During loading swap grew 4.2 GB in 3 s and pressure was **critical for 1 second**, then warning. It later fell to normal. At most +4.3 GB. Much like model12's spike.

## Clean-up
Probe 21 of 21 first. The keeper ended 1 program, clean. No engine, no Ollama model and no folders left. The shell reported exit 1 because its last command looked for leftover folders and found none; the test itself exited 0.

Before running: self-tests 17/17, 44/44 (one new check: the block size), 153/153. The one-load mode of `speed.py` (`--inside`) was not covered by them; I checked its comparison on speed1's figures.
