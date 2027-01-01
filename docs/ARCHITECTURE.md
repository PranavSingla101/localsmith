# Localsmith: backend architecture and tech stack

Safety rules are in [GUARDRAILS.md](../GUARDRAILS.md). This document is the overview.

| Full detail | Covers |
|---|---|
| [Backend map](backend/0-MAP.md) | **Start here:** every part, every button, memory, what was cut |
| [Backend 1: how it runs](backend/1-RUNTIME.md) | Opening, messages, queue, tool calls, crashes, quitting |
| [Backend 2: how files are saved](backend/2-FILES.md) | Your files, undo, Localsmith's own files, the database |
| [Backend 3: how models load](backend/3-MODELS.md) | Finding, fitting, loading, replying, switching, unloading |

---

## 1. Big picture

```
┌ Localsmith.app · Swift ─────────────┐
│ Windows, chat, panels, approvals    │
└──────────────┬──────────────────────┘
        private pipe, JSON lines
┌──────────────┴──────────────────────┐
│ localsmith-core · Rust              │
│ pipe → queue → task loop → engine   │
│                   │                 │
│                 act() ← Guard       │
│                   │                 │
│   files · run · install · browser   │
│            one SQLite file          │
└──────┬───────────┬───────────┬──────┘
   Sandboxed    llama.cpp    BrowserOS
   commands     or Ollama    neo
```

- **Swift shows and asks. Rust decides and acts.** Swift holds no rules, so a screen bug can't weaken one.
- **Simple on purpose:** one Rust program, three threads, one function through which anything changes.
- **One task generates at a time.** A task waiting for you steps aside after 60 seconds, and only one task may write in a project.
- **A small keeper** ends engines and commands if the core crashes.
- **The core works without the app.** Tests drive it directly with a fake model.

## 2. Tech stack

| Part | Choice | Why |
|---|---|---|
| Core | Rust 1.99.1 | Memory-safe; types can require approval before action |
| App | Swift 6.4, SwiftUI + AppKit (Xcode 26 or later) | Native, no web engine |
| Models | llama.cpp `llama-server`, which comes with the app, and Ollama | Both already run your models |
| Isolation | macOS Seatbelt | Enforced by macOS; **marked deprecated by Apple** |
| Storage | SQLite | One local file, reliable |
| From macOS | `trash`, `curl`, `sandbox-exec`, `git` (Xcode) | Nothing to add |

- **Ten Rust libraries and no Swift ones.** The list, versions and reasons are in the [map](backend/0-MAP.md), section 5.
- Rust came from Homebrew without `rustup`, so the project can't switch Rust versions automatically. CI pins one.
- The Codex CLI (Apache-2.0, mostly Rust) is worth studying for its sandbox. Any copied code must be credited.

## 3. Folder layout

```
localsmith/
├ core/src/        the 24 files in the map
├ app/             Swift app
├ samples/         example messages, tested by both sides
├ attack-suite/    guardrail tests
├ evals/           model tests on real tasks
├ scripts/         build and check scripts
├ stage0/          the first experiments, kept as a record
└ docs/
```

- `guard.rs` uses nothing but its inputs, so it can be read and tested fully.
- Only `run.rs`, `keeper.rs` and the engine files can start programs, plus `project.rs` for git and `files.rs` for `trash`. Only `http.rs` and `install.rs` can open connections. A test checks this.

## 4. Messages

36 asks from the app and 13 kinds of event from the core, one JSON line each, at most 1 MB. All are listed in the [map](backend/0-MAP.md), section 7. Both sides are tested against the same sample file.

## 5. A task

```
queued → loading → working ⇄ waiting → checking → done
                     └→ stopped, failed, interrupted
```

- Your message is saved first, and **is** the task.
- Every changing action is saved as "starting" before and "done" after, so a crash can be explained. Nothing repeats automatically.
- Calls run one at a time, in order. If you deny one, the rest of that group is cancelled.
- A wrong tool call returns a short error so the model can correct itself.

The steps are in [Backend 1](backend/1-RUNTIME.md), sections 4–6.

