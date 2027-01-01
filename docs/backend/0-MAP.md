# Backend map: start here

The whole backend on one page: what each part is, what every button does, where it's saved, and how it stays small. Details are in [1-RUNTIME.md](1-RUNTIME.md), [2-FILES.md](2-FILES.md) and [3-MODELS.md](3-MODELS.md).

**Built, Stages 1 to 7.** This began as the design and is updated as parts change; [DECISIONS](../DECISIONS.md) says why. Memory and size numbers are targets unless marked as measured. *(Stage 0)* marks what had to be proven before building.

---

## 1. In one picture

```
Localsmith.app (Swift)          shows things, asks you
      │  private pipe
localsmith-core (Rust)
      │
   pipe.rs ──► queue.rs ──► task.rs ──► engine (llama.rs or ollama.rs)
   (your clicks) (whose turn) (the loop)      the model
                               │
                            act()   ◄── the only way anything changes
                               │
                            guard.rs   allow, ask, or block
                               │
             files.rs   run.rs   install.rs   browser.rs
                               │
                            db.rs   one SQLite file
```

**The whole loop, in plain words**

1. Take the next task.
2. Build the prompt and ask the model.
3. Save the reply.
4. For each thing it wants to do: check the Guard, ask you if needed, do it, save the result.
5. Go back to 2 until it stops asking for things.
6. Run your check command. Done.

## 2. Simple-code rules

1. **One Rust program, one folder, 24 files.** No separate libraries inside it.
2. **No async.** Three plain threads (section 3). Easier to read, test and stop.
3. **One way in:** every change goes through one function, `act()`.
4. **One place for state:** the database. A task can stop at any point and continue from what's saved.
5. **No file over its limit in section 4, no function over 60 lines.** A file starts at 500 at most; more needs a reason, in DECISIONS.
6. **An interface only when two things use it.** There's one: `Engine`, for llama.cpp and Ollama.
7. **Use what macOS has** before adding a library: `trash`, `curl`, `sandbox-exec`, `git`.
8. **Ten Rust libraries, no Swift ones.** A new one needs a written reason.
9. **No setting unless you'd really change it.**
10. **Every rule has a test that fails when the rule is removed.**

## 3. Three threads

| Thread | Does | Memory |
|---|---|---|
| **Pipe** | Reads your clicks, answers at once, or passes work on | Tiny |
| **Worker** | Runs the one active task | One reply at a time |
| **Side** | Small jobs: Mission Control facts, finding models, cleaning | One job at a time |

- Run tests uses a short-lived fourth thread, so it doesn't hold up the model or Mission Control.
- **Stop** doesn't wait for the worker. The pipe thread closes the model's connection or ends the command, and the worker notices.
- There's one worker because one model runs at a time. That removes a whole class of bugs.

## 4. The files

| File | Lines, at most | Job |
|---|---|---|
| `main.rs` | 190 | Start, check, quit |
| `pipe.rs` | 480 | Messages with the app |
| `proto.rs` | 890 | The message types |
| `db.rs` | 1735 | All database reads and writes |
| `queue.rs` | 260 | Whose turn; one writer per project, Run tests included; Allow and Deny for changed tests; the 60-second rule |
| `task.rs` | 2390 | The loop and `act()` |
| `prompt.rs` | 480 | Build, count, summarise, fake markers |
| `engine.rs` | 160 | The `Engine` interface and reply events |
| `llama.rs` | 450 | llama.cpp, the built-in one included |
| `ollama.rs` | 330 | Ollama |
| `models.rs` | 490 | Find, read headers, will it fit |
| `http.rs` | 440 | Small local HTTP reader, also used for neo; which addresses are public |
| `tools.rs` | 670 | The model's tools: check input, call `act()` |
| `guard.rs` | 510 | Every rule. No reading, writing or network |
| `paths.rs` | 380 | Safe file opening |
| `secrets.rs` | 350 | Secret and control files, hiding keys, and keys, cards and IDs that never go to a website |
| `files.rs` | 1290 | Read, search, edit, create, delete, undo, all or only the tests you denied |
| `run.rs` | 980 | Sandbox, run, limits, stop, tool folders |
| `keeper.rs` | 120 | Ends things if the core dies |
| `project.rs` | 620 | Add, remove, git facts, notes |
| `mission.rs` | 500 | Mission Control |
| `install.rs` | 445 | Install cards and Check |
| `browser.rs` | 1250 | neo: its tools, addresses, tabs, redirects; the model's web tools; names that always ask or are refused; quote checking |
| `mac.rs` | 345 | The only file with unsafe code: memory, process and folder calls |
| **Total now** | **about 15,600** | Counted 1 Jan 2027, without tests |

The design guessed about 8,500. The Swift app is about 8,400 lines; the guess was 5,000.

## 5. Libraries

