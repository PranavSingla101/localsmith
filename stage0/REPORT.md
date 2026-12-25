# Stage 0 report (3 Dec 2026)

**Recommendation: go to Stage 1.** Every risky part held on this Mac (M5 MacBook Pro, 32 GB). Where it held only with a change, the change is already in the design. Nothing calls for stopping or for a different approach (a Linux virtual machine, Tauri, or bringing back code search).

| | What was proven | Real numbers | Design changed |
|---|---|---|---|
| **0.1 Sandbox** | Commands can't reach secrets, the network, `localhost`, other apps or other programs. Normal work runs | 58 of 58 attacks, 37 of 37 more, secrets 153 of 153, installs 76 of 76, `.env` switch 17 of 17, keeper 32 of 32 six times. One leak found and fixed (another program's environment) | Draft 7 rules; hard-link check; disk limit |
| **0.2 Engine** | `llama-server` runs on a private socket in its own sandbox, with the GPU, and can't reach the network or projects | Speed inside: reading 97–98%, writing 98–100%. Stops 0.24 s after a cut while writing, 0.34 s while reading (worst case about 2.8 s) | 512-token blocks |
| **0.3 Models** | Both models do real tasks with the plain tools, no code search | Unsloth Inkling-2-Mini UD-IQ3_XXS (llama.cpp) 8, 9, 8 of 10 (10 with commands that write files refused); Unsloth Qwen3.6-35B-A3B UD-IQ3_S (Ollama) 8, 6, 7. 1–3 mistaken calls per 10 tasks. False claims 4 of 30 (Inkling), 7 of 30 (Qwen) | Commands may not write files; edit tools instead |
| **0.4 Fake role markers** | A file can't pose as a system or user turn | Raw markers read as real: 60 of 60 and 32 of 33. After plain words + data label: 0 read as real, fake turns obeyed 0 of 5 (Inkling), 0 of 20 (Qwen) | Plain words `⟪…⟫` and a random end line |
| **0.5 Switching and memory** | Models load, unload and crash without leaving anything | 21 switches and 12 crashes: nothing left, memory back every time. Inkling peaks 13.5 GB resident against about 15 GB estimated. Keeping thinking: 9 of 10 against 6 of 10 | 8-bit context (−0.74 GB, same answers); cache off, 2 checkpoints; our own stop words |
| **0.6 Chat screen** | AppKit stays smooth with 1,000 messages streaming 30 tokens/s | 2 late frames in 5,076 at 120 Hz; keys on screen in 8.4 ms; app's own memory 74 MB (122 MB with window graphics) | Window graphics counted apart in the memory budget |
| **0.7 Browser** | The core can keep the agent to its own tabs and catch redirects | neo enforced nothing itself; page ids never reused; a script redirect showed only on the next call | Six changes: own page ids, site check before every call, schema pin, secret-field refusal, neo's notes stripped, network warning |
| **0.8 Saving files** | Saving by swap keeps every promise | 20,000 competing saves, none lost; 9 of 9 forced stops left old or new; iCloud-only files refused unless allowed; Documents asked once, kept across rebuilds | iCloud downloads off in the core; always signed with your certificate |
| **0.9 Dependencies** | Every licence allows an MIT app; nothing known affects us | 51 Rust libraries, all permissive, no known problems; llama.cpp and Ollama MIT, models Apache-2.0, neo AGPL (only talked to) | `--rpc` never used; Ollama network warning |

## Found on this Mac, outside Localsmith
- **Ollama (`*:11434`) and neo (`*:9010`) listen on every network address.** Any device on your network can reach them; neo holds your signed-in browser. Turning off network access in each app's settings would close this today.

## Still open, to settle in Stage 1
1. **Ollama's unload rule:** a killed reply always moves Qwen's expiry, so "ask if the expiry moved" would ask after every crash. Record the expiry per request instead.
2. **A reply stopped at "length"** should say whether the context or the reply limit stopped it.
3. **The Rust HTTP reader** must meet the stop times above (Stage 1.5).
4. **Known costs, accepted:** Swift packages don't build in the sandbox; tests that run `git init` or make a `package.json` in the temporary folder fail; an editor that writes after a task ends leaves its save in the undo copy for 24 hours; loading Inkling briefly reaches critical memory pressure when much else is open.

## How sure this is
Most results come from one to three runs on tasks I wrote, on one Mac. The model scores are close enough that luck matters: Inkling's 10 of 10 was one run. Your own tasks haven't been added, and the first real week of use (Stage 1's "chat with three models for a day") is the better test.

Every result is in [results/](results/README.md); the plan with each item is in [PLAN.md](../docs/PLAN.md), Stage 0.
