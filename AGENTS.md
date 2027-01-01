# Working on Localsmith

For any coding agent (or person) working in this folder. Read this first.

## What this is

A Mac app that runs a coding agent on local models. Swift app (`app/`) and one Rust program, `localsmith-core` (`core/`), talking over a private pipe. Design: [REQUIREMENTS](docs/REQUIREMENTS.md), [ARCHITECTURE](docs/ARCHITECTURE.md), [GUARDRAILS](GUARDRAILS.md), [UI](docs/UI.md), [FEATURES](docs/FEATURES.md), and the backend docs, starting with [the map](docs/backend/0-MAP.md). The plan and its ticks: [PLAN.md](docs/PLAN.md). Where things stand: [docs/PROGRESS.md](docs/PROGRESS.md).

## Commands

| Command | Does |
|---|---|
| `make build` | Core, app, and `build/Localsmith.app`, signed with your Apple Development certificate |
| `make check` | **Before every commit:** lint, all tests and the attack suite side by side, each once (just over a minute). Whole output in `build/check/` |
| `make test` | Rust, Swift and script tests |
| `make lint` | rustfmt, Clippy, swift-format, and `scripts/shape.py` |
| `make attack` | The guardrail attack suite |
| `make removals-new` | Turns off each rule `main` doesn't have yet, once, and checks a test notices |
| `make removals` | The same for every rule (about an hour) |
| `make deps` | Licences and known problems of the Rust libraries (asks osv.dev) |
| `make secrets` | Secret check of tracked files (`make secrets-history` for every commit) |
| `make ci` | What CI runs: `check`, `deps`, `secrets-history` and an unsigned build. Needs no real model. GitHub CI runs only when started by hand, as it costs minutes |

## Rules

- **One stage at a time, one branch per stage.** Nothing is committed, pushed or merged without the user's OK.
- **Tests with the code**, not after. Every rule has a test that fails when the rule is removed.
- **Report real numbers**, failures included.
- **Name the whole model in every evaluation**, each time: maker, model, any fine-tune, exact quant, engine and settings, such as `Unsloth Qwen4-35B-A3B UD-Q2_K_XL (llama.cpp, 32k)`.
- **Guardrails:** a change to one needs a dated entry in [docs/DECISIONS.md](docs/DECISIONS.md) and the user's approval first.
- **Simple code** ([map section 2](docs/backend/0-MAP.md)): the 24 core files only; no async; no file over its limit or 500 lines; no function over 60 lines; unsafe Rust only in `mac.rs`; only the listed files start programs or open connections. `make lint` checks these.
- **Libraries:** the ten in map section 5, pinned with `=`, added only when first used. None in Swift. A new one needs a written reason and the user's OK.
- **Rust 1.99.1** from Homebrew, no rustup. `rust-toolchain.toml` pins the same for CI; lint fails if they differ.
- **Builds are signed with the Apple Development certificate, never ad-hoc**, so the Documents permission survives rebuilds. `SIGN=none` is for CI only and builds into `build/unsigned/`.
- **No real secrets.** Tests make fake ones in temporary folders.
- **Real-model runs** need the user's go-ahead, one model at a time. Check `ollama ps` and the other project's busy file first, and give the tests its path in `LOCALSMITH_BUSY`.
- Work on a copied test project until Stage 7, never the user's real ones.
- Keep Localsmith files out of other projects.
- Docs: plain, short words.
- Commit messages end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Folders

| Folder | Holds |
|---|---|
| `core/` | `localsmith-core`, Rust |
| `app/` | The Swift app, a Swift package; `scripts/bundle.sh` makes the `.app` |
| `samples/` | Example messages, tested by both sides |
| `attack-suite/` | Runs and counts the guardrail tests, which sit beside the code they attack; and the rules to turn off |
| `evals/` | Model tests: `basic`, `hard` and `held` tasks, the scorer and its sandbox, and every result |
| `scripts/` | Build and check scripts, with their tests |
| `stage0/` | Stage 0's throwaway tests and write-ups, which nothing else runs; raw results stay out of git |
| `docs/` | Decisions, progress, backend design, the first mock-up |
