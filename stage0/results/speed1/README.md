# Engine speed and Stop (25 Nov 2026): speed met, Stop partly

The last two tests of 0.2, run once. [Code](code), [figures](result.json), [output](output.txt), [memory](memory.csv). The limits were written in `speed.py` before running.

| Test | Limit | Result |
|---|---|---|
| Reading, inside against outside the sandbox | 90% | **97.1%** (181.4 and 186.9 tokens a second): met |
| Writing | 90% | **100%** (18.7 and 18.7): met |
| Stop while writing | Free within 1 s | **0.24 s**, three times: met |
| Stop while reading a long prompt | 5 s (my aim) | **7.8 s**, three times: **not met** |

## Speed
- Three prompts, three rounds each side. Temperature 0, fixed seed, nothing reused. **Every reply was identical inside and outside**, so both did the same work.
- The reading gap is mostly the first round inside (191.6, and 35.8 on the short code prompt). Rounds 2 and 3 were within 0.6% on the long prompt. Inside ran first, so this may be warming up rather than the sandbox. There was one load of each, so I can't separate the two.
- 18.7 is below the 23 to 25 in the task runs: these prompts are prose and short code, and the helper's guesses were used 40 to 49% of the time, against 73 to 77%.
- The plan's words are "90% of its earlier speed". Earlier figures used other prompts, so I compared inside with outside.

## Stop
The log shows what happens. The engine notes the cut at once each time. While writing it lets go 0.12 s later. While reading it **finishes a block of 2,048 tokens first** (about 10 s at 206 a second, 2 s of which had passed). The next message waits for that.

**Proposed, not tested:** `--batch-size 512`, so a block is about 2.5 s. It may read a little slower.

## Limits
- The second load ran **without the sandbox**: same checked engine and arguments, offline, private socket, fixed prompts, no tools. Nothing blocked its network or file access, and I didn't watch either.
- The keeper finds programs by their sandbox mark, so it couldn't see that one (0 programs in its report). It ended it as the program it had started. I checked by name afterwards: nothing left.
- Short prompts only, up to 2,007 tokens. Stop was tested inside the sandbox only.

Probe 21 of 21 first. Swap grew by at most 106 MB, pressure at most "warning", loaded in 13 s and 6 s, with 14.3 and 20.4 GB freeable.

**Found while writing:** nothing in the engine. `selftest_speed.py` has 17 checks, including an engine that ignores the cut, which must fail and does.