| Library | Version | For |
|---|---|---|
| serde, serde_json | 1.0.229, 1.0.157 | Messages |
| rusqlite | 0.43.0 | Database, with SQLite inside |
| rustix | 1.1.6 | Safe file calls, including swap |
| libc | 0.2.191 | Memory and process calls |
| sha2 | 0.11.1 | Fingerprints |
| ignore | 0.4.35 | `.gitignore` |
| regex-automata | 0.4.19 | Patterns in `search_files`; `ignore` already brings it in |
| similar | 3.2.1 | Diffs |
| getrandom | 0.4.3 | Random ids |

Versions and licences were checked on crates.io on 24 Nov 2026, and again with everything they bring in on 3 Dec ([Stage 0.9](../../stage0/results/deps1/README.md)): 51 libraries, all permissive (MIT, Apache-2.0, Unlicense, plus Zlib for `foldhash` and Unicode-3.0 for `unicode-ident`), no known problems. `similar` is Apache-2.0 only, so its licence text ships with the app. `regex-automata` was added on 25 Dec with your OK; it was already among them, so nothing new came with it.

**Swift:** none. Markdown and code colours are small files of our own. The earlier choice for code colours runs a JavaScript engine, which costs memory.

## 6. What I cut

| Before | Now | Why |
|---|---|---|
| 12 Rust sub-projects | 1 program, 24 files | Easier to follow |
| 22 Rust libraries | 10 | Less to load, update and trust |
| 2 Swift libraries | 0 | Lower memory |
| Async with many parts messaging each other | 3 threads, direct calls | Simpler to read and stop |
| 21 database tables | 8 | Most were one column |
| 40 message types | 36 | Several did the same thing |
| Generated Swift types | Written by hand, one shared sample file tested by both | No generator to maintain |
| Numbered events and replay | Reload the chat | A pipe doesn't lose messages |
| Approval id **and** one-time code | One random id that works once | Same protection |
| Shell parser | A short reader and a list of risky words; anything it can't be sure of is red | The sandbox is the real limit |
| File watcher | Check when you look | No constant background work |
| Blobs with use counts | One file per long output | Deleting is simple |
| Weekly database check and read-only repair mode | Quick check; a damaged file is kept aside | Rare; the rest wasn't worth it |
| MCP library for neo | Our own code | Five tools only |
| 1 GB prompt cache, 4 checkpoints | Off, 2 | Saves up to 1.4 GB |
| Install gateway and 8-fact audit | Network for one fixed command; 4 facts | Biggest single piece of code |
| Chained activity log | Plain list | Only caught accidents |
| Separate handoff-note call | The reply's last line, "Next: …" | No extra model time |

**Not cut**, because each protects you: the Guard, the sandbox, swap-saving, undo copies, "starting/done" records, the keeper, and all the attack tests.

## 7. Every button, mapped

**36 messages from the app to the core.**

| You do | Message | Code | Saved in |
|---|---|---|---|
| Open the app | `chat.list`, `mission.get` | db, mission | projects (last git facts and notes) |
| New chat, first send (also `+` on a project) | `chat.create` | queue → task | chats, messages |
| Send | `chat.send` | queue → task | messages |
| Scroll up | `chat.open` (50 at a time) | db | — |
| Rename, move, model, effort, mode | `chat.set` | db | chats |
| Browser on or off, accept neo's changed tools | `chat.browse` | browser, http | chats, settings |
| Delete chat | `chat.delete` | db, files | Removes rows and files |
| Export | `chat.export` | db | A file you choose |
| Summarise older messages | `chat.summarise` | prompt | messages |
| Stop, or remove from queue | `task.stop` | pipe | messages |
| Type while it works | `task.steer`, `task.unsteer` | task | Memory, until read |
| Allow, Deny, Always allow, plan buttons, Run, Keep going | `answer` | guard → task | actions |
| Check (install) | `install.check` | install | actions |
| Open model menu | `model.list` | models | models |
| Unload model | `model.unload` | engine | — |
| Pick a model | `model.fit` | models | models |
| Window hidden or shown | `memory.watch` | pipe | — |
| Add project | `project.add` | project, paths | projects |
| Check command, notes, `.env`, rename | `project.set` | project | projects |
| Remove project | `project.remove` | db | projects |
| Run tests | `project.check` | queue, run | projects (last result) |
| Files panel, open a file, `@` | `files.list`, `files.read`, `files.find` | paths, files | — |
| Allow or Deny changed tests | `tests.answer` | queue, files, run | messages, copies |
| Undo | `undo.preview`, `undo.apply` | files | copies, actions |
| Hide in Mission Control | `mission.hide` | mission, db | settings (kept apart from Settings) |
| Settings | `settings.get`, `settings.set` | db | settings |
| Activity | `log.get` | db | — |
| Clear the activity log | `log.clear` | db | log (one line saying so) |
| Settings, Data: storage used, FileVault | `data.get` | db, files | — |
| Delete everything | `data.delete` | main | Removes the folder |

