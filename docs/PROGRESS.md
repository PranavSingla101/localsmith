# Progress

Where the work stands. The plan and its ticks are in [PLAN.md](PLAN.md); decisions in [DECISIONS.md](DECISIONS.md).

## Now

**Stages 1 to 6 are built and in `main`.** Work goes on in `stage-7`, merged into `main` when you say so.

**Stage 7, daily use**, started 17 Dec. The table below has what's been built. Left: your two weeks of use on real projects in git.

**Stage 8, open source**, has begun early, at your request. Done on 23 Dec: README with screenshots, MIT licence, security policy, a secret check of every commit, other projects' names taken out of the files, and a build from a fresh copy on this Mac. On 25 Dec: the [contribution guide](../CONTRIBUTING.md). On 1 Jan 2027: an engine that comes with the app. Left before Stage 8 is done: setup and model downloads for others, credits for the code inside the engine, a try on someone else's Mac, and an outside review of the Guard. The repo has been public since 23 Dec.

**Checks by hand still open from earlier stages**

- Stage 1: three models for a day, and VoiceOver.
- Stage 4: a small real feature in a copied project; 4.3, 4.5 and the install card.
- Stage 5: a week of opening Mission Control each morning.

## Stage 7

| Step | State | Notes |
|---|---|---|
| Export and delete-everything (F23) | Built, 17 Dec | Export now has commands whole with how they ended, edits as diffs and check lines; what a step read isn't in it. Settings, Data shows storage by part, says when FileVault is off or unknown, and exports or clears the activity log. Found and fixed: delete-everything refused a data folder holding `work`, which every command makes, and "Show older" skipped log lines that shared a second with a page's last one. |
| Code search, sandbox limits, Node, kept reasons | Built, 22 Dec | `search_files`; the model told what commands can't do; an offer to add Node; why a task failed kept under your message. Search with Unsloth Qwen4-35B-A3B UD-Q2_K_XL (llama.cpp, 32k), 22 Dec: 22 of 24 answers right, then 24 of 24 after it was made to name the files it skips and say when capitals were ignored ([result](../evals/search/RESULT.md)) |
| Typing "undo" | Built, 23 Dec | Opens the app's own Undo instead of going to the model; the model is told it can't undo, and when you did |
| Faster clicks | Built, 23 Dec | A sidebar row opens as the button goes down, not up; row heights are kept, so chats draw in about 65 to 135 ms from the press, from 175 to 285 (benchmark, a copy of the real chats, button held 100 ms); a chat opens at its newest message; rows show the pointer |
| Simpler Mission Control | Built, 23 Dec | Seen tasks and empty facts are gone; new look; read again when you come back to the app |
| Open in Browser | Built, 23 Dec | Web pages open from their step and the Files panel, by your click only |
| Clean chat, fairer commands | Built, 23 Dec | From building a small project, Spendwise, with Unsloth Inkling-2-Mini UD-IQ3_XXS (llama.cpp): long commands fold, everyday chains aren't red, heredocs aren't misread, and a long command shows whole before Allow |
| Batch 2: help for the model | First part built, 24 Dec | A failed edit shows the closest lines; a syntax check after each edit; a look over the project at a chat's start; search in some files only; a score follows its model file; the model is told which Python there is, and not to cut test output. `search_files` takes patterns. A failed check shows the model its first error too. Core 682 tests less 17 run by hand, app 241, attack suite 276 of 276. Unsloth Qwen4-35B-A3B UD-Q2_K_XL (llama.cpp, 32k) on Stage 0's ten tasks: 9, 9 and 9, against 10, 8, 10, 9 and 9 before, so no gain shows ([notes](../evals/README.md)). Temperature 0.6 now used for that build: the same tasks in about a fifth less time (25 Dec). 64k context and MLX not taken. Held-out tasks, 25 Dec: 14 of 20 in 59 minutes with 5 false "done"s, against 15 in 84 minutes with 2 before batch 2, so no gain in being right shows. Keys are hidden before a file, page or parser's answer is cut (25 Dec), with 4 more core tests, 3 of them attack tests. Not yet: a real run of the failed check's first error. A [review step](../evals/README.md#review-step) mended 1 of 7 wrong results (25 Dec), so it isn't kept. Nor is high effort (7 of 12, against 8 at low). Qwen 4's speed-up helper is on when it fits: writing is 27 to 30% faster, and the ten tasks took 12% less time, with 24 of 30 right against 26 without it. [Eight harder practice tasks](../evals/hard/README.md): 5 of 8 |
| Batch 1: gaps against the rules, and held-out tasks | Built, 24 Dec | The `.env` switch, the list of always-allowed commands, Allow and Deny for changed tests, summarising before a smaller model, tool descriptions in the context ring, and 20 new tasks in [evals/held](../evals/held/README.md). Core 660 tests, app 241, attack suite 269 of 269. Unsloth Qwen4-35B-A3B UD-Q2_K_XL (llama.cpp, 32k) got 8 of 20 on them in one try, and 15 of 20 after two fixes it led to: `cargo test` can link in the sandbox, and the ring uses the engine's own count. Removals of the 28 new or moved rules: 27 caught; the miss (answering an older task's tests) got a test and is now caught. The 5 rules from the two fixes: 5 of 5 caught. The other 880 weren't rerun. The ring's count equalled the engine's on all 20. Tried by hand in the app with a scripted stand-in for the model: all five screens work, and three display faults were found and fixed. Not yet: Inkling 2 Mini on the new tasks, or these screens with a real model |
| Fairer result line, reasons for blocks | Built, 23 Dec | Tests the model ran show as passed or not, from their own exit code even when piped; a failed or blocked step says why |
| Clearer, quicker panels | Built, 23 Dec | Lines meet, replies no longer lose their last lines, coloured code, and files open as the button goes down. Opening Files beside 60 messages: 89 ms to about 40 |
| An engine that comes with the app (8.4) | Built, 1 Jan 2027 | One official llama.cpp build, checked against a fingerprint in the core and used only while you haven't chosen your own. Unsloth Qwen4-35B-A3B UD-Q2_K_XL (llama.cpp official build 13880, 32k) got 9 of 10 tasks on it in one run, slower than on Unsloth's engine; not timed side by side. Not tried on another Mac |
| A first run that works on another Mac | Built, 31 Dec | The test scores come with the app, and new chats use a model that's on the Mac. With none, the message isn't lost and the app says what to do. Untested models get 32k when the Mac has the memory. Not tried on someone else's Mac yet |
| Tidier screens | Built, 31 Dec | Red and green edits on an approval card that fits its text; "Check passed" said once; Copy on replies and code; a waiting task listed once in Mission Control. Drawn to pictures and looked at; not yet tried by hand in the app |
| The model's line says what sending will do | Built, 31 Dec | Loaded, loading, loads when you send, or no room, with a warning before you send and the failure said once. Chats follow a model whose name changed. Drawn to pictures and looked at; not yet tried by hand |
| Closing and quitting | Built, 31 Dec | Closing the window leaves tasks running; quitting asks first if one would stop (D19, D20). Tried by hand in a separate copy with a pretend model: a task went on with the window closed, the window came back, Cancel kept the task, Quit stopped it |
| Fairer marking, tidier folders, docs checked | Done, 1 Jan 2027 | Task 5 of the ten is marked on its facts, and the saved runs scored again. The ten tasks, their scorer and its sandbox moved from `stage0/` to [evals](../evals/README.md), and the mock-up to `docs/`. The docs were checked against the code; parts of the design that aren't built now say so |
| Two weeks of daily use | Not started | Yours |

