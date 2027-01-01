# Backend 1: how it runs

Start with [0-MAP.md](0-MAP.md). **Built, Stages 1 to 7.** *(Stage 0)* marks what had to be proven before building.

---

## 1. Programs

| Program | When | Job |
|---|---|---|
| `Localsmith.app` (Swift) | Always | Screens |
| `localsmith-core` (Rust) | Always | Decides and acts |
| The same core, as a **keeper** | While a model or command runs | Ends it if the core dies |
| `llama-server`, or Ollama | While a model is loaded | The model |

**Keeper:** the core holds one end of a pipe. If the core dies, the pipe closes, and the keeper stops what it started. It's needed because macOS doesn't do this by itself, and a leftover model holds about 12 GB. It finds a command's programs by a marker file their sandbox may write into but not replace, and never ends anything numbered before itself. *(Passed for commands, and for models: [12 of 12 crashes](../../stage0/results/crash2/README.md).)* At start the app checks this rule, and that a sandboxed command can't read another program's environment. If either fails, it runs no commands.

## 2. Opening

1. The app starts the core.
2. The core takes a lock, so only one runs.
3. It ends leftovers from a crash (section 7).
4. It opens and checks the database.
5. It sends the chat list and saved Mission Control.
6. The side thread finds models and refreshes facts.

No model loads. Target: under 1 second.

## 3. The pipe

One JSON message per line, at most 1 MB.

```json
{"id":41,"ask":"chat.send","chat":12,"text":"Fix the rounding","files":["src/cart.py"]}
{"id":41,"ok":{"message":310}}
{"event":"text","chat":12,"text":"I'll read the file"}
{"event":"ask","approval":"k7Q2…","kind":"edit","fingerprint":"b41c…","shows":{…}}
{"id":42,"ask":"answer","approval":"k7Q2…","fingerprint":"b41c…","say":"allow"}
```

- Every ask gets one answer.
- Text is sent about 20 times a second, not per word.
- The approval id is random and works once. A wrong id, wrong fingerprint or late answer means Deny.
- No message can run a command, write a file, or approve several things.
- If the core restarts, the app reloads the open chat.
- Engines and commands never inherit the pipe.

## 4. Sending a message

1. **Your message is saved**, marked "queued".
2. The worker picks it up.
3. The model loads if needed.
4. The prompt is built and sent.
5. Text streams in. It's saved every second, so a crash loses little.
6. The reply is saved.
7. Each tool call goes through `act()` (section 6).
8. Steering messages are added. Back to 4.
9. No more calls: run your check command if files changed.
10. The evidence line is saved, marked "done".

**The message is the task.** There's no separate task record. Its state is one word: queued, loading, working, waiting, done, stopped, failed, interrupted.

**Secrets** aren't in the database, so a secret you allowed is held in the core's memory until that task ends and added when the prompt is built. After a crash it's gone, and the model sees "[secret not saved]" and must ask again.

**The limits** (30 steps, 60 minutes, repeats, broken calls) are counters checked at step 4.

## 5. Whose turn

`queue.rs` picks the first that can run:

1. A task you just answered
2. A task you just sent
3. The oldest waiting one

It skips a task whose project is being written by another.

**The 60-second rule:** a task waiting for you holds the model for 60 seconds. Then, if another can run, it steps aside. Nothing special is stored, because everything needed to continue is already in the database. When you answer, it goes first.

**One writer per project:** held from a task's first change until it ends, including while it waits for you. Reading is always allowed.

**Sleep:** a step cut off by sleep is asked again. An action that had started follows section 7.

## 6. `act()`: the only way anything changes

```
facts → guard.decide → Allow ──────────────┐
                     → Ask → you → facts again → Allow
                     → Block → tell the model
Allow → save "starting" → do it → save "done"
```

1. **Facts:** the real file, its fingerprint, mode, limits.
2. **Decide:** the Guard answers allow, ask or block, from facts alone.
3. **Ask:** saved as "waiting" and shown. Expires in 10 minutes. A message you type meanwhile denies it and goes to the model.
4. **After you allow:** facts are gathered again. Anything changed means asking again.
5. **"Starting" is written to disk** before anything happens.
6. **Do it.** `files.rs`, `run.rs`, `install.rs` and `browser.rs` accept only a value the Guard made, so skipping the Guard doesn't compile.
7. **"Done" is saved**, with the result.
8. The result is cleaned, shortened and labelled for the model.

Reading skips 5. Calls run one after another, in order. If you deny one, the rest of that group is cancelled.

