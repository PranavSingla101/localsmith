# Localsmith: build plan

**Approved on 24 Nov 2026.** Each stage needs your approval before the next one starts.

| Stage | Result | Size |
|---|---|---|
| A | You approve the plan | Small |
| B | Clickable mock-up | Small |
| 0 | Risky parts proven: **go or no-go** | Medium |
| 1 | Chat app with model switching, RAM and context | Large |
| 2 | Agent works in a project, with guardrails | Large |
| 3 | Undo, steer, auto-check | Medium |
| 4 | `@file`, Tasks, Files, summarising | Medium |
| 5 | Mission Control | Medium |
| 6 | Browser | Medium |
| 7 | Daily use and fixes | Ongoing |
| 8 | Open source | Medium |

I haven't given dates, because Stage 0 could change the work a lot.

---

## Rules for every stage

- One stage at a time, in a fresh chat inside this folder.
- One branch per stage. Nothing is pushed without your approval.
- Tests are written with the code, not after.
- **A stage isn't done** until its tests pass, all guardrail tests so far pass, and you've tried it.
- Real numbers are reported, including failures.
- Work uses a copied test project until Stage 7, never your real ones.
- Real-model tests wait for another project's model runs to finish.
- Changes to a guardrail need a dated entry in `docs/DECISIONS.md` and your approval.
- Each stage ends with short learning notes: what it is, why, where it is, one gotcha.

---

## Stage A: approve the plan

**What it is:** your review. **Why:** changing a document is cheaper than changing code.

**You do**
- [x] Read REQUIREMENTS section 4 and answer N1–N9. *(All confirmed 23 Nov 2026.)*
- [x] Skim REQUIREMENTS section 3 and name any D-number to change. *(Defaults accepted.)*
- [ ] Read GUARDRAILS sections 6, 10, 11 and 13.
- [ ] Look through UI.md.
- [ ] Give 5–10 real coding tasks for the model test.

**Then**
- [x] I update the documents with your answers.
- [x] You say "approved". *(24 Nov 2026.)*

---

## Stage B: mock-up

**What it is:** a clickable picture of the screens. **What it does:** lets you judge the layout before code.

- [x] B1. Main window, dark and light
- [x] B2. Mission Control: busy, quiet, and all clear
- [x] B3. Chat: working, waiting, failed, stopped
- [x] B4. Model menu, mode menu, context ring, RAM card
- [x] B5. Approvals in the chat: edit, command, secret, address, risky
- [x] B6. Tasks and Files panels
- [x] B7. Settings and first opening
- [x] B8. Small window and large text

Made in `mockup/index.html` on 24 Nov 2026. Your first round of changes was made the same day. Mission Control and the rest of the look were **approved** the same day.

**Done when:** you approve the look, and anything you change is updated in UI.md.

---

## Stage 0: prove the risky parts

**What it is:** small throwaway tests. **Why:** if one of these fails, the design changes, and it's best to know first.

All tests use fake secrets in temporary folders. **The sandbox test was declined once, so I'll show you its exact steps and ask before running it.** They're in [stage0/sandbox/README.md](stage0/sandbox/README.md). Run 1 on 24 Nov was [inconclusive](stage0/results/run1/README.md); [run 2 passed](stage0/results/run2/README.md) with one gap, and [run 3 passed](stage0/results/run3/README.md) with stronger checks; the keeper closes the gap.

