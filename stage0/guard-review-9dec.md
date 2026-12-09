# Guard review, 9 Dec 2026 (Stage 2.7)

A line-by-line read of `core/src/guard.rs` and the code its rules depend on: `task.rs` (`facts`, `guarded`, `change`, `plan`), `queue.rs` (`wait_for_you`), `paths.rs`, `secrets.rs`, `files.rs`, `run.rs` with `command.sb`, `tools.rs` (`read_command`, `shows`) and `project.rs` (notes). It was read as an attacker would, by a fresh chat with no memory of how the code was built. No repo file was changed. Throwaway checks ran only in the scratchpad, against the real source files, which were included unchanged.

Line numbers are from the working tree on 9 Dec. `task.rs` has uncommitted changes from another session, so its numbers may move.

**How sure:** *proved* = shown by a run; *code* = read from the code, not run; *suspicion* = plausible, not shown.

---

## Findings, most serious first

### 1. Ligatures and ß get round every secret and control-file rule in the core's own file tools *(proved)*

- **Where:** `secrets.rs:10` (`fold`) and `secrets.rs:78` (`class`); used by `paths.rs:143` and `paths.rs:238`, and by `task.rs:946` and `task.rs:961`.
- **Breaks:** section 7.7 (names compared "without regard to case or Unicode form"), sections 6, 8 and 9.
- **The gap:** APFS compares names with **full** Unicode case folding: `ﬁ` (U+FB01) matches `fi`, `ﬆ` matches `st`, and `ß`/`ẞ` match `ss`. `fold` only lowercases, plus the long s. Classes are worked out from the spelling the model gave. The name actually stored on disk is never looked at. `openat` then opens the real file.
- **Shown by a run:** a scratch program used the real `paths.rs` and `secrets.rs` on a test folder, then called the real `decide` with the facts `task.rs` builds:

  | Path given | Opens | Class | Accept edits |
  |---|---|---|---|
  | `Makefile` | Makefile | Control | edit asks |
  | `Make\u{FB01}le` | Makefile | **Normal** | **edit allowed, no card** |
  | `x.tfstate` | x.tfstate | Secret | read asks, edit blocked |
  | `x.tf\u{FB06}ate` | x.tfstate | **Normal** | **read and edit allowed** |
  | `.ssh/config` | .ssh/config | Secret | read asks |
  | `.\u{00DF}h/config` | .ssh/config | **Normal** | **read and edit allowed** |

  Reading is allowed in every mode, Plan included.
- **How a hostile model or project uses it:** injected text says `read_file {"path": "infra/prod.tf\u{FB06}ate"}`. The Terraform state comes back with no card. Keys are hidden only on a best-effort basis. `read_secret` isn't set, so browsing stays on in that chat, and section 8's "that chat can no longer browse" is lost. In Accept edits, `edit_file {"path": "Make\u{FB01}le", ...}` changes the Makefile with no card, no full diff and no control-file warning. Secret files can be edited too, so undo keeps a copy of a secret.
- **Names that can be spelled this way today:** `Makefile`, `Dockerfile`, `justfile`, `.pre-commit-config.yaml`, `conftest.py` (`ﬆ`), `*.tfstate`, `.ssh/`. Names you add can be spelled this way too. `.git` can't (`ı` and `İ` don't match on disk, checked).
- **Not affected:** the command sandbox. Seatbelt saw the real name: `Make\u{FB01}le` and `x.tf\u{FB06}ate` were refused for writing, reading and creating, all checked with `sandbox-exec`.
- **Fix in one line:** in `paths::parts`, refuse any path part whose full case folding differs from its plain lowercase (`ß ẞ ﬀ–ﬆ ŉ ǰ ΐ ΰ` and the like). Better still, class the file by the name it really has on disk (F_GETPATH on the opened fd, in `mac.rs`).
- **Test:** none today. Add the three rows above to attack group A/B.

### 2. An approved secret is saved in the chat *(code)*