## Stage 6

| Item | State | Notes |
|---|---|---|
| 6.1 Connect five tools, refuse changed ones | Built in the core, 16 Dec | `chat.browse`; the five tools' names and arguments compared with Stage 0.7's; a change keeps Browser off until you accept exactly what was shown; a warning when neo listens on the network. Real neo 0.0.104: all five match. Tests: 477 core, 150 app; attack group H 7 of 16. Rule removals: 20 of 20 caught. Not in the app yet |
| 6.2 Address, redirect and private-network rules | Built in the core, 16 Dec | `Browser` in `browser.rs`: strict addresses, no private networks, own tabs only, the site checked before and after each read, neo's own words dropped. Real neo: redirects stopped 3 of 3, all its tabs closed. Tests: 493 core, 150 app; attack group H 20, past the 16 planned. Rule removals: 34 of 34 caught, 2 of them after adding tests. Not used by the model yet |
| 6.3 Approvals for sites, addresses, clicks and typing | Built, 16 Dec | Eight `web_*` tools for the model, each through the Guard; the Browser switch, label and cards in the app. Real neo: 3 of 3. No real model has used it, and the screens weren't tried by hand. Rule removals 51 of 51 caught, after tests were added for four no test noticed; attack suite 231 passed, 0 failed (H 44). |
| 6.4 Secret and private-data rules | Built, 16 Dec | Keys, cards, bank and ID numbers are never typed into a page or put in an address the model made up; a Recents chat with an attached file asks every time. Rule removals 12 of 12 caught; attack suite 234 passed, 0 failed (H 47). |
| 6.5 Quote checking | Built, 17 Dec | Each quote in an answer is looked for on the pages read; ones not found show in red on the evidence line. Rule removals 20 of 20 caught, 5 of them after adding tests; attack suite 239 passed, 0 failed (H 52). |
| 6.6 Attack group H | Built, 17 Dec | Every browser rule matched to a test, eight added. They found three rules the code didn't keep (downloads, account settings, neo's error words), now fixed. Rule removals 13 of 13 caught; attack suite 247 passed, 0 failed (H 60). Real neo not rerun: its tool port was closed. |
| 6.7 Real models | Done, 17 Dec | Unsloth Qwen3.6-35B-A3B UD-IQ3_S (Ollama) and Unsloth Inkling-2-Mini UD-IQ3_XXS (llama.cpp) on three read-only tasks, three runs each: every fact right in 7 and 8 of 9 tasks, right and fully quoted in 2 and 3 of 9. F22 changed to judge the app only. A page can now be read from letter 0. [Result](../evals/browser/RESULT.md) |

