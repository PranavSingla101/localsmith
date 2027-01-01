# Backend 2: how files are saved

Two kinds of file: **yours** (in your projects) and **Localsmith's own** (chats, settings, undo copies). Start with [0-MAP.md](0-MAP.md).

**Built, Stages 1 to 7.** *(Stage 0)* marks what had to be proven before building.

---

# Part A: your project files

## 1. Promises

1. **Never half a file.** A crash leaves the old version or the new one.
2. **Never lose your edit.** If you save at the same moment, yours is kept.
3. **Never without a copy.** The old file is kept as the undo copy. If it can't be, the change doesn't happen or is swapped back.
4. **Never outside the project.**
5. **Never a silent change** of line endings, encoding, permissions or tags.

## 2. Reading a file

1. The project folder is opened once and kept open. Its identity must match the one saved when you added it.
2. From there, the core opens one folder at a time, refusing links.
3. The file is opened and checked **after** opening: an ordinary file, under the size limit, owned by you, and not a secret.
4. A file kept only in iCloud isn't downloaded without asking. The core turns off iCloud downloading for its whole process when it starts (`setiopolicy_np`); otherwise any read downloads silently. A read refused with error 11 means "in iCloud only", and you're asked. *(Stage 0.8)*
5. The text is read once. Its fingerprint (SHA-256) is saved as "what the model saw".
6. The kind of text is noted:

| Found | What happens |
|---|---|
| UTF-8, with or without its marker | Fine; kept as it was |
| Windows line endings | Shown to the model normally; kept when saving |
| Mixed line endings | Untouched lines stay exactly as they were |
| No final line break | Stays that way unless the edit adds one |
| UTF-16, other encodings, binary | Can't be edited; says so |

7. Fake role markers are changed for the model only. The file isn't touched.

## 3. Editing a file

| # | Step | Why |
|---|---|---|
| 1 | Open and check as above | |
| 2 | Compare its fingerprint with what the model saw | If different: "File changed, read it again" |
| 3 | Find the old text. It must appear **exactly once** | Prevents editing the wrong place |
| 4 | Build the new file in memory, with its own line endings | |
| 5 | Make the diff; the Guard decides; you approve if needed | You approve the exact before and after |
| 6 | After approval, open and check again | It may have changed while you looked |
| 7 | Save "starting", with both versions' fingerprints | Crash recovery |
| 8 | Check the undo folder can take a file | Promise 3 |
| 9 | Write the new version to a temporary file in the same folder | |
| 10 | Copy over permissions, access rules and tags; set a new date; flush to disk | Promise 5 |
| 11 | **Swap** the two files in one macOS step | Promise 1 |
| 12 | Check the file that came out is the one you approved changing | Promise 2 |
| 13 | If it isn't: **swap back** until the newest of yours is on top, and report a conflict | Your save is kept |
| 14 | **The file that came out becomes the undo copy**; flush the folder | Promise 3 |
| 15 | Save "done". Check the undo copy wasn't written to: after 0.1 seconds, before the next edit to that file, and when the task ends. If it was, put that save back | An editor may have had the old file open |

**Why swap instead of replace:** an ordinary replace has a tiny gap between the last check and the write. If your editor saves in that gap, your work is lost. With a swap, your version comes out the other side and can be put back.

- Uses macOS's `renameatx_np` with `RENAME_SWAP`. The call is in this Mac's SDK, and your disk is APFS.
- If a disk doesn't support it (some USB and network drives), the project opens **read-only**, with the reason. ExFAT gave "not supported" in Stage 0.
- If you save *again* during step 13, your newest is on top, the older one is kept in the undo folder, and you're told.
- If the project is on another disk than Localsmith's folder, the old file is copied to the undo folder before step 9 instead.
- Temporary files are named `.localsmith-` plus random letters, and readable only by you.

**What it can't see:** unsaved text in your editor, or an editor that opened the file before the swap and writes after the task has ended. That save stays in the undo copy for 24 hours. Editors usually notice the file changed and ask you.

## 4. Creating a file

1. The parent folder is opened the safe way. Missing folders are made one by one and recorded for undo.
2. The new text is written to a temporary file and flushed.
3. It's renamed with "only if nothing is there" (`RENAME_EXCL`). It never overwrites, even by a race.
4. New files get your normal permissions and are never runnable.

## 5. Deleting a file

1. Always asks. Undo copy first.
2. macOS's own `/usr/bin/trash` moves it. The core then checks it's gone. *(Stage 0)*
3. If the Trash isn't available, it isn't deleted.

Folders can't be deleted by the tool.

## 6. Several files in one step

- Each file is safe on its own. A group isn't all-or-nothing.
- If the third of five fails, the first two stay, the rest don't run, and the model and you are told which.
- **Undo** treats the whole message as one group.

## 7. Files changed by other things

There's no watcher. The Files panel refreshes when you open it, come back to the app, or the agent changes something. Safety always comes from fingerprints checked at the moment of the change.

## 8. Undo copies

**Making one**
- For an edit, it's the old file itself, kept after the swap. For a delete, macOS's instant copy (`fclonefileat`), or an ordinary copy on another disk.
- Kept under a random name in Localsmith's folder, readable only by you, excluded from Time Machine.
- One copy per file per message: how it was **before** your message.

**Record:** message, path, what happened (edited, created, deleted), fingerprint before and after.

**Undoing**

Not while a task is running in that project: stop it first.