## 6. Building the prompt

**What it is:** deciding what the model sees. Reading speed is the main delay: about 196 tokens/s for Inkling here.

**Order** (stable parts first, so the engine can reuse them; Inkling's template puts tools first, then instructions and effort)

| Part | Budget |
|---|---|
| App instructions | About 600 tokens |
| Tool descriptions | About 700; about 600 more with the browser |
| Project notes | At most 2,000 |
| Summary of older messages | At most 1,000 |
| Recent messages and results | The rest |
| Reserved for the reply | 4,096 |

**How it works**
- The order and text of the first parts never change within a chat, so later turns reread only what's new. In my test, later turns read only 4 to 260 new tokens each, because the rest was reused.
- Changing Browser, Plan mode, or Inkling's effort changes an early part, so the whole chat is reread. The app shows the likely time first.
- Inkling's thinking is kept within a chat, because removing it forces a reread. It's dropped when summarising or switching model.
- Long results keep their start and end. The model can ask for more.
- If a file is read again, the older copy is replaced with "[older version removed]" at the next summary, not before, to keep reuse working.
- Fake role markers are neutralised here (Guardrails, section 12).

**Summarising**
1. Starts when you ask, when you accept the offer at 80%, or automatically at 90%.
2. The model writes: goal, decisions, files changed, open problems, next step.
3. The last 4 messages, the task list and the project notes stay whole. If those are over about a quarter of the context, as in one long task, only the last steps that fit stay whole, and your latest message with them.
4. Your full chat stays visible; only what the model sees is shortened.
5. If summarising fails, nothing is removed and the task stops.

**Switching models** sends messages, tool calls and results. Thinking isn't sent. If it doesn't fit the new model, the app offers to summarise with the old model before unloading it.

**Counting tokens:** llama.cpp can count exactly. Ollama reports totals after a reply, so the split is an estimate and labelled.

## 7. Models

**Finding them**

| Source | How |
|---|---|
| Ollama | Its model list and details; cloud entries removed |
| GGUF files | Hugging Face cache, and folders you add |
| Draft and vision files | Recognised and attached to their model, not listed alone |

**What was on your Mac on 24 Nov 2026**, when this was designed

| Model | Engine | Reported abilities | Effort menu |
|---|---|---|---|
| Unsloth Inkling-2-Mini UD-IQ3_XXS | llama.cpp | Tools, thinking (from its template) | Low, Medium, High |
| Unsloth Qwen3.6-35B-A3B UD-IQ3_S | Ollama | Tools, thinking | Off, On |
| Unsloth Qwen3.8-27B IQ4_XS | Ollama | Tools, thinking | Off, On |
| Gemma 4 12B | Ollama | Tools, thinking | Off, On |
| Unsloth gemma-4-26B-A4B-it UD-IQ4_XS | Ollama | Tools | Hidden |
| Unsloth Muse-Glimmer-30B UD-Q3_K_XL, UD-IQ2_XXS | Ollama | Tools | Hidden |
| `gpt-oss:20b-cloud` | — | Remote | **Never shown** |

"Reported" means the engine says so. Models have come and gone since. Which ones were tested, and how each did, is in [evals](../evals/README.md).

**Loading, step by step**
1. Check nothing is generating, and no busy file exists.
2. Estimate memory: file, context, checkpoints, helper, and 1 GB more. A measured number replaces it after the first load.
3. Warn if it's unlikely to fit.
4. Unload the model Localsmith loaded before.
5. Start the engine, or ask Ollama to load.
6. Wait until it's ready, showing the time so far and the usual time. After 2 minutes, offer to cancel.
7. Send a tiny test message.
8. Mark it loaded.

If loading fails, the app shows the reason in plain words and offers the previous model. It doesn't switch on its own.

**llama.cpp settings**
- Private socket, random key in a file, offline, one chat at a time, 32k context set by Localsmith. The model's own default is a million.
- Context checkpoints limited to 2 (default 32), about 170 MB each by estimate.
- Prompt cache off. **This build's default is 8 GB**, which may be part of why swap grew in my tests.
- Inkling's draft model is used automatically when it fits too *(25 Dec; it said "3 GB to spare", which the code never checked)*: about 0.5 GB more, and 32–37 s against 38–50 s in a small test. There's no switch. In Stage 0 its answers were as good ([variants1](../stage0/results/variants1/README.md)). Unsloth Qwen4-35B-A3B UD-Q2_K_XL has one too, used the same way *(25 Dec)*.
- One official build comes with the app, fetched and checked by `make build` *(1 Jan 2027)*. You can choose another, such as Unsloth's.

**Ollama settings**
- The same context size is sent on every request. Qwen 3.6's own setting is 65k, and a different size makes Ollama reload.
- Cutting long prompts is turned off, so too long fails instead of losing its start.
- It unloads by itself after 15 minutes if Localsmith disappears.
- Unloading asks Ollama to release only models Localsmith loaded.

## 8. Tools, in detail

| Tool | Input | Output limit |
|---|---|---|
| `list_files` | Folder | 500 names in it, then what the folders inside hold, 3 deep, 3,000 letters |
| `search_files` | Words, or a pattern if nothing has them, and a folder or file, and which files (`*.rs`), if wanted | 100 lines, 20 file names |
| `read_file` | Path, start line, count | 2,000 lines, 30,000 letters |
| `create_file` | Path, text | — |
| `edit_file` | Path, exact old text, new text | — |
| `delete_file` | Path | — |
| `run_command` | Command | 6,000 characters |
| `update_tasks` | Whole list | 30 items |
| `propose_install` | Tool, packages, exact versions, reason | — |
| `submit_plan` | The plan, in Plan mode only | — |
| Eight `web_*` tools | While Browser is on (section 12) | 6,000 letters of a page |

- Descriptions say when to use each one, since Inkling tried `bash` first in all 6 of my test runs. For example: "Use `read_file`, not `cat`."
- **Code search:** exact words first, then a pattern if nothing has them *(25 Dec)*, read from the files each time. No index is kept. You left it out at first and asked for it on 22 Dec.

## 9. Auto-check

1. You set one command per project, such as `make test`. The app may suggest one, but you approve the exact text.
2. After a task edits files, it runs in the sandbox.
3. **Pass:** record it with a fingerprint of the files.
4. **Fail:** send the output to the model and let it fix things. Long output is cut as any command's is: the first 1,000 and last 5,000 characters, since the first error is often the cause.
5. After 3 tries, stop and show what's left.
6. If the command can't start or times out, it says "Couldn't run", not "Failed".
7. If test files or control files changed, say so beside the result.

## 10. Undo

- Each of your messages starts a checkpoint.
- Before the first change to a file, the core copies it, using macOS's space-saving copies where it can.
- Files are changed by **swapping** old and new in one step. If you saved at the same moment, it swaps back, so your save is never lost.
- The record holds: path, fingerprint before and after, and whether it was created or deleted.
- Undo previews, checks for your own edits, saves the current state, then restores.
- If restoring fails halfway, everything already restored is put back.
- A cleaner removes copies after 24 hours.
- **Commands can't be undone.** An experiment in Stage 3 copied the whole project before each command. It was quick enough for a limited form, which isn't built: it changes a guardrail, so it needs your OK ([write-up](../stage0/command-undo/README.md)).

## 11. Mission Control

**Where facts come from**

| Fact | Source | Model needed? |
|---|---|---|
| Waiting, running, failed | Core | No |
| Branch, last commit, uncommitted, unpushed | Read-only git | No |
| Notes and their dates | `PROGRESS.md`, `TASKS.md`, `TODO.md`, boards | No |
| Next unfinished step | Saved task list | No |
| "Next" line | The last line of a finished reply | No extra call |

**How it works**
1. Opens with saved data, then refreshes in the background.
2. Refreshes when you open it, or when a task changes state while it's open.
3. Projects are checked one after another, with a 3-second limit each. A slow one shows "Couldn't refresh" and its last known time.
4. Fixed rules sort everything. No model is involved.
5. Conflicts are shown, such as notes older than the last commit.

## 12. Browser

- The core connects to neo only when a chat turns browsing on. The port is a setting (9010 at first), because neo's docs say 9200 and your project uses 9010. It is always on this Mac.
- Our own code, no library. It connects five tools and checks their names and arguments against what was reviewed. neo updates itself and rewords descriptions, so those aren't checked. If a name or argument changed, the switch shows the change and asks once.
- Each call is checked, sent, and its result cleaned and shortened. Checking includes the page id (only tabs the core opened) and the tab's current site (GUARDRAILS section 13). Cleaning removes neo's tips and notes.
- It ends when the chat turns browsing off, the task stops, or neo closes.
- It reuses what an earlier browser project learned: search the page first, read one section, quote facts, limit steps.
- Tried with two models on three read-only tasks, three times each: Unsloth Qwen3.6-35B-A3B UD-IQ3_S (Ollama) had every fact right in 7 of 9 and was faster, Unsloth Inkling-2-Mini UD-IQ3_XXS (llama.cpp) in 8 of 9 ([result](../evals/browser/RESULT.md)).

## 13. Storage

One folder, one SQLite file with **eight tables**: projects, chats, messages, actions, copies, models, settings, log. Long outputs and undo copies are ordinary files grouped by chat. The layout, what's kept how long, and how deleting works are in [Backend 2](backend/2-FILES.md), sections 10–13.

## 14. The Swift app

| Part | Job |
|---|---|
| CoreClient | Starts the core, sends and receives messages |
| AppModel | Current state for the screens |
| Chat view | Long list in AppKit, so streaming stays smooth |
| Approval panel | Separate, small, docked above the message box; no web or formatted content |
| Panels, menus, Settings | SwiftUI |

- Screens never read or change project files directly, except the read-only preview the core supplies.
- Only the messages near the screen are kept in memory.

## 15. Speed and memory targets

These are targets to test, not measurements.

| What | Target |
|---|---|
| App and core memory, without the model | Under 120 MB |
| Opening the app | Under 1 second |
| Opening a chat with 1,000 messages | Under 0.3 seconds |
| Delay added by the core per step | Under 50 ms |
| Stop takes effect | Under 1 second |
| App use while idle | Under 1% of one processor core |

## 16. When things go wrong

| Problem | What happens |
|---|---|
| Engine not found | Setup screen says what's missing |
| Engine crashes | Task interrupted; offers to reload |
| Ollama not running | Its models are greyed out with "Start Ollama" |
| Ollama reachable from other devices | Settings models page warns |
| Out of memory | Task stops; offers a smaller model or context |
| Bad tool call | Short error to the model; stops after 5 |
| Project folder moved | Project marked missing; you choose it again |
| Disk full | New changes blocked, since undo can't be saved |
| neo not running | Browser switch explains it |
| neo reachable from other devices | Browser switch warns |
| Core and app versions differ | Clear error; reinstall |
| Disk can't swap files (some USB and network drives) | Project opens read-only, with the reason |
| Power loss mid-action | Checked at next opening; shown as happened, didn't, or unknown |

## 17. Testing

| Kind | What it checks |
|---|---|
| Unit | Each Rust and Swift part |
| Fake model | Whole tasks, with scripted replies; no real model |
| Attack suite | 278 guardrail tests (1 Jan 2027) |
| Crash tests | The core is stopped by force at every step of a save and a tool call |
| Real engines | Load, stream, tools, stop, unload; run on your Mac only |
| Model evals | Real coding tasks, scored by tests |
| Screens | Main flows, VoiceOver, keyboard |
| Soak | 8 hours of scripted use; memory and leftovers |

- CI runs everything that needs no real model, and only when started by hand.
- Real-model runs wait for other evals to finish, and use one model at a time.

## 18. Packaging

- The app contains the Swift program, the core and one official llama.cpp build *(1 Jan 2027)*. Models aren't included.
- **Not for the Mac App Store:** its sandbox doesn't suit an app that runs your commands.
- For you: built on your Mac. For others: build from source first, then a signed and notarised download, which needs a paid Apple Developer account.