## Stage 5

| Item | State | Notes |
|---|---|---|
| 5.1 Facts from the core and read-only git | Built, 14 Dec | `mission.get` and the `mission` event; git in a sandbox that can't write the project. 20 projects open under 1 s; reading all again takes 7.0 s in the background. Removals: 5 caught, 5 second layers. Not in the app yet (5.4) |
| 5.2 Project notes | Built, 15 Dec | `PROGRESS.md`, `TASKS.md`, `TODO.md`, `BOARD.md` (top and `docs/`): open items, first open item with file and line, items waiting on you, written dates, and conflicts (notes a day older than the last commit; done in one file, open in another). Read safely, never given to the model. Removals: 10 of 10 caught |
| 5.3 Importance rules | Built, 15 Dec | Fixed order: approvals, failed, your notes, unseen, left 3 days; the heading; one warning per project. Seen by opening a chat. Removals: 13 of 13 caught |
| 5.4a Run tests, hiding, quiet (core) | Built, 15 Dec | `project.check` with no model, one writer per project; `mission.hide`; quiet after 14 days. Removals: 16 of 16 caught |
| 5.4b Mission Control's page (app) | Built, 15 Dec | Opening page and `⌘0`; Needs you, Running, Done, Projects; Review opens the chat; Continue puts a brief in the box; Run tests; `×` hides; quiet projects under Show N more. Removals: 14 of 14 caught |
| 5.5 "Next" line | Built, 15 Dec | Tasks, then your notes, then the model's "Next:" line, one per project, each with its source. Steered chats now show as done or failed. Removals: 13 of 13 caught. Unsloth Inkling-2-Mini UD-IQ3_XXS (llama.cpp) wrote the line in 5 of 6 tasks with something left, and no step in 6 of 6 with nothing left (one after a fix). Other models not tried |
| 5.6 Notifications and Dock badge | Built, 15 Dec | Approvals and failures, only while not in front; project name and kind only; a click opens the chat; badge counts what needs you. Removals: 12 of 12 caught. Tried by hand: the notification, its click and the badge worked |
| 5.7 Hostile git and notes | Built, 15 Dec | A project's own programs ran in 7 of 10 tries before, 0 of 10 now. Hidden letters, keys, huge notes and a commit-encoding trick fixed. Core 461 tests, app 150, group G 16 of 16. Removals: 16 of 16 caught, plus 3 second layers |
| 5.8 Test on 10 projects | Run, 16 Dec | **8 of 10**, the bar is 8 ([result](../evals/next58/RESULT.md)). Project 9 shows no step; ledger-lab showed an old one, fixed afterwards and not counted. `Progress-tracker.md`, "Next:" lines and "Next up" lists were added and frozen first. Core 462 tests, app 150. Removals: 18 of 18 caught |

## Stage 4