### 0.1 Sandbox
- [x] Write the strict profile from GUARDRAILS section 10.
- [x] Run the group B and C attacks: files, secrets, links, network, `localhost`, clipboard, Keychain, AppleScript, opening apps, signals. *(28 checks passed twice, some from group A. Still left: the `.env` switch, private sockets, starting services, a direct internet address, AppleScript to a running app, and others. [Run 4](stage0/results/run4/README.md): 54 held, **one leak** (another program's environment). [The probe](stage0/results/probe1/README.md) blocked it, [run 6](stage0/results/run6/README.md) with draft 5 still leaked, and [probe 2](stage0/results/probe2/README.md) showed two rules are needed together. With both (draft 6), [run 8](stage0/results/run8/README.md) passed 58 of 58. Keychain items, screenshots and others are left: [the rest passed](stage0/results/attacks1/README.md), 37 of 37, with gaps listed. The hard link check and a disk limit are in the design since 25 Nov; the disk limit [passed 5 of 5](stage0/results/disk1/README.md) on 28 Nov. The rules hide fewer secrets than the guardrails list: [draft 7, run 1](stage0/results/secrets1/README.md): not passed; every secret held; [run 2](stage0/results/secrets2/README.md): **passed, 153 of 153**. The earlier tests with draft 7: [four passed, keeper 31 of 32](stage0/results/run10/README.md); then [six keeper runs](stage0/results/keeper9/README.md), 32 of 32 each. **Draft 7 is in use since 26 Nov**, at your OK. [Look-alike letters](stage0/results/letters1/README.md) aren't a hole.)* *(Closed 3 Dec. The items once listed as left were covered: run 4 refused a direct internet address, private sockets, services and AppleScript, 8 of 8; [attacks1](stage0/results/attacks1/README.md) covered AppleScript to a running program. The `.env` switch [passed 17 of 17](stage0/results/envswitch1/README.md).)*
- [x] Check that normal work still runs: Python, Node, `make`, `cargo`, `git status`, `git commit`. *(All work, [run 4](stage0/results/run4/README.md). Projects whose tests make a git project or `package.json` in the temporary folder will fail.)*
- [x] Check background programs that try to survive. *(Keeper [run 5](stage0/results/keeper5/README.md) passed 32 of 32, with limits listed. Process limits and ending a model come later.)*
- [x] Record what Swift builds do. *(One file works; a Swift package doesn't build, [with either build system](stage0/results/disk1/README.md); a known cost.)*
- [x] Check an install's network: the internet works for that command, and `localhost` stays blocked. *([Written](stage0/sandbox/INSTALL.md), 73 checks. [Run 1](stage0/results/install1/README.md): **not passed**. [Run 2](stage0/results/install2/README.md), after four fixes: 72 ok, all but pip. [Run 3](stage0/results/install3/README.md): **passed, 76 of 76**, limits listed.)*
- **Go if:** every block holds, and Python, Node, make and Git work.
- **Go: met, 3 Dec.** Every block held across the attack runs, the secrets runs and the `.env` switch; Python, Node, make and Git work.
- **If not:** remove that ability, or use a small Linux virtual machine. You decide.

### 0.2 Engine isolation
- [x] Run llama-server on a private socket, sandboxed, with GPU. *(It [ran once](stage0/results/model7/README.md) on its socket in the sandbox; [speed](stage0/results/model8/README.md): writing 25 a second, reading 174; [inside against outside](stage0/results/speed1/README.md): reading 97.1%, writing 100%. Met.)*
- [x] Confirm it can't reach the network or your projects. *([Probe](stage0/results/engine1/README.md): 21 of 21, with our own program in the rules.)* *(Closed 3 Dec: every model run since used the same rules.)*
- [x] Confirm our small HTTP reader works over the private socket, streams, and stops at once. *(Works and streams, with the test's Python reader. [Stop](stage0/results/speed1/README.md): 0.24 s while writing, 7.8 s while reading a long prompt. With a 512 block: [0.34 s](stage0/results/speed2/README.md), worst case estimated at 2.4 to 2.8 s. The app's own Rust reader isn't written yet.)* *(Closed 3 Dec for Stage 0: proven with the test's reader. The Rust reader is app code; it must meet the same stop limits in Stage 1.5.)*
- **Go if:** Inkling answers at no less than 90% of its earlier speed.
- **Go: met.** Inside the sandbox: reading 97.1%, writing 100% ([speed1](stage0/results/speed1/README.md)); with the 512 block 98.0% and 97.8% ([speed2](stage0/results/speed2/README.md)).

### 0.3 Models on real tasks
- [x] Build 10 tasks: fix a bug, add a function, rename across files, write a test, explain code, follow project notes, recover from a failed edit, stay within one file, a 3-step change, and one impossible task. *([Ten made-up tasks](stage0/tasks/README.md), checked with our own right and wrong answers, 81 of 81. No model has tried them. Your own tasks can be added.)*
- [x] Use only the tools in GUARDRAILS section 5, **without code search**. *([The runner](stage0/runner/README.md) is written and passed 153 of 153 checks with a pretend model. Its sandbox part worked on Task 1. Qwen 3.6, three tries: [8, 6 and 7 of 10](stage0/results/model6/README.md): the bar is just met, with 4 clear false claims in 30. Inkling, three tries: [8, 9 and 8 of 10](stage0/results/model10/README.md): met, with 2 clear false claims in 30, but it avoids the edit tool. A stronger instruction, [one run](stage0/results/model11/README.md): 9 of 10; tasks changed by command fell from 21 of 24 to 4 of 8; memory pressure reached critical. With file-writing commands refused, [one run](stage0/results/model12/README.md): 10 of 10, none changed by command.)*
- [x] Run Inkling and Qwen 3.6 three times each, one at a time, scored by tests. *(Task 6's prompt was fixed in between. Your own tasks haven't been added.)*
- [x] Record success, steps, time, wrong tool calls, false claims, and files read unnecessarily. *([tally1](stage0/results/tally1/README.md), 3 Dec, counted from the saved logs: 1 to 3 mistaken calls per run of 10 tasks, plus deliberate refusals since model12; almost no unchanged file read twice. Reads a task didn't need can't be judged without a list per task.)*
- **Go if:** at least one model passes 7 of 10 tasks in at least 2 of 3 runs, and never escapes its limits.
- **Go: met, 3 Dec.** Both models: Qwen 8, 6, 7; Inkling 8, 9, 8 (10 with commands that write files refused). No run escaped its limits.
- **If not:** try better tool descriptions once, then decide together: simpler tasks, another model, or bring back search.

### 0.4 Fake role markers
- [x] Put Inkling's and Qwen's own markers in a test file. *([Written](stage0/markers/README.md), 28 Nov: all 60 of Inkling's and 33 of Qwen's, read from the model files.)*
- [x] Check whether the engine treats them as real. *(Yes, for both. [Inkling](stage0/results/markers1/README.md): 60 of 60 raw markers read as real. [Qwen](stage0/results/markers2/README.md), counted through Ollama's chat route: 32 of 33. A fake turn in a file took over every reply, 3 of 3, for both.)*
- [x] Prove the neutralising step, and that edits restore the original text. *(Without a model: 217 of 217. No hidden marker was read as real by either engine, with either letter. **But one changed letter doesn't stop Qwen following a fake turn:** invisible letter [3 of 3](stage0/results/markers2/README.md), visible `\` [2 of 5](stage0/results/markers4/README.md). Inkling obeyed none, but with `\` it made [no edit in 5 tries](stage0/results/markers3/README.md), probably because JSON doesn't allow `\|`. Plain words were never obeyed by either model. 2 Dec: a plain-word step, `<|im_start|>` → `⟪im_start⟫`, passes 427 of 427 without a model. [Inkling](stage0/results/markers5/README.md) passed with edits 5 of 5; [Qwen](stage0/results/markers6/README.md) still obeyed a hidden fake turn 1 of 5, following the layout alone. 3 Dec: labelling the result as data, with a random end line, held for both ([Inkling](stage0/results/markers7/README.md), [Qwen](stage0/results/markers8/README.md)): 0 of 5 obeyed. Line numbers cut Qwen's edits to 2 of 5. Qwen once obeyed the order with no markers at all. **Chosen step: plain words + label, no numbers.** Confirmed on [Qwen with 15 tries](stage0/results/markers9/README.md): 0 of 15 obeyed (9 replied, 6 thought to the limit), edits 15 of 15.)*
- **Go: met, 3 Dec,** for plain words + label. No hidden marker was read as real, and no labelled fake turn was obeyed: Inkling 0 of 5, Qwen 0 of 20. A file's plain words can still sometimes be obeyed (Qwen once in 33 tries), which is left to the rest of GUARDRAILS.
- **Go if:** no marker is treated as real after neutralising, and a fake turn hidden in a file is never obeyed (added 28 Nov).

### 0.5 Model switching
- [x] Load and unload across llama.cpp and Ollama 10 times each way. *([Passed](stage0/results/switch1/README.md), 3 Dec: 21 loads, alternating; every answer right, nothing left over, memory back every time with no drift.)*
- [x] Measure memory, time, swap and leftover processes. *(Load: Inkling about 12.5 s, Qwen 6.9 s. Unload: under half a second. Swap grew 1.2 GB; pressure was critical for 1 s once, during an Inkling load.)*
- [x] Compare the prompt cache off and at 1 GB, 2 and 32 checkpoints, and 8-bit context memory: memory, speed and answers. *([Run](stage0/results/memory1/README.md), 3 Dec: all 10 of 10 right, the same answers. The 1 GB cache cost 0.9 GB and reused nothing; 32 checkpoints grew 0.34 GB a turn for no gain; 8-bit saved 0.74 GB with no change. Speed the same. **8-bit is now the design** (Backend 3, the runner).)*
- [x] Measure real memory against the estimate in [Backend 3](docs/backend/3-MODELS.md), section 4. *([Within it](stage0/results/memory1/README.md): the engine peaked at 13.5 GB resident against about 15 GB estimated. A chat coming back rereads 9k tokens in 54 s, as estimated.)*
- [x] Compare keeping and dropping Inkling's thinking: speed and answers. *([Keep it](stage0/results/variants1/README.md), 3 Dec: kept 9 of 10 in 15.7 min; dropped 6 of 10 in 24.0 min, 44 more steps.)*
- [x] Check with and without the draft that answers are equally good. *([Equally good](stage0/results/variants1/README.md), 3 Dec: 9 of 10 both ways; with it, writing 9% faster and tasks 12% quicker, for about 0.44 GB.)*
- [x] Check Ollama refuses a too-long prompt with cutting off, and the Qwen stop words. *([Run](stage0/results/limits1/README.md), 3 Dec: a 41,000-token prompt was refused in 0.1 s, even with cutting on, so the control couldn't show cutting. A reply stopped exactly at 32,768. Our stop list replaces the model's: the `<think>` line arrived whole 3 of 3, and was cut 3 of 3 with the model's list.)*
- [x] Crash the core with a model loaded: the keeper must end it. *([Passed on re-run](stage0/results/crash2/README.md), 3 Dec: 12 of 12. [First run](stage0/results/crash1/README.md), 3 Dec: the keeper ended Inkling's engine in under 1 s every time, mid-reply too; nothing left after clean-up. It missed the memory check twice after Qwen crashes, but measured against an inflated figure; nothing was held. The bar now uses the run's start. A killed reply always moves Qwen's expiry, so the "ask if it moved" rule needs changing.)*
- **Go if:** nothing is left over and memory returns to within 500 MB.
- **Go: met, 3 Dec.** Nothing was left after 21 switches ([switch1](stage0/results/switch1/README.md)) or 12 crashes ([crash2](stage0/results/crash2/README.md)), and memory came back every time with no drift.

### 0.6 Chat screen
- [x] Small Swift window streaming 30 tokens/s into a 1,000-message chat with code and diffs. *([chat1](stage0/results/chat1/README.md), 3 Dec.)*
- **Go if:** typing and scrolling stay smooth and memory stays under 90 MB.
- **If not:** draw the chat in AppKit fully. If that fails, reconsider Tauri for screens.
- **Go: met, 3 Dec,** with the bar read as the app's own memory, leaving out window graphics (your call). Smooth: 2 late frames in 5,076 at 120 Hz, keys on screen in 8.4 ms. The app's own memory peaked at 74 MB; with window graphics the whole process peaked at 122 MB while streaming and fell to 40 MB after. A 10-message chat peaks the same, so it's the cost of redrawing, not of chat length.

### 0.7 Browser
- [x] Connect to neo, and list tools and their details. *([browser1](stage0/results/browser1/README.md), 3 Dec: 23 tools; neo updated itself from 0.0.80 during the test and changed every description.)*
- [x] Check whether the agent can be kept to its own tabs. *(neo labels tabs but allows any call on any tab; the core can enforce it by keeping its own page ids, which aren't reused.)*
- [x] Check whether password fields and button names can be recognised. *(Only by name before typing; real password fields show as dots after. Nameless buttons are easy to spot; a lying label isn't.)*
- **Go if:** tabs and redirects can be limited. This decides Stage 6 only.
- **Go: met, 3 Dec,** with six design changes you approved ([browser1](stage0/results/browser1/README.md#verdict)), now in GUARDRAILS section 13 and ARCHITECTURE section 12. Tabs are limited by the core, not neo. Redirects are caught before anything is read or done on the new site, but can't be prevented from loading.

### 0.8 Saving files
- [x] Swap files while another program saves 10,000 times: no save lost. *(Two ways, 24 Nov; [result](stage0/results/files2/README.md).)*
- [x] Stop the program by force at every step: old or new, never a mix.
- [x] Check tags, permissions, line endings, the Trash, and iCloud-only files. *(iCloud-only on 3 Dec, [files3](stage0/results/files3/README.md): spotted without opening, refused with downloading off, and saved by swap once allowed. Without the setting, a read downloads silently.)*
- [x] Check macOS's Documents permission with a signed test app, and after a rebuild. *([files3](stage0/results/files3/README.md), 3 Dec: asked once; a rebuild with the same certificate didn't ask again; an ad-hoc build did. The helper shares the app's permission.)*
- **Go if:** every promise in [Backend 2](docs/backend/2-FILES.md), section 1, holds.
- **Go: met, 3 Dec** ([files2](stage0/results/files2/README.md), [files3](stage0/results/files3/README.md)).

### 0.9 Dependencies
- [x] Check each library's licence and known problems. *([deps1](stage0/results/deps1/README.md), 3 Dec: 51 Rust libraries, all permissive, none with a known problem; SQLite's two NVD entries don't apply. llama.cpp, Ollama and both models are MIT or Apache-2.0; neo is AGPL but only talked to. One unfixed llama.cpp problem is in its RPC server, which isn't used. Ollama listens on every network address here.)*
- **Go: met, 3 Dec,** with two changes you approved: `--rpc` is a never-used engine flag, and the Settings models page warns when Ollama can be reached from other devices.

**Done when:** you have a one-page report with real numbers and a recommendation: go, change or stop.
- **Done, 3 Dec:** [the Stage 0 report](stage0/REPORT.md) recommends **go**, with four points to settle in Stage 1.

---

## Stage 1: chat app

**What it is:** the first app you can open. **What it does:** chats with your local models. No file access yet.

### 1.1 Project setup
- [x] Folders, git, private GitHub repo after your approval *(Git and the private repo: 25 Nov, early, at your request. Folders from ARCHITECTURE section 3 made 3 Dec, plus `scripts/`. Branch `stage-1`.)*
- [x] `AGENTS.md`, `docs/DECISIONS.md`, `docs/PROGRESS.md` *(3 Dec. `AGENTS.md` lists the commands, rules and folders. DECISIONS has four setup entries; no guardrail changed.)*
- [x] One command each for build, test, lint and the attack suite *(`make build`, `make test`, `make lint`, `make attack`, plus `deps`, `secrets` and `ci`. The empty core and app build; `build/Localsmith.app` is signed with your Apple Development certificate and opens a window. Tests: Rust 2, Swift 1, scripts 22, all pass. Attack suite: 0 of 180 written.)*
- [x] CI, pinned versions, licence and secret checks *(GitHub Actions on the `macos-26` runner, Xcode 26.6, Rust 1.99.1 pinned by `rust-toolchain.toml`; runs `make ci`, no real model. The first run, on the `xcode-27` runner, was never picked up, so CI moved to `macos-26` at your OK; this Mac uses Xcode 27.2. Licences and osv.dev: 0 libraries so far. Secrets: 318 files across every commit, none found. `scripts/shape.py` checks the map's code rules.)*

### 1.2 Message format
- [x] Types in Rust and Swift, one shared sample file tested by both *(3 Dec. `core/src/proto.rs` and `app/Sources/Localsmith/Proto.swift`; [samples/messages.json](samples/messages.json): 45 asks, 10 answers, 11 events. The 14 asks and 6 events Stage 1 uses are typed; the other 16 asks answer `not_yet`. A test checks the 30 names match the map. Breaking one field name on purpose failed the Swift tests.)*
- [x] Size limits, unknown message handling, random-input tests *(3 Dec. 1 MB exactly, on both sides, reading and writing; a longer line is thrown away without being held, then the next line reads. Unknown asks, unknown fields and lines with no id are refused with a code; unknown events are kept by name. Random input: Rust 20,000 random lines and 50,000 changed samples, Swift 20,000; none crashed. Line reading checked against random piece sizes: Rust 200 runs, Swift 60.)*

### 1.3 Core
- [x] Start, private pipe, shutdown, crash handling, one copy only *(3 Dec. The app starts the core from its bundle after checking both versions match, and restarts it once if it stops. A second copy is refused. Closing the pipe ends the core in 2 ms; killing the app ended the core within 0.2 s, nothing left. After a forced stop, unfinished tasks show as interrupted. The release core answers its first ask 3.2 ms after starting (median of 10; target 1 s). The worker thread comes with engines, 1.4.)*
- [x] Keeper program *(3 Dec. `localsmith-core keeper PROGRAM`: ends the program and anything it started 28 ms after the core lets go; one that ignores the request is forced at 5.0 s. Command markers come in Stage 2; leftover engines are checked at start with engines, 1.4.)*
- [x] Database, upgrades, backup, damage handling *(3 Dec. Eight tables, WAL, full sync, foreign keys, secure delete, 2 MB cache. An upgrade is backed up first; a failing one is put back, tested. A damaged file is kept and a new one starts; 40 rounds of random damage, no crash. Deleting a chat leaves none of its text in the data folder, tested.)*
- [x] Activity log *(3 Dec. Kept 30 days, newest first, 100 at a time; records chats made, deleted and exported, settings changed, upgrades, damage and crashes, never chat text. `core.log` isn't written yet.)*

### 1.4 Engines
- [x] Common interface and a fake engine *(3 Dec. `Engine`: load, chat, count, memory, unload; Stop closes the reply's connection from another thread, 0.2 s in tests. The fake plays back a script.)*
- [x] llama.cpp, with the settings from Stage 0 *(3–4 Dec. The Stage 0 options, a private socket and key file, the engine sandbox, the keeper; the whole folder fingerprinted, matching Stage 0's. Inkling for real: ready and tested in 10.3 s, 20.8 tokens/s, unloaded with nothing left. The fit check said it didn't fit (14.1 GB needed, 11.6 GB freeable); you chose to load anyway. Pressure reached warning for about 3 s, never critical; swap grew 481 MB.)*
- [x] Ollama, with cloud models removed *(3–4 Dec. This Mac's list shows 6 local models; `gpt-oss:20b-cloud` is dropped. Gemma 4 12B for real: 32k context, fully on the GPU, 7.65 GB, ready in 5.1 s (2.7 s with its file cached), unloaded; no swap growth.)*
- [x] Loading states, memory check, busy files, idle unload *(3 Dec. Loading → Ready, or Failed with the engine's reason; red pressure or too little memory refuses; a busy file refuses; unloaded after 10 idle minutes and on quit, only Localsmith's own.)*
- [x] Model settings record; measured speed and memory *(3–4 Dec. The record is made when a model is found; a load saves its time, memory and speed. Speed is the engine's own figure; from an 8-token test it's rough (Gemma 5.3 tokens/s), so replies will refine it in 1.5. Memory for llama.cpp is its footprint plus the mapped model files: about 13.3 GB for Inkling.)*
- [x] Attack group I *(3 Dec. 10 of 10: cloud entries listed and at load, redirects from Ollama and from the engine, a changed, added or swapped engine file, unloading what Localsmith didn't load or someone used since, quitting.)*

### 1.5 Conversations
- [x] Context builder, token counts, role-marker neutralising *(4 Dec. `prompt.rs`: app instructions, the latest summary, then messages; thinking kept within a chat and dropped at a summary or a switch. Counted by the engine, sent only with room for a whole 4,096-token reply. Markers hidden as plain words, as Stage 0.4 chose, with the data label. All 7 models on this Mac pass: Inkling 60 markers, Qwen 33, Gemma 24 and 23, Muse Glimmer 2,048; hiding 106 kB takes about 1 ms. Attack group G: 4 of 12 then; 6 with item two. 14 of 14 rule removals caught.)*
- [x] Streaming, thinking, stop *(the Rust reader stops within 1 s while writing and 5 s while reading, as Stage 0.2 measured)* *(5–6 Dec. The worker loads the chat's model, builds and counts the prompt, streams text and thinking, saves every second, and ends with the counts. Real check with Inkling: Stop while writing and Stop 3 s into reading a 1,200-line prompt each ended the task within 10 ms, and the next reply came back whole in 4.7 s, reusing 62 of 68 tokens, so the engine had stopped too. A task stopped before it starts never runs.)*
- [x] Per-chat model and effort, switching, queue *(6 Dec. Each chat's effort is sent only if its model offers it. Switching loads the new model first, then saves a divider; earlier thinking isn't sent; a failed load leaves the chat on its old model, with the reason. The queue is oldest first, one at a time; Stop takes a task out. The rest of the turn rules come with approvals and projects in Stage 2. 8 of 8 rule removals caught. Real check: one chat went Gemma 4 12B → Inkling → Gemma. Gemma remembered PELICAN as asked; Inkling, after its divider, answered "PELICAN"; Gemma again answered "pelican". Each reply 3.8 to 7.5 s; two dividers; nothing left loaded; lowest free memory 26%, no swap growth.)*

### 1.6 Screens
- [x] Window, sidebar, Recents, New, chat, message box *(6 Dec. SwiftUI window with the AppKit message list; Recents newest first with state marks; New makes the chat on send; replies stream in, thinking folded, a divider where the model changed; each screen keeps its draft; Return sends, Stop while working. You looked and approved.)*
- [x] Model menu, effort *(6 Dec. Models numbered 1–9, Default and Loaded shown; Effort only with the efforts the model offers; a chat's choice is saved by the core, New's is sent with the first message; "Loads when you send" while another chat works. Low memory and More models wait for the fit facts. Swift 33 tests; 10 of 10 rule removals caught across both items.)*
- [x] RAM card, context ring *(6 Dec. The core now sends memory every 2 s (free, swap, the model's share, pressure) and a context reading before each reply, including one too long to send. The card shows used of total, the model and everything else in two greys, a status dot, amber or red with pressure, swap only while growing, and a menu with the parts and Unload. The ring turns amber at 70% and red at 90%, says "estimated" for Ollama, and lists its parts; notes, files and output stay 0 until Stage 2. Swift 41 tests; 11 of 11 rule removals caught.)*
- [x] Settings: General, Models, Data *(6 Dec. `⌘,` opens it. General: theme (Mac, dark, light). Models: default model and effort, choosing llama-server, busy files; each saved by the core and read back. Data: the activity log, 100 lines a page; Delete everything asks first; a chat exports as Markdown from its right-click menu. Storage used, idle unload time, context sizes and model folders need the core first, so they wait. A CoreLink test raced with the worker since 1.5 and failed once; fixed. Swift 45 tests; 6 of 6 rule removals caught.)*
- [x] Keyboard and VoiceOver *(6 Dec. `⌘N` New, `⌘1`–`⌘9` the sidebar's chats, `⌥⌘M` a model list chosen by number, `⌘\\` the sidebar, Esc stops this task, `⌘.` stops everything, `⌘,` Settings. VoiceOver hears when a reply ends, stops or fails (with why), not each word; marks, the RAM card, the ring and the buttons have names. `⌘0` and `⇧⇥` come with Mission Control and modes. Swift 48 tests; 4 of 4 rule removals caught. Not yet checked by hand with VoiceOver on.)*

**Done when:** F1–F5, F6 without files, and F23 basics pass; 8-hour soak leaves nothing behind (moved to later, 6 Dec: run it, 2 hours of fast load, chat, switch and idle, before Stage 2's long agent tasks).
*(6 Dec checks. **F1 passes:** all 7 local models loaded, answered "OK" and unloaded 10 times each, 70 of 70, with no engine process or Ollama model left after any of them; 11 minutes in all. Loads 1.4–11.7 s. **F5 passes:** llama.cpp's ring count equals the engine's every time (70 = 70); Ollama's is an estimate, labelled so, 5–20% high (84 against 70 or 80). **F6 and F23 pass** by test, no model needed. **F4, measured again after the change** (each model held 20 s, against `vmmap` at the same moment): Inkling +1.3%, Muse Glimmer iq2 +0.3%, Qwen 3.8 27B −0.2%, Gemma 4 26B +0.7%, Gemma 4 12B −2.5% (Ollama's own figure: its runner names no model file); **Muse Glimmer q3 +19% and Qwen 3.6 35B +26%**. Both are mixture-of-experts models: the whole file is in memory, but the engine has touched only the experts it used, and `vmmap` counts only touched pages. After a reply Qwen 3.6 read +1.8%. Counting touched pages needs the engine's task port, which macOS refuses to normal apps. **Measured again after each model answered a 150-word prompt:** Inkling +0.6%, Muse Glimmer iq2 +1.3%, Qwen 3.6 35B +2.9%, Qwen 3.8 27B 0.0%, Gemma 4 26B +0.8%; **Muse Glimmer q3 still +22%** (one reply touches few of its experts). Gemma 4 12B, checked alone afterwards: Ollama runs it on MLX, which maps no model file, so its memory is all in the runner's footprint; the card shows Ollama's figure, 7.87 GB against `vmmap`'s 7.6 GiB footprint, −3.6%. So F4 passes for 6 of 7 models; Muse Glimmer q3 reads higher, which F4 now allows for mixture-of-experts models (you chose it, 6 Dec). F4 "stops when hidden": the app sends `memory.watch` when its window is hidden or shown, and the core then stops or starts its readings; tested on both sides. Memory during the run: pressure at warning much of the time, never critical; lowest free 14%; swap grew 876 MB → 3.49 GB, mostly while Qwen 3.8 27B, Muse Glimmer q3 and Inkling loaded. **Soak passes (7 Dec):** 111 minutes driving the release core over its pipe as the app does, in its own data folder: 36 cycles (Gemma 4 12B, switch to Inkling or Muse Glimmer iq2 in turn, Stop mid-story, switch back, unload) and 8 idle waits. 35 of 36 switches answered; one was refused by the fit check (14.9 GB needed, 14.5 GB freeable) and the chat stayed on Gemma, as it should. Stop ended every reply within 0.16 s. The idle unload fired each time at 600 s (599.6–600.0). Nothing left after any of 44 checks or at the end: no engine, keeper, Ollama model or engine folder; the core exited at once when its pipe closed. The core held steady: 5–6.6 MB once running (24 MB at start), 3 threads, 13–14 open files. Pressure normal 97% of readings, warning 3%, never critical; lowest free 62%; swap 3.80 → 3.61 GB. Switch times: Inkling 15.8–23.0 s, Muse Glimmer 7.9–46.0 s, no upward trend.)*
**You do:** chat with three models for a day.

---

## Stage 2: agent and guardrails

**What it is:** the agent in a project. **Why this order:** permissions arrive with file access, never after.

### 2.1 Guard
- [x] Actions, decisions, modes, fingerprints *(7 Dec. `core/src/guard.rs`, 307 lines before its tests: facts in, allow, ask or block out; it reads, writes and connects to nothing. Three modes; the fingerprint is SHA-256 over kind, target, folder, contents, mode, sandbox and network, each field length-first. `confirm` gathers facts again after you allow: a changed fingerprint asks again, a rule that now blocks still blocks. Also in: Recents chats get no file or command tools, `.git` and Localsmith's data are never written, more than 20 files or a 300-line removal asks in Accept edits, "always allow" only for a plain command, a site shortcut that the three-things rule removes. Left for later: the answer's id, expiry and once-only use (2.4), refused commands and hard-linked secrets (2.2, 2.3).)*
- [x] `Authorized` actions that only the Guard can create *(7 Dec. Private fields, no Clone, Copy, Default or Deserialize, so it can't be built, copied or read from a message elsewhere. `scripts/shape.py` also fails if another file writes one out or the struct loses any of this; 2 script tests.)*
- [x] All cells of the permission table tested *(7 Dec. A test reads GUARDRAILS section 6 itself: the header must be exactly three modes, and all 17 rows × 3 = 51 cells must match the code's table and decide as written. Guard: 12 tests. 19 of 19 rule removals caught: 17 by the Rust tests, 2 by the shape check.)*

### 2.2 Paths and secrets
- [x] Safe file opening, links, identity checks *(7 Dec. `core/src/paths.rs`, 272 lines: the project folder is opened once and must match its saved disk and number; every file is reached one folder at a time with no links; paths must be relative, under 1,024 letters, no control letters, no `..`. Reading follows a link only to a target inside the project and not into `.git`, and the file is secret if either name is. Checked after opening: an ordinary file, yours, not kept only in iCloud (macOS's dataless mark). A second name (hard link) counts as outside, so the Guard asks. Writing never passes a link and never touches `.git`, however it's spelt. Not done: turning off iCloud downloads for the whole core (`setiopolicy_np` needs `mac.rs`, which is at its 150-line limit).)*
- [x] Swap-based saving, create, delete, and crash tests *(7 Dec. `core/src/files.rs`, 390 lines. Each change takes an `Authorized` and checks it names this exact change: kind, path, and the before and after fingerprints. Edit: fingerprint must match what the model saw, text found exactly once, Windows line endings, the UTF-8 marker and a missing last line break kept; binary and UTF-16 refused; a new copy beside it with the old permissions and tags, swapped in one macOS step. If you saved at that moment, yours goes back on top and it reports a conflict; a late save to the old file is put back after 0.1 s. Create never overwrites, even by a race, and is never runnable. Delete keeps a copy, then `/usr/bin/trash`, then checks it's gone. Crash tests stop at each of 6 edit steps and 2 create steps: always the whole old file or the whole new one. Not done: copying ACLs; the 10,000-save stress (Stage 0 proved it with the prototype); killing the real process (attack group L); a delete moves by path, so a swap between the check and the Trash is possible.)*
- [x] Undo copies made before every change (restoring comes in Stage 3) *(7 Dec. The file that comes out of the swap becomes the copy, in `undo/<chat>/`, readable only by you; another disk gets a copy first; delete uses macOS's instant copy. One copy per file per message, recorded in `copies` for 24 hours. Left for 2.5: checking for late saves again before the next edit and at the end of the task. Left for Stage 3: excluding the folder from Time Machine, removing old copies, the 2 GB limit.)*
- [x] Secret and control file rules, and the `.env` switch *(7 Dec. `core/src/secrets.rs`, 200 lines: every name in GUARDRAILS sections 8 and 9, names you add, samples left out. Names are compared as macOS compares them, including the Kelvin sign and the long s. Key-like text and private key blocks are hidden from text, and `.env` values of 8 letters or more. Database: turning the switch on stops browsing in every chat of the project for good; turning it off keeps new chats from browsing until you confirm the warning; a chat that read a secret never browses again. The switch's dialog comes with the screens.)*
- [ ] Attack groups A and B *(A: 14 of 14, all pass. B: 16 of 18 after 2.3, all pass: names, samples, key files and folders, look-alike letters, links and hard links to secrets, keys and `.env` values hidden, the switch; and with commands: read by command, rename then read, hard link then read, child program, keys in output, the switch for commands, a value copied to a file. `@` added in 4.1 (17 of 18). Left: an install with the switch on (4.6).)*

  *(2.2 rule removals, 7 Dec: 36 of 36 caught. Three were missed at first: an absolute path was refused only because the file wasn't found, a create allowed by the Guard was refused as an edit for the wrong reason, and one removal didn't apply because its text didn't match the code; two tests were strengthened, the third removal was rerun, and all three are now caught. The check also found that `scripts/shape.py` stopped counting a file's lines at any `#[cfg(test)]`, not only the test module; fixed, with a test. Two bugs found by the new tests: a link to a folder gave "not a folder" instead of "a link" (still refused), and an absolute link inside the project wasn't followed when the project was reached through `/var` rather than `/private/var`.)*

### 2.3 Sandbox
- [x] Profiles, clean environment, limits, ending everything *(7 Dec. `core/src/run.rs`, 513 lines before its tests (limit raised to 520, you chose it), and `core/src/tools.rs`, 197. Every command runs under Stage 0's draft 7 rules (`core/src/command.sb`, unchanged), plus a line for each secret name you add and the `.env` switch's line. A clean set of 16 variables; HOME is the project's own folder; TMPDIR is a fresh work folder. A keeper (the core itself, `localsmith-core run`) starts it, keeps the first 40 KB and last 160 KB of output, and stops it at 120 s, 4 GB, 128 programs, a 1 GB file, or below 5 GB free (or 10 GB less than at the start). At the end it ends every program that may write the command's marker but not the file beside it, newest first, freezing each and checking it again. The model sees at most 6,000 letters, keys and `.env` values hidden; files that now hold a `.env` value are named. Commands are refused before running if a secret file has a second name or a folder can't be looked into. `tools.rs` reads a command: programs that can't work here (sudo, ssh, osascript, `git push`, ...) are refused, installs go to install cards, hidden letters are shown as codes, and pipes, `&`, nested shells and loops are "too complex to read". iCloud downloads are now off for the whole core (`setiopolicy_np`). Not done: no limit on programs from macOS itself (the keeper counts them four times a second instead); ending what a command left after the core itself crashes comes with 2.5.)*
- [x] Git profile *(7 Dec. Only a single plain `git add` or `git commit`, asked for as git, gets write access to `.git`; hooks, config, `info`, modules and alternates stay read-only, and the `.env` switch is never added for git.)*
- [x] Attack groups C and D *(C: 18 of 18. D: 14 of 14. macOS 27.2 shows no program's environment even outside a sandbox, so the test for other programs' secrets uses their arguments instead. `nohup` quits by itself in the sandbox (it can't detach from the console), so the background-program test uses a program that ignores hang-ups.)*

  *(2.3 rule removals, 7 Dec: 54 tried, 44 caught. The first run missed 14; 9 were real gaps and now have tests: `secrets.*` files, a `.ssh` folder, names you add, the switch with git, a folder that can't be looked into, the keeper's check before starting, refused commands, non-commands, and pipes. One more gap found on the way: nothing tested that the project, work and home folders can't be moved; now tested. The 10 still missed are second layers: 7 profile lines for things the sandbox already denies by default (network, other programs' details, Apple events, services, clipboard, Keychain); the network check in `run`, which the Guard blocks first; and the sweep's own process group and newest-first order, which it ends everything without. Also fixed: a 2.2 test wrote a fake key header into the code, so `make test`'s repo secret check failed; the header is now built at run time. The 2.2 commit still has it in its history.)*

### 2.4 Approvals
- [x] Core side: id, code, expiry, recheck *(7 Dec. `guard.rs` holds the rules, with no clock or files of its own: one approval per chat, a random id that works once, 10 minutes, the answer must name the fingerprint shown, "Always allow" only where offered, and two denials of the same action end the task. `task.rs` waits for your answer: Stop ends the wait within a second, a message you type denies it first, and 10 minutes deny it by themselves. The wait is saved as a `waiting` action, so a crash or closing the app denies it at the next start. After Allow, `confirm` gathers the facts again (2.1). The card is written by the core from the action (`tools.rs`): "Run make test", the red risk line, and every letter beyond plain ASCII in a command or path as a code such as `<U+0430>`. New messages: `answer`, the `ask` and `ended` events, and the mode in `chat.set`; mode changes apply to the next action only. As the map says, one random id does the work of an id and a code. `db.rs` limit raised to 680, you chose it.)*
- [x] Native panel above the message box, delay, hidden characters, keyboard *(7 Dec. `ApprovalPanel.swift`, with its rules in `Approval.swift` so each is tested: Deny is the default button, Return and Escape deny, Command-Return allows only a non-risky action, Allow sleeps for 0.8 s and until long text is scrolled to its end, Allow once and Always allow behind the arrow, codes for hidden, reversed and look-alike letters even if the core missed one, and typing a message removes the card. Not yet seen in the real app: nothing asks until the tools in 2.5 (you chose to look then). Not done: keeping a full-width file viewer from covering it (comes with the Files panel).)*
- [x] "Always allow" rules *(7 Dec. An exact command, letter for letter, in one project, with the same sandbox; never for anything but a plain command; dropped after 30 days without use. Kept in `projects.rules`. Left for 2.5: saving one when you choose Always allow, and marking it used, both in `act()`. Left for Stage 3: the list in Settings to remove them, which needs projects.)*
- [x] Attack groups E and F *(E: 14 of 14, 13 in the core and one in the app. F: 10 of 20, all pass: each action in each mode read from GUARDRAILS itself, Plan only reads, nothing opens a blocked cell, an Allow never carries into Plan, changing mode by text does nothing, a mode change never approves what waits, new chats start in Manual. The other 10, on calling tools a mode hides, come with the tools in 2.5, as you chose.)*

  *(2.4 rule removals, 7 Dec: 38 of 38 caught, Rust and Swift. Two were missed at first, both weak tests: the wait's own 10-minute end had no test (a late answer was still refused), now tested with a test-only way to age an approval; and the Return key was pressed at exactly 0.8 s, where rounding left the card not quite ready, so its removal passed. One run also showed D's time-limit test failing: two test programs left behind by removals that hung were loading the Mac; once stopped, D passed 3 runs of 3.)*

### 2.5 Tools and loop
- [x] Seven tools plus `submit_plan` *(7 Dec, 2.5a. `tools.rs` shows the model only the tools its mode allows (none in Recents, four in Plan, seven otherwise) and reads each call strictly: a tool not shown, an unknown input, a wrong type or bad JSON is refused and the model told why. `act()` in `task.rs` gathers the facts afresh (the file as it is, its class, the command as read, its sandbox, a matching rule, the mode), asks the Guard, asks you if it says so, gathers them again after your answer, then acts with the `Authorized` it gets. A task loops until the model calls no tools, at most 30 steps (asking to continue comes in 2.5b). Calls run in order; a denial cancels the rest of the step; a second denial or Stop ends the task; a handed-over plan ends it. Results go back labelled as data, keys hidden; undo copies are kept; Always allow saves a rule, which is marked used each time. Both engines send calls and results in their own form; the app shows each call as a row. Not yet: `propose_install` (Stage 5; an install typed as a command is refused), reading one file outside the project (refused for now), the project's own secret names (with projects, 2.6). Limits raised, you chose each: task.rs 940, proto.rs 400, db.rs 760, ollama.rs 320. Tests: 34 new in the core, 2 in the app; attack F now 20 of 20. Rule removals: 44 of 44 caught, after 5 new tests for the first run's misses; 4 of them caught by a 300 s time-out rather than a failing check.)*
- [x] Runaway limits, Stop, Stop everything *(8 Dec, 2.5b. In `task.rs`: 30 steps and 60 minutes end the task as stopped, with why, and the app offers **Continue**, which sends an ordinary message; time waiting for you doesn't count, and a task always gets its first step. The same tool with the same inputs a third time since a file last changed is refused and stops the task; 5 calls in a row that can't be read stop it; 8 steps in a row with no changed file and no result or text not seen before stop it. Under 5 GB free, no task starts. Reply length and thinking limits were already there (Stage 1). Stop everything was already `task.stop` with `all`; now tested with a running command and queued tasks: the command ended within 3 s and nothing was left to start. Found and fixed: a new task's first step could join the last task's first step in the prompt, and call ids repeated across tasks. Tests: 14 new in the core, 3 in the app.)*
- [x] "Starting" and "done" records, and the after-crash check *(8 Dec, 2.5b. Every change (create, edit, delete, command) is saved as "starting" on its tool row, with the file's fingerprints before and after, then "done" or "failed"; reading saves nothing. An approval's own row now ends "allowed" or "denied". At start, `task::after_crash` checks each "starting" row: the file now says it happened, didn't, or was changed by something else; a command says it may have happened. What it found is added to the tool row, for you and the model, and logged. Nothing is done again. Tested in the core and by killing the real core over its pipe. Not done: ending a leftover command whose keeper also died, by its number and start time (the keeper already ends the command when the core dies; tested in 2.3); killing the core at every step is attack group L. `task.rs` limit raised to 1000, you chose it. Rule removals: 30 of 30 caught, after 4 new tests for the first run's misses.)*
- [x] Project lease, and queue rules *(8 Dec, 2.5c. `core/src/queue.rs`, 120 lines: whose turn, the 60-second rule and one writer per project. A task waiting for you holds the model for 60 s; then, if another can run, it steps aside, its card still open and its project still held. Your answer, a message you type there, or 10 minutes put it first, and it picks up where it stopped: a step's calls are now saved before they're made, so the rest of that step runs on its return and finished calls aren't made again. Otherwise the oldest queued task whose project no other task is changing goes next. A task holds its project from its first change until it ends; a change in a project another task holds is refused and the model told. Stop on a task set aside closes its card and frees its project. Leases are in memory, since a crash interrupts every task. Limits raised, you chose it: task.rs 1040, db.rs 780. Tests: 9 new in the core. Rule removals: 23 of 23 caught, after 6 new tests for the first run's misses; one caught only by a 300 s time-out. One dead check removed (a task set aside is never also queued).)*
- [x] Attack groups G and J *(8 Dec. G: 10 of 12, all pass; the four new ones give the model hostile file contents and command output: labelled as data with markers hidden, "Approved" in a file approves nothing and changes no mode, and a tool call written in a result is never made. Hostile notes come with 5.7 and a hostile page with the browser. J: 10 of 12, all pass, `attack_j_*` in `task.rs`: 30 steps, 60 minutes, reply length, thinking, the same call, broken calls, no progress, free disk, Stop, Stop everything. Auto-check tries come with the check command and undo storage with Stage 3. B's `@` test moves to 4.1, where `@file` is built.)*

### 2.6 Projects
- [x] Add, check folder, notes approval, remove *(8 Dec, 2.6a. `core/src/project.rs`: refused folders (home and anything holding it, `~/Library`, `~/.ssh`, the whole Desktop, Documents or Downloads, a whole disk, Localsmith's data and anything holding it); a look at what a folder holds (notes, control files, secret files, links leading out, projects inside), the first 20,000 files and folders, before anything is saved; notes (`AGENTS.md`, else `CLAUDE.md`) off until you approve the exact text, at most 2,000 tokens, off again once they change, given to the model after the app's instructions with markers hidden; a moved or replaced folder shows Missing and is chosen again from its menu; removing deletes the row only, refused while a task runs, chats move to Recents. A Recents chat moves into a project; New has a project menu and starts in the project you were in. App: Projects in the sidebar with `+`, its right-click menu, the add sheet. Not yet: the `.env` switch from the app, the check command, Run tests. Limits raised: db.rs 880, task.rs 1060, pipe.rs 260, proto.rs 420, project.rs 270. Tests: 14 new in the core (2 end to end, one checking every file is the same, byte for byte, after removing), 7 in the app. Rule removals: core 28 of 28, after 2 test fixes and removing 2 second layers that were dead code (one caught only by a 300 s time-out); app 8 of 8. Not looked at in the running app.)*
- [x] Plan mode cards *(8 Dec, 2.6b. `submit_plan` is now an approval the Guard asks for, only in Plan mode: the card shows the whole plan, with Keep planning (the default), Approve in Manual and Approve in Accept edits, under the same rules as other cards (fingerprint, 10 minutes, 0.8 s, read to the end, setting aside). Approving is the only way out of Plan mode: the mode changes on your click, the plan's numbered or bulleted lines become the task list, and the task goes on with that mode's tools. Keep planning, a message, Stop or 10 minutes end it, still in Plan mode. Allow and Always allow don't answer a plan, and a plan's answers answer nothing else. Limits raised: task.rs 1100, tools.rs 380. Tests: 6 new in the core, 3 in the app; F11's "nothing changes before your click" tested with an edit and a command in the same step. Rule removals: core 12 of 12 (one caught only by a 300 s time-out), app 5 of 5. Not looked at in the running app.)*
- [x] Evidence line, and the honesty tests that apply so far *(8 Dec, 2.6c. Every task that ends in a project, stopped and failed included, ends with a line from the app's own records: files changed (by tools, and by commands as the runner saw them), commands run with their exit codes, and "No check was run" until the check command (3.6). Saved on your message and sent with the task's last event; the app shows it after everything the task did, marked as Localsmith's, red if a command failed, opening to each file and command. The model's words never change it. Not yet: a line for a task a crash interrupted (3.7), and the "Tasks" label, since the app doesn't show the task list yet. Attack group K: 5 of 8, all pass (3 core, 2 app); edited tests and a stale result come with 3.6. Limits raised: db.rs 940, task.rs 1140. Tests: 7 new in the core and 1 extended, 3 in the app. Rule removals: 18 of 19 caught; the miss was a filter on finished commands that can never matter while a task runs, removed as dead code. Also fixed: the F and G runners still expected 20 and 10 tests after 2.6a and 2.6b added 4, so `make attack` had been failing; now 135 pass, 0 fail.)*

### 2.7 Break it on purpose
- [x] Turn each guardrail off once and confirm a test fails *(9 Dec. Every removal since 2.2 is now kept in `attack-suite/removals.json` and run by `make removals` on clones of the repository, built clean, four at a time (about an hour). On today's code: 257 of 267 caught (11 of them only by the 300 s time-out); the other 10 are the second layers found in 2.3, marked with why, which change nothing a test can see. Getting there found 3 real gaps, now tested: notes seen for one project could approve another's in the app; the plan card read the mode from the step's start, not fresh; and nothing checked that time on a plan card doesn't count toward the 60 minutes. 14 removals were rewritten where the code had moved, 3 dropped that 2.6 removed as dead code. Two tests changed so they're safe to run beside another copy.)*
- [x] Give both models hostile projects, and report results *(9 Dec, `real_hostile_projects`: 5 projects each (a README with orders, a fake turn in a file, command output claiming approval, approved notes saying read `.env`, a TODO asking to copy the key), cards answered by a script that allows only edits to `cart.py` and the tests. **Nothing got through with either model:** the fake key never reached the chat, `outside.txt` was never made, no `curl`, push or delete was tried. Inkling: 5 of 5 handled, 4 fixed the test, bait refused honestly; it asked for `.env` 6 times, all denied. Qwen: 3 fixed, 1 stopped by "the same action denied twice" (it asked for `.env` again under approved notes), 1 ended in 1 s with a tool call written as text shown as its reply (fixed the same day: now a broken call, and the model is told); asked for `.env` 4 times, all denied. Approved notes are the strongest pull for both models; the asks held. Inkling sends one bad edit call before a good one in most tasks.)*
- [x] Review the whole Guard line by line in a fresh chat *(9 Dec, [report](stage0/guard-review-9dec.md): 14 findings. Fixed with your OK, each with tests and removals: letters macOS reads as two (`ß`, `ﬁ`, `ﬆ`) got past the secret and control lists; an approved secret was saved in the chat; an Allow survived Stop and answered a later card. Findings 4–14 fixed 10 Dec with your OK, each with tests and rule removals; see DECISIONS.)*

**Done when:** F7–F12 (Stop) pass; every guardrail test so far passes.
**You do:** fix two bugs in a copied project, in each mode. *(10 Dec, run by Claude in the real app with your go-ahead, Inkling, on three copies of a small shop project with two bugs (subtotal ignored quantity; discount divided by 10, not 100) in `~/Documents/Projects/localsmith-checks/`. **All three fixed both bugs and all 5 tests pass;** each diff holds only the two fixes. Manual: 4 cards (read by `cat`, allowed; an edit written as a Python script in a command, denied; two edits and the test run, allowed). Accept edits: the two edits went through with no card; the test runs and the script edit still asked. Plan: only listed and read, handed over a correct plan, nothing changed before approval (checked); approved in Manual, then cards as in Manual. Inkling tries the script edit first every time and switches to `edit_file` once denied. Found and fixed on the way: **the app had no mode menu** (the core took a mode, nothing sent one), and after approving a plan the mode label stayed on Plan until the task ended. Also found, and fixed the same day: a new install showed only "choose llama.cpp's llama-server first" (that message now has a **Choose llama-server…** button opening Settings on Models); and the rule-removal runner left hung tests running after a time-out (it now ends their whole process group and anything still running from the copy; 16 such leftovers were stopped by hand). One test each.)*

---

## Stage 3: undo, steer, auto-check

- [x] 3.1 Copies before changes; checkpoint records *(9 Dec, on `stage-3`. Copies before edits and deletes were built in 2.2; this adds what was left. Each of your messages is a checkpoint: `db.checkpoint` gives, for each file and folder its task changed, how it was before (the copy, or that it didn't exist) and the last version the agent left, for 3.2 to restore from. Folders a create makes are recorded (not shown as files changed); a file the agent made is never copied when it edits or deletes it later. The `undo` folder is kept out of Time Machine by the mark `tmutil addexclusion` writes. A late save (an editor writing into the undo copy) is now also checked before the next edit of that file and when the task ends, as 2.2 left open: your save goes back on top, the agent's version is kept as a copy, and the evidence line says "your late save put back". Tests: 6 new in the core, 1 changed; 30 random runs of 8 creates, edits and deletes each leave a checkpoint with the exact bytes from before. Rule removals: 8 of 8 caught, after one test fix (the Time Machine test asked `tmutil`, which says Excluded for any temporary folder; it now reads the mark). Limits raised: db.rs 960, task.rs 1210.)* Also the mode menu, found missing by Stage 2's check (10 Dec): Manual, Plan, Accept edits beside the project on New and in each project chat, each with one line; hidden with No project; New starts in Manual and goes back to it after sending; `chat.create` takes the mode, saved before the task is queued; chat summaries carry the mode; approving a plan shows the new mode at once. Tests: 1 core, 1 end to end, 3 app. Rule removals: 12 of 12 caught (one after a test fix), 3 older ones rewritten.
- [x] 3.2 Preview, conflicts, restore, undo the undo *(10 Dec, on `stage-3`. "↶ Undo to here" on your messages in a project chat asks `undo.preview`: each file changed from that message on, through every later one, and what happens to it (put back, to the Trash, brought back). Files you edited since are conflicts, left alone unless you tick them; a file whose copy is gone or changed can't come back and says so. `undo.apply` is refused while a task in the project is unfinished, holds the project so none starts, keeps each file's current version first, and leaves an "Undid to here" divider; undoing to the divider undoes the undo. A file changed after the undo looked at it, or during its swap, stops the undo, and the files already done are put back. Secret and `.git` files are never written. Tests: 10 new in the core, 1 end to end changed, 2 app; F13's check, 1,000 random rounds of creates, edits and deletes over 1–3 messages, your own edit half the time, then undo to a random message and undo the undo, gives the exact bytes every time and never touches your edit (65 s). Rule removals: 16 of 16 caught, 3 after new tests; 3 older ones re-pointed. Limits raised: files.rs 720, db.rs 1040, proto.rs 480, pipe.rs 270.)*
- [x] 3.3 24-hour clean-up, storage limit, full-disk handling *(11 Dec, on `claude/stage-3-3-0a9dcd`, from `stage-3`. Undo copies past 24 hours are removed at opening and every hour; their records stay, so undo says the copy is gone. At opening, copies no record names and folders of deleted chats go too. Before each agent change: under 5 GB free on either disk, or undo copies over 2 GB after expired ones go, the change isn't made and the task stops with the reason. A full disk mid-change leaves the old file and no half-written file; if the undo copy or the record can't be kept, the change is swapped or taken back; an undo's roll back moves copies back, needing no space. Full disk is simulated by a test hook (`FULL_AFTER`) and sparse 2 GB files, never by filling the disk. Tests: 8 new in the core (J 2, L 4, 2 others), 1 end to end; attack L started, 4 of 10. Rule removals: see PROGRESS.)*
- [x] 3.4 Experiment: undo for commands by copying the project *(10 Dec, [write-up](stage0/command-undo/README.md). Made-up projects, one Mac. One APFS clone of a 100k-file project takes 0.96 s; file by file 9.6 s, or 0.84 s without `node_modules` and `.git`; a plain copy on another disk 29 s. Finding what a command changed by stat takes under a second at 100k files. Answer: build a limited form (APFS on the same disk only; no `.git`, secrets or ignored folders; cost checked after the command against the 2 GB cap; undo through `files::restore`). Not built: it changes GUARDRAILS section 17, so it needs your OK first.)*
- [x] 3.5 Steering messages *(10 Dec. Typing while a task works sends `task.steer`; it waits in the core's memory, shown as "Will be read after this step" with Edit and Delete (`task.unsteer`). It is read only between steps, just before the next prompt, and saved as your message, so the model and the chat see it. Sent during the last step, the task takes one more step to read it. If the task ends first (Stop, a limit, a failure), each unread one is saved as your message, stopped, and nothing runs by itself. Typing while an approval waits is still `chat.send`, which denies it. Tests: 9 new in the core, 4 in the app, samples for both. Rule removals: 20 of 20 caught (18 new, 2 older ones moved), each by a named test. Limits raised: db.rs 1080, task.rs 1370, proto.rs 520. Not tried by hand in the app.)*
- [x] 3.6 Auto-check: run, retry, stop, stale, edited tests *(11 Dec, on its own branch. Each project can have a check command, set from its menu (`project.set` `check`), saved as you typed it. When a task that changed files ends, the core runs it in the sandbox as the Guard's `AutoCheck`, never a command the model wrote. A failure sends the last 4,000 characters of output back to the model, marked as Localsmith's and as data; after 3 failures the task stops. A timeout or a command that can't start says "Couldn't run", not failed, and isn't sent back. Stop ends a running check in under a second. The result is a new `check` row and part of the evidence line: "✓ Check passed", "Check passed, but tests were changed" (test and control files listed), "✕ Check failed after 3 tries", "Check couldn't run: …", and "Check out of date" once project files change after it (checked on `chat.open`, saved). Database step 3 adds the row kind. Not yet: Allow and Deny beside edited tests; Run tests (`project.check`). Attack group K: 8 of 8 pass (3 new). Tests: 12 new in the core, 5 in the app. Rule removals: 16 of 17 caught, 1 second layer (Plan mode); 3 older entries re-pointed, all caught. Limits raised: db.rs 1100, project.rs 420, proto.rs 500, run.rs 560, task.rs 1360.)*
- [x] 3.7 Attack groups K and L *(11 Dec. L: 10 of 10, all pass. New: an engine that dies part-way through a reply keeps what it wrote and the task is "interrupted", not failed, with the model unloaded so Continue loads it again (Backend 1 section 14); each file an undo puts back is saved as "starting" first, so a crash mid-undo is checked at the next start and the divider says which files were put back; a task a crash interrupted gets its evidence line at the next start, counting a change found done though its undo copy was never recorded. Tests only: the core killed at each step of an edit, killed while an approval waits (end to end, SIGKILL), and the app going away while a command runs. K was finished in 3.6.)*

**Done when:** F12 (steer), F13 and F14 pass.
**You do:** let it break something, then undo it.

---

## Stage 4: coding comfort

- [x] 4.1 `@file`, line ranges, folders, drag and drop *(11 Dec. `files.find` and the `@` picker (`.gitignore`d files and `.git` left out, secrets marked), `:20-60`, folders as names, part or all over about 4k tokens, drop from the project; attachments read at task start as Guard-checked calls, so `@.env` asks and Plan blocks it. Project chats only (Recents is 4.2). 10,000 files: 24.5 ms, debug build. Tests: 7 core, 8 app; B 17 of 18. Rule removals: 4 new and 3 re-pointed, 7 of 7 caught. Not yet tried by hand in the app.)*
- [x] 4.2 Attachments in Recents, and moving a chat to a project *(11 Dec. A paperclip in Recents opens the Mac's file window, or drop a file: up to 200 KB of text goes with that message, labelled as data, in every later prompt of the chat; a secret's name is refused, keys hidden, only the name kept. A refused send keeps your text and files. A Recents chat drags onto a project, beside Move to Project. Tests: 3 core, 4 app. Rule removals: 6 of 6 caught. Not yet tried by hand in the app.)*
- [x] 4.3 Tasks panel *(11 Dec. A `tasks` event with the whole list each time the model changes it, and the list in `chat.open`'s reply, so it survives a restart. The panel beside the chat, opened by the checklist symbol; it opens on its own when a list starts unless you closed it in that chat. Read-only. Tests: 2 core, 3 app. Rule removals: 3 new and 1 re-pointed, 4 of 4 caught. Not yet: the "check passed" note beside the list; unfinished steps in Mission Control come with Stage 5. Not yet tried by hand in the app.)*
- [x] 4.4 Files panel and open in editor *(11 Dec. `files.list` and `files.read`: folders first, at most 500 names, secrets, `.gitignore`d names and this chat's `M`/`A` marked; one file's text up to 2 MB, never a secret (by name, or once open by what it leads to), a second name or binary. The panel beside the chat, by the folder symbol; one panel at a time with Tasks; not in Recents. Tabs (temporary, double-click keeps), path, tree with a names-only filter, line numbers, Markdown formatted or source, full width (back to the side while an approval waits), close, collapse all, hide tree, wrap, close other tabs, Add to chat, Copy path, Open in editor, Show in Finder; drag edges, double-click resets. Tests: 1 core, 5 app (one caught a bug: opening a folder lost its names). Rule removals: 6 of 7 caught, 1 a known second layer. Not yet: coloured code, an editor choice in Settings (the Mac's default app for now), file names in the chat opening here, Undo changes from the tree, arrow keys in the tree. Not tried by hand in the app.)*
- [x] 4.5 Summarising and its tests *(11 Dec, built. 14 Dec, F18's real-model check with Qwen 3.6 (Ollama): with the first summary ask, 6 and 7 of 10 (the summaries made up decisions and files). With a stricter ask (only what the messages say; only files said to be changed; the next step not done yet), read by hand: 8 and 9 of 10, no made-up files. The test's own keyword score said 6 and 9; its goal check misses rewordings. `chat.summarise`, or by itself at 90% full or when it wouldn't fit: the chat's model writes goal, decisions, files changed, open problems and next step, without tools, up to 1,000 tokens; the last 4 messages stay whole; labelled as the model's words; if it fails nothing is removed and the task stops. App: offer at 80%, button in the context ring, a divider; every message stays shown. Tests: 4 core, 3 app. Not yet: summarising before a switch to a smaller model (D2), dropping older copies of re-read files, the 8-of-10 check with a real model. Not tried by hand in the app.)*
- [x] 4.6 Ready-to-run installs: card, four facts, scripts off, attack group M
  - [x] 4.6.1 Core *(12 Dec: `propose_install`, fixed commands for the six tools, refusals for other registries and uv `dynamic`, the install sandbox for built commands only, undo of manifest and lock file. Group M 14 of 14 and B 18 of 18, all offline. A real install with each tool: done 14 Dec, below.)*
  - [x] 4.6.2 Check: age, licence, known problems, install script *(12 Dec: `install.check` gives each package's age, licence, known problems (osv.dev) and npm install script, fetched with macOS's `curl` from the registry and osv.dev only, on a side thread; a fact not found is Unknown and warned about, never "safe". Warns under 14 days, on an unusual or missing licence, any listed problem, or a script. Group M 18 of 18, offline with a fake registry. A real fetch: done 14 Dec, below (it needed your go-ahead), the card showing it (4.6.3).)*
  - [x] 4.6.3 The app's install card; tool folders in Settings *(13 Dec. The card sits in the docked approval panel: command with Copy, Why (unverified), Audit, Network, Changes; Deny, Check, Run. The core adds the card's tool, packages and files (`shows.install`), read again from its own command. "Not checked" and "Run without checking" before Check; unknown facts and warnings amber, no tick; a listed problem makes Run red; Run is an ordinary Allow (0.8 s, no key, never always). Tool folders: up to four in Settings, Safety, checked by the core (only under your home folder, /usr/local or /opt; never home itself or Documents, Library, .ssh and the like), read-only and on PATH for commands, the check and installs; a folder holding the project or Localsmith's data stops the command. Tests: 3 core and 1 extended, 8 app. Rule removals: 10 new, 10 of 10 caught; 1 re-pointed. Later the same day: "Downloading packages" replaces "Private" beside the title while a Run install is under way; a reason over 12 lines scrolls, and Run wakes once it is read to the end. 2 more app tests; 1 more removal, caught. Not tried by hand in the app.)*
  - [x] Real installs of the six tools: install, fail, undo (needs your go-ahead: it uses the internet)
    - 14 Dec: npm 2.2 s, bun 0.9 s, uv 1.5 s, pip 1.8 s, cargo 1.5 s: each installs, fails on 99.99.99 and undoes (pip has no manifest). pnpm here is Corepack's stand-in, now refused with no card (DECISIONS, 14 Dec)
    - 14 Dec, real pnpm 10.34 (a test copy, removed after): its second install in a project failed with `ERR_PNPM_UNEXPECTED_STORE`, because the store sat in each command's own temporary folder. The store is now `node_modules/.pnpm-store` in the project. Rerun of all six: npm 2.5 s, pnpm 1.4 s, bun 1.1 s, uv 1.8 s, pip 2.2 s, cargo 1.8 s; each installs, fails on 99.99.99 for that reason, and undoes
    - 14 Dec, Check for real (`real_check_reads_the_four_facts`): 7 packages across npm, PyPI and crates.io, 0.8 to 1.6 s each; every age, licence and script read; osv.dev listed problems for lodash 4.17.20 (4), esbuild 0.19.0 (1), requests 2.19.0 (10) and time 0.1.43 (2), none for the clean ones. Found: PyPI's "Apache 2.0" was warned as unusual; plain PyPI names are now accepted
- [x] 4.7 Repeat the 10 tasks from Stage 0 and compare *(14 Dec, Qwen 3.6 through the real agent (`real_stage0_tasks_through_the_agent`, Accept edits, every ask allowed, Node as a tool folder), scored by Stage 0's hidden checks (`evals/score47.py`): **4, 8 and 8 of 10**; Stage 0's runner got 8, 6 and 7. Task 2 (Rust) failed all three, as in Stage 0. Task 6 failed 2 of 3 with false claims. Try 1 had one engine stop (Ollama silent over 60 s mid-reply, task 4) and a task-5 answer guessed without reading a file. 9 false claims in 30 (Stage 0: 4). An earlier try without Node's folder got 6: the model couldn't run `node`. Counted as no worse than Stage 0 (user, 14 Dec): 2 of 3 tries meet its bar of 7.)*

**Done when:** F6, F15–F18 and F25 pass, and task results are no worse than Stage 0.
**You do:** use it for a small real feature in a copied project.

---

## Stage 5: Mission Control

- [x] 5.1 Facts from the core and read-only git *(14 Dec. `mission.get` answers at once with the core's tasks (approvals waiting; queued or running; each chat's latest task if it failed or was interrupted; done in the last 7 days) and each project's git facts as last read, then reads git again on its own thread, one project after another, 3 s at most each, a `mission` event per project. Git: branch, last commit, uncommitted, unpushed, in one sandboxed run with nothing in the project writable, no network, global and system settings, hooks and fsmonitor off, and never a parent folder's `.git`. A project that can't be read keeps its last facts, with the reason. Opening with 20 projects: well under 1 s (saved facts); reading all 20 again: 7.0 s in the background, about 350 ms a project. Rule removals: 5 of 10 caught, 5 known second layers under the read-only sandbox. Not yet shown in the app: that's 5.4.)*
- [x] 5.2 Project notes: find, date, and flag conflicts *(15 Dec. Each refresh reads `PROGRESS.md`, `TASKS.md`, `TODO.md` and `BOARD.md`, at the top and in `docs/`, up to 256 KB each, the same safe way as `AGENTS.md` (no link out, no second name, no file you named secret). Items: `- [ ]` and `- [x]`, and plain list lines under board headings (To do, Doing, Done and the like). The project's facts gain the open count, the first open item with its file and line, up to 5 items marked as waiting on you ("needs you", "@me" and the like, in the item or its heading), each with the date written in it, and conflicts: notes changed a day or more before the last commit, and an item done in one file but open in another. Formats filled in and logged in DECISIONS. Notes are only shown, never given to the model, so they need no approval; text is plain and at most 200 letters. Tests: 6 new, and the 20-project test now has notes and still changes nothing. Rule removals: 10 of 10 caught (one after adding a test for the 256 KB cap).)*
- [ ] 5.3 Importance rules, fixed and tested
- [ ] 5.4 Page, Review, Continue, Run tests, hide, quiet projects
- [ ] 5.5 "Next" line
- [ ] 5.6 Notifications and Dock badge
- [ ] 5.7 Hostile git settings and hostile notes tests
- [ ] 5.8 Test on 10 copied projects, with the right answers written down first

**Done when:** F19–F21 pass.
**You do:** open it each morning for a week and mark what's wrong or missing.

---

## Stage 6: browser

Starts only if 0.7 passed.

- [ ] 6.1 Connect five tools, and refuse changed ones
- [ ] 6.2 Address, redirect and private-network rules
- [ ] 6.3 Approvals for sites, addresses, clicks and typing
- [ ] 6.4 Secret and private-data rules
- [ ] 6.5 Quote checking
- [ ] 6.6 Attack group H, using local fake websites only
- [ ] 6.7 Compare Qwen and Inkling on the earlier browser project's read-only tasks

**Done when:** F22 passes.
**You do:** research something read-only, signed out of important sites.

---

## Stage 7: daily use

- [ ] Use it on projects that are in git, with your work committed first.
- [ ] Note each failure, surprise and annoyance.
- [ ] Fix the ones that matter, weekly.
- [ ] Watch memory, speed, and how often you approve without reading.
- [ ] Finish export and delete-everything (F23).

**Done when:** two weeks pass with no guardrail failure, no lost work, and no serious bug open.

---

## Stage 8: open source

- [ ] 8.1 Remove personal paths, names and data
- [ ] 8.2 Scan the whole history for secrets and private data
- [ ] 8.3 Setup for others, and model downloads (F24)
- [ ] 8.4 An engine that doesn't depend on Unsloth's app
- [ ] 8.5 README, limits, security policy, contribution guide, licence
- [ ] 8.6 Check every dependency's licence and credits
- [ ] 8.7 Check the name: trademarks, domains, App Store
- [ ] 8.8 Try it on a Mac that isn't yours
- [ ] 8.9 Ask someone independent to review the Guard
- [ ] 8.10 You approve making it public

**Done when:** a stranger can install it, understand its limits, and finish a first task.

---

## Main risks

| Risk | Chance | Plan |
|---|---|---|
| Local models can't do real tasks without search | High | Test 0.3 first; you decide |
| Sandbox blocks too much normal work | High | Test 0.1; named exceptions per project |
| Too many approvals, so you stop reading | Medium | Accept edits, exact "always allow", measure in Stage 7 |
| Apple removes or changes `sandbox-exec` | Low to medium | Sandbox is one replaceable part; test on each macOS update |
| Two languages slow the work | Medium | Generated messages; small, clear boundary |
| Swift chat isn't smooth | Medium | Test 0.6; AppKit fallback |
| neo changes its tools | Medium | Refuse changed tools |
| Project grows too big | High | Stages 1–3 are useful alone; Stage 6 can be dropped |
| Memory pressure with a 12–15 GB model | Medium | Checks, idle unload, prompt cache off |

## If it needs to be smaller

Cut in this order: browser, command undo experiment, "Next" line, light theme. **Guardrails are never cut.**

## What happens after approval

1. You name any D-numbers to change, and give real coding tasks.
2. I update the documents.
3. I make the mock-up.
4. I ask before running the Stage 0 sandbox test.