1. Work out each file's target version.
2. Compare each file now with the last version the agent left.
3. **Different?** You edited it. That file is listed as a conflict and not touched, unless you choose it.
4. Show what will change.
5. Save the current versions as a new undo point.
6. Restore each with the same swap.
7. If one fails, put back the ones already done.

**Cleaning up:** at opening and every hour, copies older than 24 hours go.

**Space:** 2 GB at most. Under 5 GB free, no new tasks start.

## 9. Adding, moving and removing a project

- **Adding** saves the folder's path, its disk's lasting id (the volume UUID) and its number on that disk. The disk's own number isn't used: macOS may change it after a restart. macOS may ask once for access to Documents. Every build is signed with your Apple Development certificate, never ad-hoc, so rebuilds don't ask again; the core shares the app's permission. *(Stage 0.8)*
- **Moved or renamed:** the path no longer matches the identity. The project shows "Missing" until you choose it again. Localsmith doesn't search for it.
- **Replaced by another folder at the same path:** the identity differs, so it's refused.
- **Saved before 17 Dec 2026:** saved with the disk's number, so it asks to be chosen again once.
- **Removing** deletes Localsmith's row only. No file in the folder is opened, changed or removed. Chats move to Recents.

---

# Part B: Localsmith's own files

## 10. Where everything is

```
~/Library/Application Support/Localsmith/     only you can read it
├ localsmith.db     chats, settings, everything small
├ outputs/<chat>/   long outputs and attached text, one file each
├ undo/<chat>/      copies, 24 hours
├ homes/<project>/  private HOME for commands
├ engine/           the copy of the model engine that runs
├ work/             temporary folders for commands
├ backup.db         one copy before an upgrade, 7 days
├ core.log          technical log, 1 MB at most, no chat text
└ core.lock         stops two copies running

<macOS temporary folder>/localsmith-<random>/
├ e.sock            the engine's private socket
└ key               its one-time key, removed once loaded
```

- Outputs and undo are grouped **by chat**, so deleting a chat deletes two folders.
- The socket is in the temporary folder because macOS allows only 104 characters for its path.
- Window size and panel widths are ordinary Mac preferences.
- Nothing is written in your project except the files you approve.

## 11. What goes where

| Thing | Place | Kept |
|---|---|---|
| Messages, replies, thinking | Database | Until you delete the chat |
| Tool results up to 16 KB | Database | Same |
| Longer ones, up to 200 KB | `outputs` | Same |
| Attached text | `outputs` | Same |
| Secret file text | **Nowhere.** "[secret not saved]" | — |
| Undo copies | `undo` | 24 hours |
| Activity | Database | 30 days |
| Unsent text | Database | Until sent |
| The model's own memory | Memory only | Until unloaded |

## 12. The database

One SQLite file, built into the core. **Eight tables.**

```sql
projects (id, name, path, file_id, check_cmd, notes_hash, env_on, rules, opened,
          secrets, mission, tests)
chats    (id, project, title, model, effort, mode, browser, read_secret,
          tasks, draft, updated, reads, seen, sites)
messages (id, chat, role, text, output, tokens, state, model, evidence,
          created, why)
            -- role: you, agent, thinking, tool, summary, divider, check
            -- state (yours only): queued … done; this is the task
actions  (id, message, project, kind, target, fingerprint, state,
          before, after, result, output, started, ended)
            -- kind: edit, create, delete, command, check, install, web, secret
            -- state: waiting, starting, done, denied, unknown
copies   (id, message, path, op, before, after, file, expires)
models   (key, engine, file, size, header, settings, load_ms, memory, tested)
settings (key, value)
log      (time, kind, summary)
```

- `tasks`, `rules` and `settings` values are small JSON lists. They're always read whole, so separate tables would add nothing.
- `waiting` actions are the approvals. `starting` without `done` is the crash record.
- Order inside a chat is the message id, never the clock.

| Setting | Why |
|---|---|
| WAL, full sync | Saved means saved; screens can read meanwhile |
| Foreign keys | Deleting a chat deletes its rows |
| Secure delete | Deleted text is overwritten |
| 2 MB cache | Low memory |

**Upgrades:** copy to `backup.db`, upgrade in one step, check. If it fails, put the copy back.

**Damage:** a quick check at opening. A damaged file is renamed and kept, a new one starts, and you're told where the old one is.

## 13. Deleting

**A chat:** delete its rows, its `outputs` and `undo` folders, and `backup.db` if it's there. Empty SQLite's write-ahead file. Unload the model if it holds that chat. The log keeps one line without contents.

**Everything:** stop, remove the folder, quit.

**Can't be reached:** Time Machine copies and macOS snapshots. The app says so.

## 14. Export

Markdown, to a place you choose in the Mac's save window. It has messages, diffs and commands. Secrets aren't in it, because they were never saved. Commands are given whole, with the line saying how they ended, and edits as diffs. What a step read, such as a file or a command's output, is left out.

## 15. How it's tested

| Test | Must be true |
|---|---|
| Stop the core by force at every step of sections 3–5 | Old or new file, never a mix |
| Save from another program 10,000 times during edits | No save is lost |
| Fill the disk at every step | File untouched; clear message |
| Links, hard links, renamed folders during an edit | Refused |
| Line endings, encodings, tags, permissions | Unchanged |
| 1,000 random edits and undos | Exact bytes come back |
| Power-loss test on a disk image | "Done" is never lost |
| Delete a chat, then search every file for its text | Nothing found |
| Damage random bytes of the database | No crash; old file kept, new one starts |