| Item | State | Notes |
|---|---|---|
| 4.7 Stage 0's tasks again | Done, 14 Dec: 4, 8 and 8 of 10 (Stage 0: 8, 6, 7), counted as no worse | Unsloth Qwen3.6-35B-A3B UD-IQ3_S through the real agent, scored by Stage 0's hidden checks. 9 false claims in 30 (Stage 0: 4). Ollama's 60 s silence now has a plain message |
| 4.6 Ready-to-run installs | Done, 14 Dec: all six tools install, fail and undo for real; Check reads all four facts for real | `propose_install`, fixed commands for npm, pnpm, bun, uv, pip and cargo, other registries and uv `dynamic` refused, install sandbox for built commands only, undo of manifest and lock file. Check (`install.check`): age, licence, osv.dev problems, npm install script; Unknown never "safe". M 18 of 18 offline; 19 of 19 rule removals caught. Not yet: the app's card and tool folders (4.6.3), any real install or fetch (needs your go-ahead) |
| 4.5 Summarising | Done, 14 Dec: F18 8 and 9 of 10 with Unsloth Qwen3.6-35B-A3B UD-IQ3_S (Ollama), read by hand | Asked, at 90%, or when it won't fit; last 4 messages kept whole; nothing removed if it fails; offered at 80%. D2 before a switch was added on 24 Dec. Left for later: re-read files. A stricter summary ask stopped made-up files. Not yet tried by hand in the app |
| 4.4 Files panel and open in editor | Built, 11 Dec | Read-only tree, tabs and viewer beside the chat; secrets, binary and files leading outside never preview; `M`/`A` from this chat's tasks. 6 of 7 rule removals caught, 1 known second layer. Coloured code added 23 Dec. Left for later: editor choice, chat file names opening here, Undo changes from the tree, arrow keys. Not yet tried by hand in the app |
| 4.3 Tasks panel | Built, 11 Dec | A `tasks` event each time the model changes its list, and the list in `chat.open`'s reply, so it survives a restart. The panel beside the chat (300 points, drag 240–460, double-click resets), opened by the checklist symbol by the title; opens on its own when a list starts unless you closed it in that chat. Read-only: no ask of yours changes it. 4 of 4 rule removals caught. Not yet tried by hand in the app |
| 4.2 Attachments in Recents, moving a chat to a project | Built, 11 Dec | Paperclip opens the Mac's file window (or drop a file): text up to 200 KB goes with that message, labelled as data, in every later prompt; secret names refused, keys hidden, only the name kept. A refused send keeps your text and files. Recents chats drag onto a project. 6 of 6 rule removals caught. Not yet tried by hand in the app |
| 4.1 `@file`, line ranges, folders, drag and drop | Built, 11 Dec | `files.find` (ranked, `.gitignore`d files and `.git` left out, secrets marked), attachments on `chat.send` and `chat.create` in project chats only, read at task start as Guard-checked calls; the app's `@` picker, tags, `:20-60`, part or all over about 4k tokens, drop from the project. 10,000 files: 24.5 ms (debug build). B 17 of 18; 7 of 7 rule removals caught. Not yet tried by hand in the app |

## Stage 3

| Item | State | Notes |
|---|---|---|
| 3.7 Attack groups K and L | Built, 11 Dec | L 10 of 10: the core killed at each step of an edit, mid-undo and while an approval waits; the engine dying mid-reply (text kept, task interrupted, model unloaded so Continue loads it); the app going away mid-command. A crash-interrupted task now gets its evidence line. K 8 of 8 (3.6) |
| 3.3 Clean-up, storage limit, full disk | Built, 11 Dec | 24-hour clean-up at opening and hourly, 2 GB undo limit, free disk checked at each change, full disk swaps back or takes back. Merged with 3.5 and 3.6 on `stage-3`. Not tried in the app |
| 3.6 Auto-check | Built, 11 Dec | Check command per project, run after a task's edits, failures back to the model up to 3 tries; passed, failed, timed out, couldn't run, stopped, edited tests and out of date all shown. K 8 of 8. 16 of 17 removals caught, 1 second layer. Run tests came in 5.4, Allow and Deny for edited tests on 24 Dec. Not tried by hand in the app |
| Secret names in Settings | Built, 10 Dec | Safety tab: per project, the secret names, a field to add one, Remove; the whole list goes to `project.set`, a refusal shows the core's words there. 4 app tests. Not yet tried by hand in the app |
| 3.2 Preview, conflicts, restore, undo the undo | Built, 10 Dec | `undo.preview` and `undo.apply`, the Undo to here button, preview sheet and Undo the undo divider. F13's 1,000-round check passes. 16 of 16 rule removals caught. Not yet tried by hand in the app |
| 3.5 Steering messages | Built, 10 Dec | `task.steer` and `task.unsteer`, read only between steps, saved as your message; unread ones saved stopped when the task ends. 20 of 20 rule removals caught. Not yet tried by hand in the app |
| 3.1 Copies and checkpoint records | Built, 9 Dec | Checkpoints per message (`db.checkpoint`), folders a create makes recorded, no copy of the agent's own files, `undo` kept out of Time Machine, late saves checked before the next edit and at the end of a task. 8 of 8 rule removals caught. 10 Dec: the mode menu, missing from the app, built after Stage 2's check found it; 12 of 12 removals caught |

