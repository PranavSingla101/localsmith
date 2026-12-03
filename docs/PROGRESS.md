# Progress

Where the work stands. The plan and its ticks are in [PLAN.md](../PLAN.md); decisions in [DECISIONS.md](DECISIONS.md).

## Now

**Stage 1: chat app**, on branch `stage-1`. 1.1 (project setup) and 1.2 (message format) done, 3 Dec 2026; waiting for your OK before 1.3.

## Stage 1

| Item | State | Notes |
|---|---|---|
| 1.1 Project setup | Done, 3 Dec | Folders, docs, `make` commands, CI. Empty core and app build; 25 tests pass |
| 1.2 Message format | Done, 3 Dec | Rust and Swift types, one sample file tested by both, 1 MB limit, random input |
| 1.3 Core | Not started | |
| 1.4 Engines | Not started | |
| 1.5 Conversations | Not started | |
| 1.6 Screens | Not started | |

### Open points from Stage 0

From the [Stage 0 report](../stage0/REPORT.md):

1. Ollama's unload rule: record the expiry per request (1.4).
2. A "length" stop should say whether the context or the reply limit stopped it (1.5).
3. The Rust HTTP reader must stop within 1 s while writing and 5 s while reading (1.5).
4. Known costs, accepted: Swift packages don't build in the sandbox; tests that run `git init` or make a `package.json` in the temporary folder fail; an editor's late save stays in the undo copy for 24 hours; loading Inkling briefly reaches critical memory pressure.

## Numbers so far

| What | 3 Dec |
|---|---|
| Tests | Rust 14, Swift 12, scripts 23; all pass |
| Attack suite | 0 of 180 written |
| Rust libraries | 2 of 9 added (11 with what they bring) |
| `make ci` on this Mac | 10.5 s |
| App size | Swift program 92 KB, core 444 KB |

## Done

- Stage A, plan approved: 24 Nov 2026
- Stage B, mock-up approved: 24 Nov 2026
- Stage 0, go: 3 Dec 2026 ([report](../stage0/REPORT.md))