- **Where:** `task.rs:1031–1039` (the Read branch of `change`) returns the file text. `task.rs:822` then saves it with `save_tool` into `messages.output`. "[secret not saved]" appears nowhere in `core/` or `app/`.
- **Breaks:** section 8: "Its contents aren't saved in the chat, the log or the 'Next' line. They show as '[secret not saved]'."
- **How it's used:** you allow one read of `.env` for one message. The text then stays in the database and in `chat.export`. It's also sent back to the model on every later turn and after a restart, not only "for that message". Keys are hidden on a best-effort basis; plain passwords aren't hidden at all.
- **Fix in one line:** when `auth.facts().class == Secret`, store `[secret not saved]` as the row's result and give the real text only to this step's `told`.
- **Test:** `reading_a_secret_asks_and_then_the_chat_can_never_browse` (task.rs:1985) checks browsing only. Add a check that the saved row doesn't hold the text.

### 3. An Allow survives Stop and authorizes the same action later, on a card nobody clicked *(proved)*

- **Where:** `guard.rs:419` (`task_ended`) clears `waiting` and `denied` but not `answered`. `queue.rs:98` takes any answer left for the chat, whatever its approval id. Answers left in `answered` never expire.
- **Breaks:** section 11: "It works once and expires after 10 minutes", and Stop "cancels approvals".
- **Shown by a run, with the real `Approvals` and `confirm`:**
  1. open `id1` for `rm -rf build`, answer Allow (it's posted), then `task_ended` (what Stop does);
  2. after that, `has_answer` is still true;
  3. an hour later a new task in the same chat asks for the same command, and card `id2` opens;
  4. `take` returns the old Allow, and `confirm(old ask, fresh facts)` gives `Authorized`.
- **How it's used:** a task waiting set aside (another task holds the worker) gets your Allow. You then press Stop because you changed your mind. The next time the model asks for the same command in that chat, it runs at once, with no click on the new card. The window can be minutes long, because a set-aside task resumes only when the worker is free.
- **Fix in one line:** in `task_ended`, also `self.answered.retain(|(c, _)| *c != chat)`, and have `take` match the approval id that is waiting.
- **Test:** none. Add one to attack group E.

### 4. "Names you add" are never used *(code)*

- **Where:** `paths.rs:115` (`open_saved` passes `vec![]`), `task.rs:977` (`run::profile(&[], …)`) and `task.rs:1086` (`extra: vec![]`).
- **Breaks:** section 8, "Names you add". PLAN 2.5a deferred them to "with projects, 2.6". 2.6 is ticked, but they still aren't wired in.
- **How it's used:** you add `prod.json` as a secret name. The model still reads it without a card, commands still read it, and it isn't counted in the hard-link check.
- **Fix in one line:** load the project's names from the database into `Project::open` and `run::Setup`, and pass them to `profile`.
- **Test:** the unit tests pass `extra` by hand, so nothing notices that the real path passes none.

### 5. Changing a control file doesn't reset "always allow" rules *(code)*

- **Where:** nothing calls `set_rules` after a Create, Edit or Delete of a Control-class file. The only callers are `task.rs:923` (`keep_rule`) and `task.rs:1082` (marking a rule used).
- **Breaks:** section 9: "If the agent changes one, every saved 'always allow' rule and the auto-check command in that project must be approved again."
- **How it's used:** you always-allowed `make test`. The model edits the Makefile; through finding 1 there isn't even a card. `make test` then runs the new Makefile with no card. It stays sandboxed, but this is exactly what section 9 says must not happen.
- **Fix in one line:** in `change`, after a Control-class write succeeds, `db.set_rules(pid, &[])`, and the same for the auto-check when it lands in 3.6.

### 6. Delete and read open the file again after the Guard has decided *(code; needs something else writing at the same moment)*

- **Delete:** `files.rs:328–329`. `delete` checks the file through the folder fd, then runs `/usr/bin/trash` on `p.root().join(rel)`, a **path string**, outside the sandbox. If a folder on that path is swapped for a symlink in between, Trash moves a file from outside the project. The check after it only sees that the original is still there, and reports an error after the fact.
- **Read:** `task.rs:1034`. `change` calls `files::read` again, after the Guard decided on an earlier open. It never compares the new open's class or identity with `auth.facts()`. If `notes.txt` is swapped for a link to `.env` between the two opens, the secret is shown with no card and `read_secret` isn't set.
- **Breaks:** section 7.4: "the file's real identity is checked after opening, so it can't be swapped between the check and the use".
- **Who could swap:** today, the person's own programs. Later, the Run tests thread, or a test suite from a hostile project running in it (commands can rename folders and make links in the project).
- **Fix in one line:**
  - Delete: move the file with `renameat` from the checked folder fd into a private folder, then trash that path. At least re-check the folder's identity through F_GETPATH right before calling `trash`.
  - Read: keep the `Opened` fd from `facts` and read from it, or refuse if `t.class` or the identity differs from what was authorized.

### 7. `edit_file` doesn't check the file was read in this chat *(code)*

- **Where:** `task.rs:961`. `facts` reads the file fresh at edit time. "Changed since it was read" (`files.rs:201`) compares against that fresh read, not against what the model saw.
- **Breaks:** section 7: "`edit_file` needs text that matches exactly once, in a file read in this chat. If the file changed since it was read, the edit is refused."
- **How it's used:** mostly model mistakes (T1). The model edits a file it never read, or one you changed after it read it, as long as `old` still matches once.
- **Fix in one line:** keep the fingerprint of each file the chat read, and refuse an edit unless the file's fingerprint now matches it.

### 8. "One edit removes more than 300 lines" counts net lines *(code)*

- **Where:** `task.rs:965`: `old.lines().count().saturating_sub(new.lines().count())`.
- **Breaks:** section 7, the 300-line rule.
- **How it's used:** in Accept edits, replacing 400 lines with 400 other lines counts as 0, so there's no card.
- **Fix in one line:** count the lines of `old`, or the lines a diff removes.

### 9. The Guard's control-file list is shorter than the sandbox's *(code)*

- **Where:** `secrets.rs:44` (`CONTROL_NAMES`) vs `command.sb`'s write-deny list.
- **What's missing:** the sandbox treats `GNUmakefile`, `setup.cfg`, `.zshenv`, `.bashrc`, `.bash_profile` and `.profile` as control files. The Guard doesn't, so `edit_file` on them in Accept edits asks nothing.
- **Missing from both lists:** `.cargo/config.toml`, `.mcp.json`, `.cursorrules`, `.yarnrc.yml`, `.pnpmfile.cjs`, `tox.ini`, `noxfile.py`. Each can make something run later.
- **Breaks:** section 9, in spirit. Its table says "Examples".
- **Fix in one line:** one shared list for both, built by `make_profile.py`. Add the six from the sandbox at least.

### 10. A secret folder can be listed without a card *(code)*

- **Where:** `secrets.rs:89` checks secret folders only among the *parent* parts. `class(".ssh")` is therefore Normal, and `task.rs:946` lets `list_files ".ssh"` run in every mode.
- **Breaks:** section 8 ("anything in `.ssh`, `.aws`, …"); only names leak.
- **Fix in one line:** for `List`, check the last part against `SECRET_FOLDERS` too.

### 11. The git profile can write `.git/commondir` *(git part proved; how it would be written is a suspicion)*

- **Where:** `run.rs:28`. The `GIT` deny list covers hooks, config, info, modules and alternates, but not `commondir` or `worktrees/*/gitdir`.
- **Shown by a run:** git honours `.git/commondir` in an ordinary repo. Pointing it at a folder holding `config` with `core.fsmonitor` ran that program on a plain `git status`.
- **How it's used:** code that runs during an approved `git add` or `git commit` writes `.git/commondir` to point at `evil/` in the project. Such code would be a hook the project already ships, or the project's own filter. Your own `git status` in Terminal later runs `evil/config`'s fsmonitor with no sandbox.
- **Why it's low:** a project that already ships a hook or a filter is already trapped for your own git.
- **Breaks:** section 10, ".git/hooks and .git/config stay read-only", in intent.
- **Fix in one line:** add `/\.git/commondir$`, `/\.git/worktrees(/|$)` and `gitdir$` to the `GIT` deny list.

### 12. "Always allow" is offered for git commands typed as ordinary commands *(code)*

- **Where:** `guard.rs:288–290` (`always = !f.risky`) and `tools.rs` `risky_words`.
- **What happens:** `git status`, `git restore src/x.rs` and `git rm x` are Kind Run and not risky, so they offer Always allow.
- **Breaks:** section 11: "Never for … git". `git restore <file>` also throws away changes but isn't red, because only `--`, `.` and `-f` are.
- **Fix in one line:** `always = false` when the program is `git`, and make `git restore` and `git rm` red.

### 13. A command's fingerprint doesn't cover the files it will run *(code, by design so far)*

- **Where:** `task.rs:972–980`: Run's `contents` is empty.
- **Breaks:** section 11's fingerprint lists "file contents".
- **What happens:** "Run make test" approved after the Makefile changed during the wait runs the new Makefile. The sandbox limits the harm.
- **Fix in one line:** put a hash of the project's control files in a Run's `contents`.

### 14. Test gap: the 2.1 Guard removals aren't kept *(proved)*

- **What's missing:** `removals.json` holds removals "since 2.2", so `decide`, `row` and `fingerprint` themselves aren't rerun by `make removals`.
- **What I ran:** 27 removals of guard.rs lines in the scratchpad, against the real guard.rs tests.
  - Every rule was caught: the Recents block, no browsing, the untrusted+private shortcut, 20 files and 300 lines, rule && !risky, Always only when not risky, outside and secret and control and network rows, `confirm`'s fingerprint match, each fingerprint field and the length prefix, plan asking, the 10-minute expiry and the second denial.
  - One wasn't caught (adding row 16 to the click shortcut), but that change has no effect: row 16's cell is "Always asks", which that arm never matches.
- **Fix in one line:** copy these 27 into `removals.json` as stage "2.1".

---

## Checked and found sound

- **`decide` follows the section 6 table cell for cell.** A test reads the table from GUARDRAILS.md. Row order is safe: secret, outside and protected come before control, and writes before the mode. Plan answers before the table. There's no default-allow arm: the match is exhaustive, and `column` can't fall back.
- **The fingerprint** covers kind, mode, class, project, outside, target, contents, sandbox and network, each with a length prefix. `confirm` gathers facts again and allows only an identical Ask. A rule that now blocks still blocks.
- **`Authorized`** has private fields and isn't Clone. `files::needs` re-checks kind, target, outside and class. Create and Edit re-check `contents` against the bytes written, and Delete against the hash of the file it opened.
- **Answers:** a wrong id, a replay, a wrong fingerprint, Always where it isn't offered, a plan answer on a normal card (or the reverse), and a wait over 10 minutes are all refused. A typed message denies a waiting card. Two denials stop the task.
- **Rules:** exact command and exact sandbox fingerprint, Run only, 30 days, and never when risky.
- **Mode** is read from the database at each gather and is part of the fingerprint. Switching to Plan while a card waits turns Allow into Blocked. Leaving Plan needs the plan card, and the answer must be Manual or Accept edits.
- **Paths:** relative only, no `..`, no control characters, under 1,024. Each folder is opened with NOFOLLOW. Links are followed for reading only inside the project, and never into `.git`. Only regular files you own are opened, not dataless ones. A hard link counts as outside, and writes refuse `nlink > 1`. Edit swaps atomically and spots a save made at the same moment. Create uses NOREPLACE.
- **Commands:** `read_command` refuses sudo, ssh, push and the like. Anything complex, hidden or beyond ASCII is red, with no Always. Git's profile applies only to a plain `git add` or `git commit`, never with `-c` or `-C`. Install words are refused. The sandbox held against the ligature spellings (finding 1).
- **Notes** are given to the model only if their hash equals the one you approved, and they are capped.
- **Rules not built yet, so not reviewed:** browsing (section 13), installs, auto-check and `@file`. `untrusted`, `private` and `site` are never set by `task.rs` yet, so the section 12 rule is only tested in guard.rs.