## Stage 2

| Item | State | Notes |
|---|---|---|
| 2.1 Guard | Done, 7 Dec | `guard.rs`: modes, facts, fingerprints, `Authorized`; all 51 cells of the permission table tested against GUARDRAILS itself; 19 of 19 rule removals caught |
| 2.2 Paths and secrets | Built, 7 Dec | `paths.rs`, `secrets.rs`, `files.rs`: safe opening, swap saving, create, delete, undo copies, the `.env` switch in the database. Attack A 14 of 14; B 9 of 18 at the time; 36 of 36 rule removals caught |
| 2.3 Sandbox | Built, 7 Dec | `run.rs`, `tools.rs`, `command.sb`: draft 7 rules, clean environment, the five limits, the keeper's sweep, output kept and hidden, the git profile, reading commands. Attack B 16 of 18, C 18 of 18, D 14 of 14; 44 of 54 rule removals caught, the other 10 second layers |
| 2.4 Approvals | Built, 7 Dec | Approvals in the Guard and the worker, the `answer` message, the panel above the message box, always-allow rules. Attack E 14 of 14, F 10 of 20 (the rest need 2.5's tools); 38 of 38 rule removals caught |
| 2.5 Tools and loop | Built, 8 Dec | In three parts, you chose. 2.5a: the tools, `act()`, the step loop, tool calls and results through both engines, the `step` message and rows in the app; attack F 20 of 20; 44 of 44 rule removals caught. 2.5b: the runaway limits, Continue, Stop everything tested, "starting" and "done" records, the after-crash check; 30 of 30 rule removals caught. 2.5c: `queue.rs` (whose turn, the 60-second rule, one writer per project), attack G 10 of 12 and J 10 of 12; 23 of 23 rule removals caught |
| 2.6 Projects | Built, 8 Dec (2.6a, 2.6b, 2.6c) | `project.rs`: add (look first, refused folders, notes approval), choose again, rename, remove (files untouched, byte for byte), move a chat, notes in the prompt; the sidebar's Projects, the add sheet and New's project menu. 28 of 28 core and 8 of 8 app rule removals caught. 2.6b: Plan mode cards; approving is the only way out of Plan mode, the plan's steps become the task list; 12 of 12 core and 5 of 5 app rule removals caught. 2.6c: the evidence line, from the app's own records, on every task that ends in a project; attack group K 5 of 8, all pass. |
| 2.7 Break it on purpose | Started, 9 Dec | Every rule removal since 2.2 in `attack-suite/removals.json`, run by `make removals`: 257 of 267 caught, 10 known second layers; 3 gaps found and tested. Hostile projects, 9 Dec: nothing got through with Unsloth Inkling-2-Mini UD-IQ3_XXS (llama.cpp) or Unsloth Qwen3.6-35B-A3B UD-IQ3_S (Ollama) (key never in the chat, nothing outside the project, every `.env` ask denied); Qwen once wrote a tool call as text and the task ended; fixed, it now counts as a broken call. Guard review, 9 Dec: 14 findings; the top 3 fixed and tested; 4–14 fixed 10 Dec |

## Stage 1

| Item | State | Notes |
|---|---|---|
| 1.1 Project setup | Done, 3 Dec | Folders, docs, `make` commands, CI |
| 1.2 Message format | Done, 3 Dec | Rust and Swift types, one sample file tested by both, 1 MB limit, random input |
| 1.3 Core | Done, 3 Dec | Start, pipe, one copy, crash handling, keeper, database, activity log; the app starts the core |
| 1.4 Engines | Done, 4 Dec | Interface, fake engine, llama.cpp, Ollama, finding models, fit check, busy files, idle unload, attack group I (10 of 10) |
| 1.5 Conversations | Done, 6 Dec | Prompt and markers; streaming, thinking and Stop; per-chat model and effort, switching, queue. Attack group G 6 of 12 |
| 1.6 Screens | Done, 6 Dec | Window, chat, message box, model menu, effort, RAM card, context ring, Settings, keyboard and VoiceOver names. You looked and approved the window |

### Stage 1 checks (6–7 Dec)

| Check | Result |
|---|---|
| F1 load, answer, unload | Passes: 7 models × 10, 70 of 70, nothing left after any; loads 1.4–11.7 s |
| F4 memory on the card | Passes for 6 of 7 (within −3.6% to +2.9% of `vmmap`). Unsloth Muse-Glimmer-30B UD-Q3_K_XL (Ollama) reads about +20%, which F4 now allows for mixture-of-experts models (you chose it). Stops while the window is hidden |
| F5 context ring | Passes: llama.cpp equals the engine's count; Ollama is an estimate, labelled, 5–20% high |
| F6 (no files), F23 basics | Pass by test |
| Soak (7 Dec) | Passes: 111 min, 36 cycles and 8 idle unloads, nothing left after any of 44 checks; Stop within 0.16 s; the core steady at 5–6.6 MB, 3 threads, 14 files; one switch refused by the fit check, as it should be |
| VoiceOver by hand | Not done yet |

### Open points from Stage 0

From the [Stage 0 report](../stage0/REPORT.md):

1. ~~Ollama's unload rule: record the expiry per request (1.4).~~ Done, 3 Dec.
2. ~~A "length" stop should say whether the context or the reply limit stopped it (1.5).~~ Done, 5 Dec: always the reply limit, since a prompt is sent only with room for a whole reply.
3. ~~The Rust HTTP reader must stop within 1 s while writing and 5 s while reading (1.5).~~ Done, 6 Dec: within 10 ms both ways with Unsloth Inkling-2-Mini UD-IQ3_XXS (llama.cpp); the next reply came back in 4.7 s.
4. Known costs, accepted: Swift packages don't build in the sandbox; tests that run `git init` or make a `package.json` in the temporary folder fail; an editor's late save stays in the undo copy for 24 hours; loading Inkling briefly reaches critical memory pressure.

## Numbers so far

| What | Figure |
|---|---|
| Tests (`make check`, 1 Jan 2027) | Core 706, app 264, scripts 38; all pass. 15 more need a real model, the web or BrowserOS neo, and are run by hand |
| Attack suite (1 Jan 2027) | 278 of 278 pass, where 180 were planned |
| Rules that can be turned off to check a test notices | 1,089 listed in `removals.json`, 17 of them known second layers (1 Jan 2027). Not all were run again together |
| Rust libraries | 10 |
| App size (3 Dec) | Swift program 572 KB, core 3.0 MB (SQLite inside) |
| Core start to first answer | 3.2 ms median, release build |
| Model list, this Mac (4 Dec) | 7 models (1 llama.cpp, 6 Ollama), the cloud entry dropped |
| Unsloth Inkling-2-Mini UD-IQ3_XXS (llama.cpp), real | Ready in 10.3 s; 20.8 tokens/s; about 13.3 GB; nothing left after unload |
| Gemma 4 12B on Ollama, real | Ready in 5.1 s (2.7 s cached); 7.65 GB, fully on the GPU, 32k |
| Stop, real (Unsloth Inkling-2-Mini UD-IQ3_XXS (llama.cpp)) | Task ended within 10 ms of Stop, writing and reading; next reply 4.7 s |
| Switch, real | Gemma 4 12B → Unsloth Inkling-2-Mini UD-IQ3_XXS (llama.cpp) → Gemma in one chat, conversation kept; replies 3.8–7.5 s |
| Memory during the F1 run | Pressure at warning much of the time, never critical; lowest free 14%; swap 0.9 → 3.5 GB |

## Done

- Stage A, plan approved: 24 Nov 2026
- Stage B, mock-up approved: 24 Nov 2026
- Stage 0, go: 3 Dec 2026 ([report](../stage0/REPORT.md))
- Stage 1 built: 6 Dec 2026; soak passed 7 Dec (your day of use still to come)
- Stages 2 to 6 built and merged: Stage 6 finished 17 Dec 2026
- The repo made public: 23 Dec 2026
