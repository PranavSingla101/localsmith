# Progress

Where the work stands. The plan and its ticks are in [PLAN.md](../PLAN.md); decisions in [DECISIONS.md](DECISIONS.md).

## Now

**Stage 1: chat app**, on branch `stage-1`. 1.1 to 1.3 done, 3 Dec 2026. 1.4 (engines) done and committed, 4 Dec. 1.5 (conversations) started: its first item, the prompt and fake role markers, done and committed 4 Dec. Its second, streaming and Stop, done and committed 6 Dec. Its third, per-chat model and effort, switching and queue, done 6 Dec with a real switch; not committed.

## Stage 1

| Item | State | Notes |
|---|---|---|
| 1.1 Project setup | Done, 3 Dec | Folders, docs, `make` commands, CI. Empty core and app build; 25 tests pass |
| 1.2 Message format | Done, 3 Dec | Rust and Swift types, one sample file tested by both, 1 MB limit, random input |
| 1.3 Core | Done, 3 Dec | Start, pipe, one copy, crash handling, keeper, database, activity log; the app starts the core |
| 1.4 Engines | Done, 4 Dec (not committed) | Interface, fake engine, llama.cpp, Ollama, finding models, fit check, busy files, idle unload, attack group I (10 of 10). Real check: Inkling and Gemma 4 12B loaded, tested and unloaded |
| 1.5 Conversations | Done, 6 Dec (last item not committed) | Prompt and markers done (attack group G 6 of 12). Streaming, thinking and Stop done: the worker, saving every second, reply limits; real Stop within 10 ms while writing and while reading. Per-chat effort, switching with a divider, queue oldest first; a real chat switched Gemma → Inkling → Gemma and kept its conversation |
| 1.6 Screens | Not started | |

### Open points from Stage 0

From the [Stage 0 report](../stage0/REPORT.md):

1. ~~Ollama's unload rule: record the expiry per request (1.4).~~ Done, 3 Dec.
2. ~~A "length" stop should say whether the context or the reply limit stopped it (1.5).~~ Done, 5 Dec: always the reply limit, since a prompt is sent only with room for a whole reply.
3. ~~The Rust HTTP reader must stop within 1 s while writing and 5 s while reading (1.5).~~ Done, 6 Dec: within 10 ms both ways with Inkling; the next reply came back in 4.7 s.
4. Known costs, accepted: Swift packages don't build in the sandbox; tests that run `git init` or make a `package.json` in the temporary folder fail; an editor's late save stays in the undo copy for 24 hours; loading Inkling briefly reaches critical memory pressure.

## Numbers so far

| What | 3 Dec |
|---|---|
| Tests | Rust 84 (67 unit, 17 through the built core), Swift 15, scripts 23; all pass |
| Attack suite | 10 of 180 written (group I), 10 pass |
| Rules checked by removing them | 12 of 12 engine rules: a test fails when each is taken out |
| Rust libraries | 7 of 9 added (38 with what they bring) |
| `make ci` on this Mac | 23.7 s (the keeper's forced-stop test alone is 5 s) |
| App size | Swift program 572 KB, core 3.0 MB (SQLite inside) |
| Core start to first answer | 3.2 ms median, release build |
| Model list, this Mac | 7 models (1 llama.cpp, 6 Ollama), the cloud entry dropped; 469 ms the first time (Inkling's 12 MB header), 53 ms after |
| Fake engine in the sandbox | ready in 1.2 s (0.3 s of it the fake's own wait), unloaded in 28 ms |
| Inkling's memory estimate | 14.2 GB (13.24 GiB), as Backend 3 section 4 says |
| Inkling, real | Ready and tested in 10.3 s; 20.8 tokens/s; about 13.3 GB; pressure warning for ~3 s, never critical; swap +481 MB; nothing left after unload |
| Stop with Inkling, real (6 Dec) | Writing and reading: task ended within 10 ms of Stop; next reply 4.7 s, 62 of 68 tokens reused. Loaded with your yes in 11.5 s; lowest free memory 19%, swap 0 → 1.05 GB |
| Switch, real (6 Dec) | Gemma 4 12B → Inkling → Gemma in one chat: each kept the word it was given; replies 5.9, 7.5 and 3.8 s; Inkling loaded with your yes in 12.1 s; lowest free memory 26%; swap unchanged; nothing left loaded |
| Gemma 4 12B on Ollama, real | Ready in 5.1 s (2.7 s cached); 7.65 GB, fully on the GPU, 32k; no swap growth; unloaded |

## Done

- Stage A, plan approved: 24 Nov 2026
- Stage B, mock-up approved: 24 Nov 2026
- Stage 0, go: 3 Dec 2026 ([report](../stage0/REPORT.md))
