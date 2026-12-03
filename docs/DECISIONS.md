# Decisions

| Date | Decision | Reason |
|---|---|---|
| 23 Nov 2026 | Rust core and Swift app, as two programs over a private pipe | Strongest guardrails, a proper Mac app, low memory, reusable core |
| 23 Nov 2026 | Rules N1–N9 confirmed; N2 is a per-project `.env` switch, N4 allows ready-to-run installs | See REQUIREMENTS section 4 |
| 24 Nov 2026 | Plan approved with defaults D1–D32 | Approved in chat |
| 24 Nov 2026 | Look: neutral greys instead of navy; slim message box with a borderless row; `⋯` opens a menu beside it; sidebar marks are symbols only; no text box in Mission Control; no "no files or commands" line in Recents; Tasks panel is read-only; Claude-style file viewer; approvals docked in the chat, with Allow and Deny on changed tests; no fast mode switch; Browser moved into `+`; new memory card | You asked for each after trying the mock-up |
| 24 Nov 2026 | **Approved:** swap-based saving (other disks read-only), keeper program, "starting/done" records, a waiting task frees the model after 60 s, one writing task per project | Found while checking the engines and macOS on this Mac; approved in chat |
| 24 Nov 2026 | One-row approval card with Deny and Allow; Always allow under an arrow on Allow; a plain message box below. Replying denies and redirects. No note field | You asked for a simpler chatbot |
| 24 Nov 2026 | Saving by swap passed Stage 0 (29 of 29), with limits listed | stage0/results/files2 |
| 24 Nov 2026 | **Keeper passed** (run 5, 32 of 32). The marker sits outside every folder a command can change. The app checks the keeper's rule at start, and runs no commands if it fails | stage0/results/keeper5 |
| 24 Nov 2026 | Keeper run 4: ended everything, 17 checks count (3 proved nothing). Not settled yet: a command could tamper with its own marker (untested) | stage0/results/keeper4 |
| 24 Nov 2026 | Qwen 3.6, three tries: 8, 6, 7 of 10. Meets the bar (7 in 2 of 3), only just; 4 clear false claims in 30; limits held; Task 6's prompt is unclear | stage0/results/model4, model5, model6 |
| 24 Nov 2026 | Qwen 3.6 passed Task 1 once. The memory rule (3 GB to spare) was too strict on this Mac: you chose to load anyway, and it worked with 1 GB more swap | stage0/results/model2 |
| 24 Nov 2026 | Ten made-up coding tasks for the model test, written by Claude; your own can be added | Approved in chat; stage0/tasks |
| 24 Nov 2026 | **Draft 6 of the sandbox rules passed**: 58 of 58, 35 of 35, keeper 32 of 32, limits listed. Two rules are needed together to hide other programs' environment; the app checks that at start and runs no commands if it fails | stage0/results/run8, run9, keeper7, probe2 |
| 24 Nov 2026 | Draft 5: the leak is still there (run 6). The 35 earlier checks and the keeper (32 of 32) passed | stage0/results/run6, run7, keeper6 |
| 24 Nov 2026 | Sandbox run 4: **not passed**. 54 held; a command can read another program's environment. Draft 4 passes the 35 earlier checks | stage0/results/run4, run5 |
| 24 Nov 2026 | Sandbox run 3: 35 of 35 as expected, 0 void, with limits listed | stage0/results/run3 |
| 24 Nov 2026 | Sandbox run 2: 28 blocks and 6 normal jobs as expected, 0 void. Keeper must end programs that stay behind | stage0/results/run2 |
| 24 Nov 2026 | **Look approved** (Stage B done) | Approved in chat |
| 24 Nov 2026 | Backend simplified: 1 program, 24 files, 3 threads, 9 libraries, 8 tables, 30 messages. **Approved:** prompt cache off, simpler installs, plain activity log, "Next" line instead of handoff notes | You asked for simple code and low memory, then approved all four cuts in chat |
| 24 Nov 2026 | **Dropped:** unloading the model right after a chat that read a secret | Small risk on a local model, and it costs a reload and reread |
| 24 Nov 2026 | Mission Control simplified: needs you, Running, Done, Projects; Run tests and hide added. **Approved** | You asked for simpler words and a simpler page, then approved it in chat |
| 3 Dec 2026 | Stage 0: **go** to Stage 1, with four points to settle there | [stage0/REPORT.md](../stage0/REPORT.md); accepted in chat |
| 3 Dec 2026 | Stage 1 setup (not a guardrail change): one `Makefile` with `build`, `test`, `lint`, `attack`, `deps`, `secrets`, `ci`. The app is a Swift package; `scripts/bundle.sh` makes and signs the `.app` (bundle id `com.localsmith.app`, hardened runtime, macOS 26 or later). No Xcode project | Plain text files a reviewer can read; no Swift libraries |
| 3 Dec 2026 | CI on GitHub's `xcode-27` runner (arm64) with Xcode 27.2, the same build as this Mac. Rust pinned at 1.99.1 by `rust-toolchain.toml`, which only CI's rustup reads; lint fails if this Mac's Rust differs. The checkout action is pinned by commit. CI builds unsigned into `build/unsigned/`, never replacing the signed app | Homebrew Rust has no rustup; macOS runners cost more minutes on a private repo |
| 3 Dec 2026 | Secret check is our own script (`scripts/secrets.py`), not a new tool; the licence check reuses Stage 0.9's. `scripts/shape.py` checks map rules: the 24 files and their limits, 60-line functions, who may start programs or open connections, unsafe only in `mac.rs`, the nine pinned libraries | "Use what macOS has before adding"; every rule has a test |