## 7. After a crash

Anything saved as "starting" but not "done":

| Action | Check | Shown as |
|---|---|---|
| Edit, create, delete | Fingerprint now | Happened, didn't, or "changed by something else" |
| Command, install, web click | Can't know | "May have happened" |

- Nothing repeats by itself.
- A leftover model or command is ended only if its number **and** start time match.
- Waiting approvals are cancelled.
- The task shows "Interrupted" with Continue.

**Tested by** stopping the core by force at every step of sections 4 and 6.

## 8. Commands

1. The Guard allows it. If a secret file has a second name (a hard link), or a folder can't be looked into, it's refused.
2. A sandbox profile is written for this project.
3. The keeper runs `sandbox-exec … /bin/bash -c "<exactly what you approved>"`.
4. No input, no login files, a fixed short list of variables.
5. The first 40 KB and last 160 KB of output are kept, in a file.
6. Time, memory, process count and free disk space are checked every second. *(Disk: [passed 5 of 5](../../stage0/results/disk1/README.md) in the test keeper.)*
7. At the end, everything it started is stopped. *(Passed: hiding, replacing itself, tampering. Many programs at once isn't tested.)*
8. Files in the project are compared with a list taken before, however many there are, and changes are named. Changes in a build folder (`target`, `node_modules` and the like) are one line with a count.

**The warning before it runs** uses a short list: deleting, overwriting with `>`, `git reset`, and so on. Anything with pipes, loops or substitutions is simply marked "complex" and red. The sandbox is the real limit.

## 9. Auto-check and Run tests

The same code. It runs your check command in the sandbox and saves: exit code, output file, and a fingerprint of the project's files.

It needs the project to itself. If a task is writing there, Run tests waits and says so.

"Out of date" isn't watched for. It's worked out when shown, by comparing that fingerprint.

## 10. Mission Control

One function gathers, one sorts. It runs on the side thread when you open the page, and when a task changes state while it's open.

| Fact | From |
|---|---|
| Needs you, running, done | Messages and actions in the database |
| Branch, last commit, uncommitted, unpushed | Three read-only git commands, 3 seconds at most |
| Next | Unfinished Tasks, then the board, then notes, then the model's "Next:" line |
| Tests | Last check |

Git runs in a sandbox with no writing in the project, no network, and your global settings off. The project's own programs are off too: hooks, fsmonitor, filters, the signature checker, a partial clone's server, and anything set inside a submodule.

A project's words (notes, commit messages, branch names) are shown as one plain line: 200 letters at most, keys hidden, and letters that hide or reverse shown as codes such as `<U+202E>`.

## 11. The "Next" line

The model is told to end a finished task with one line starting "Next:". It stays in the saved reply; Mission Control reads it from there, up to 200 characters, labelled as the model's words. If it's missing, Mission Control uses the other sources. No extra model call.

## 12. Installs

1. The model proposes package names, exact versions and a reason.
2. The core builds the command from a fixed pattern, with the official registry named and scripts off.
3. **Check** shows four facts, fetched with macOS's `curl`:

| Fact | From |
|---|---|
| Age of this version | The registry |
| Licence | The registry |
| Known security problems | osv.dev, one service for npm, PyPI and Rust |
| Install script | The registry (npm) |

4. Run is refused if the lock file or settings name another registry. A uv install is also refused if `pyproject.toml` uses `dynamic`. Otherwise **Run** allows https (port 443) for that one command only. `localhost` stays blocked, secrets stay unreadable, and no program inside the project or private folders may start. *(Passed for npm, pip, uv and Cargo, [76 of 76](../../stage0/results/install3/README.md). On 14 Dec each of the six tools, pnpm and bun too, installed a real package.)*
5. Changed files are shown. Undo covers the manifest and lock file.

**What's lost:** the earlier design limited the network to registry addresses through its own gateway. Here the command may reach other addresses over https. That's acceptable because the app writes the command, package code doesn't run, and it can't read secrets. It's about 600 fewer lines.

## 13. Quitting

Ask if a task is running → deny what's waiting → stop the command → save → unload Localsmith's model → close the database. After 5 seconds it's forced.

## 14. If a part fails

| What | Then |
|---|---|
| App crashes | The pipe closes; the core stops everything and exits |
| Core crashes | Keepers stop everything; the app restarts it once |
| Model engine crashes | Task "Interrupted"; offers to reload |
| Database can't be written | The task stops before its next action |
| Core is out of date | "App and core don't match" |