**Buttons that reuse one of these**
- Typing while an approval waits is `chat.send`; the core denies the approval first.
- Continue and Try again send an ordinary message you can see.
- Stop everything is `task.stop` for all.
- Trust a changed engine is `settings.set`.
- Remove an always-allowed command is `project.set`, with `forget`.
- A file you attach in Recents goes with `chat.send`, from the Mac's file window.
- Picking a model asks `model.fit` first. If it doesn't fit, you're asked; Load Anyway is `chat.set` (or `chat.create`, on New) with `anyway: true`.
- The model in use is asked about with `model.fit` too, while it isn't loaded: as a chat opens and every 5 seconds. Nothing is loaded by it.
- Load Anyway on a "doesn't fit" problem is `chat.send` with "Continue" and `anyway: true`. Either way, only that chat's next task loads its model though it doesn't fit.

**Done by the app alone:** opening and closing panels, resizing, tabs, themes, Open in editor, Show in Finder, Copy path, menus.

**What the core tells the app:** `text`, `step`, `ask` (approval), `ended` (an approval is over), `task`, `tasks` (the model's list), `steer`, `testing` (Run tests), `model`, `memory`, `context`, `mission`, `error`.

## 8. Every feature, mapped

| Feature | Code | Table | Guard rule tested |
|---|---|---|---|
| F1 Models | models, llama, ollama | models | No cloud; fits; unchanged |
| F2 Effort | prompt, engines | chats | — |
| F3 Switching | task, prompt | chats | — |
| F4 Memory card | mac | — | — |
| F5 Context ring | prompt | messages | — |
| F6 Recents | tools | chats | No file or command tools |
| F7 Projects | project, paths | projects | Refused folders; remove changes nothing |
| F8 Files | files, paths, secrets | actions, copies | Paths, secrets, control files |
| F9 Commands | run | actions | Sandbox, limits |
| F10 Modes | guard | chats | Every cell of the table |
| F11 Plan | tools, guard | messages | Nothing changes before your click |
| F12 Stop, steer | pipe, task | messages | Stop within 1 second |
| F13 Undo | files | copies | Your edits are kept |
| F14 Auto-check | run, task | actions | Only the app says "passed" |
| F15 `@file` | files | messages | Secrets ask |
| F16 Tasks | tools | chats | Model only |
| F17 Files panel | paths | — | Read-only, no secrets |
| F18 Summarising | prompt | messages | Nothing lost if it fails |
| F19 Mission Control | mission, project | settings | Can't approve |
| F20 "Next" line | prompt, mission | messages | Labelled as the model's |
| F21 Notifications | App | — | Can't approve |
| F22 Browser | browser, http | actions | Sites, addresses, clicks |
| F23 Data | db, files | all | Deleted means gone |
| F24 Setup for others | models | — | The README; nothing is downloaded |
| F25 Installs | install, run | actions | Fixed command, no scripts |

## 9. Memory

**Without a model: 120 MB at most** for everything. Window graphics (the buffers macOS keeps for drawing) are counted apart: up to about 57 MB while a reply streams, about 4 MB when still ([Stage 0.6](../../stage0/results/chat1/README.md)).

| Part | Target | How |
|---|---|---|
| App | 90 MB | No web engine, no JavaScript, no Swift libraries |
| Core | 25 MB | No async runtime; SQLite cache 2 MB |
| Keeper | 2 MB | Only while a model or command runs |

**Rules that keep it low**
- 50 messages of one chat in memory; older ones load when you scroll.
- Long outputs stay on disk. The screen shows the first lines.
- The Files panel loads a folder when you open it, and one file at a time, up to 2 MB.
- Closed panels and other chats hold nothing.
- No background watching or timers while hidden, except the running task.
- Replies go to the screen as they come, not collected twice.

**With Inkling: about 14.2 GB at most**, down from about 15 GB by storing context memory in 8 bits, and 13.7 GB without its helper. Stage 0 measured 13.5 GB at most with 16-bit context. Details are in [3-MODELS.md](3-MODELS.md), section 4.
- One model at a time, unloaded after 10 idle minutes.
- The helper loads only if it fits beside the model *(25 Dec)*.

**Checked by:** a test that opens, chats, switches and closes for 8 hours. Memory must end within 10 MB of where it began.

## 10. Build order

| Order | Files | You can then |
|---|---|---|
| 1 | main, pipe, proto, db, mac, keeper | Open the app |
| 2 | engine, http, llama, ollama, models, prompt, queue, task | Chat |
| 3 | guard, paths, secrets, files, run, tools, project | Use the agent |
| 4 | Undo and checks in files and run | Undo, auto-check |
| 5 | install, mission | Installs, Mission Control |
| 6 | browser | Browse |

Each row works and is tested before the next begins.
