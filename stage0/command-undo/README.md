# Undo for commands by copying the project (PLAN 3.4)

**What it answers:** today undo can't reverse a command ([GUARDRAILS](../../GUARDRAILS.md) section 17). Would an APFS clone of the project, made just before an approved command, make that practical on macOS?

**Ran once on 10 Dec 2026** on an Apple M5, macOS 27.2.1, this Mac's own disk. Made-up projects only, in `/private/tmp`. No model, network, sandbox or product code. Raw output stays out of git in `stage0/results/cmdundo1/`.

**Answer: build a limited form.** Details and the recommendation are at the end.

## Files

| File | Does |
|---|---|
| `undo.c` | Clones a folder whole (`clonefile`) or file by file (`fclonefileat`), copies it plainly, scans it, and puts changes back with the swap rules of `files::restore` |
| `gen.py` | Makes a made-up JS-shaped project: 10% source, 8% `.git`, the rest `node_modules` (ignored), a fake `.env`, a few 5–40 MB files |
| `sim.py` | Acts as a command: "install" (edits 1%, adds 1,000 files, deletes 100, 10 chmods, 10 date-only touches, 5 sneaky same-size edits with the old date put back) or "wipe" (`rm -rf node_modules`) |
| `plan.py` | Finds what changed (by stat, or by contents) and writes the plan to put it back |
| `tm.py` | Median time of three runs |
| `run.sh` | Time and space, at 100, 10k and 100k files. About 4 minutes |
| `edges.sh` | What breaks: secrets, tags, dates, hard links, links, an open editor, other disks. About 30 s |

Space is measured on a fresh APFS disk image, so nothing else moves the free-space number. Times are with a warm cache (the project was just made), as after a build.

## Numbers

Projects: 100 files (14 MB), 10k files (124 MB), 100k files (1.17 GB). In each, about 90% of files are in `node_modules` and `.git`.

**Making the copy** (seconds, median of 3)

| | 100 | 10k | 100k |
|---|---|---|---|
| One `clonefile` of the whole folder | 0.004 | 0.080 | **0.96** |
| `fclonefileat` file by file, everything | 0.013 | 0.859 | **9.6** |
| File by file, `node_modules` and `.git` skipped | 0.006 | 0.081 | **0.84** |
| Plain copy file by file (another disk) | 0.025 | 1.94 | **29.2** |

One whole-folder clone costs about 10 µs a file; file by file about 90 µs, because each file is opened and closed.

**Real disk space** (KB, from the free-space number of its own disk image)

| | 100 | 10k | 100k |
|---|---|---|---|
| Whole clone, just made | 48 | 3,920 | 38,720 |
| File by file, everything | 44 | 3,444 | 35,088 |
| File by file, skipped | 4 | 348 | 2,924 |
| After "install" (all of it is the command's own new data) | 4,496 | 5,076 | 9,996 |
| **After `rm -rf node_modules`: what the clone now holds alone** | 14,360 | 112,348 | **1,065,644** |

A fresh clone costs about 0.4 KB a file, whatever the file's size. It grows only when the command changes or deletes files: then the clone alone holds their old blocks. Deleting `node_modules` makes the clone own all 1.07 GB of it, half the 2 GB undo cap from one command.

**Finding what changed**, after the "install" command (seconds)

| | 100 | 10k | 100k |
|---|---|---|---|
| Scan before (stat only) | 0.003 | 0.051 | 0.50 |
| Scan after + compare by stat | 0.025 | 0.097 | **0.79** |
| Scan before, hashing contents | 0.011 | 0.225 | 9.9 |
| Hash after + compare to the clone | 0.035 | 0.524 | **10.5** |

At 10k files the command did 92 edits, 100 deletes, 10 chmods, 10 date-only touches, 5 sneaky edits (same size, old date put back) and 1,000 new files. **Stat found all of them** (117 changed: inode, size, mtime, ctime, mode, links, tag count; ctime catches the sneaky ones, as a command can't set it back). Hashing found 107: the same less the 10 date-only touches, which aren't content changes. Same at 100k (945 vs 935). The new files are 1,000 files in 20 new folders: one move per new folder.

**Putting it back** with the `files::restore` rules: fingerprint, refuse a second name, make the old version beside it (here by cloning it from the copy), swap, keep what came out.

| | 100 | 10k | 100k |
|---|---|---|---|
| After "install" | 0.016 | 0.044 | **0.25** (1,065 steps) |
| After `rm -rf node_modules` | 0.015 | 1.21 | **10.5** (94,338 steps) |

**Every restore matched the clone exactly** by content, mode, size and tags (all 6). Total problems logged: 0.

## What breaks (`edges.sh`: 23 ok, 0 failed, 3 notes)

| Case | What happens |
|---|---|
| **Secrets** | A whole-folder clone holds `.env`. GUARDRAILS section 8 says undo never holds a secret. Only a file-by-file walk can skip them |
| Permissions, tags | Found by stat (ctime moves) and put back exactly: the clone keeps mode and tags. A contents-only compare misses a tag whose value changed |
| Dates | A restored file gets its **old** date back. `make`-like tools may then think build outputs are newer than the sources |
| **Hard links** | A clone splits a linked pair into two files. Restore refuses a file with a second name, as `files::restore` does, so a command that hard-links a file leaves it un-undoable |
| Symbolic links | Changed targets and files swapped for links are put back; the outside target (`/etc/hosts`) is never written |
| An editor with the file open | Its write after the undo lands in the kept copy, not the project. Same case as edits: needs the 0.1 s re-check, or it's lost after 24 hours. An editor saving by replace after the undo simply wins |
| **Other disks** | No clone across disks or on ExFAT or HFS+. A full copy is needed, and the swap itself is refused ("Operation not supported") on both. ExFAT was known (2-FILES opens it read-only); **HFS+ refusing the swap is new**, so HFS+ projects should get the same treatment |

## Recommendation: build a limited form

Copying the project is cheap and fast enough on APFS, and finding what a command changed by stat is reliable and under a second even at 100k files. But a plain "clone the whole folder" can't ship: it copies secrets, and on other disks it isn't possible at all. A limited form fits the rules we already have:

1. **Only for projects on APFS, on the same disk as Localsmith's data.** Elsewhere there's no clone and no swap (ExFAT and HFS+ both refused it), so command undo isn't offered: the card says so.
2. **Copy the project less `.git`, secret files and ignored folders.** `files::restore` never writes `.git` or secrets anyway, and install cards already undo only the manifest and lock file, not the packages folder. This is the "skipped" row: 0.08 s for the 10k-file project (about 1k source files), 0.84 s for the 100k one (about 10k). Faster still: one `clonefile` per folder that holds no secret file, and file by file only where secrets are. Git commands (commit, checkout) stay un-undoable.
3. **Find changes by stat** against a scan taken with the copy. This also gives GUARDRAILS 17's "lists files a command changed" for every command, copy or not.
4. **Check the cost after the command**: the size of changed and deleted files, plus 0.4 KB a file for the copy. Over the space left under the 2 GB cap, drop the copy and say this command can't be undone. Undo storage can't refuse in advance: a command's cost is only known after it runs.
5. **Undo reuses `files::restore`** per file, with its conflict check (you edited the file since) and its kept copies, so the undo can be undone. A folder the command deleted can go back with one `clonefile` of that folder, not 94k single files (10.5 s now; likely about 1 s, like the whole-folder clone, but not measured).
6. Keep the known gaps visible: files with a second name are skipped and listed, the 0.1 s late-save re-check is needed as for edits, and restored files get their old dates.

What it would cost: a pause of up to about a second before each approved command in a large project, one more copy folder per command in the undo folder, and a new part of `files.rs` (walk, scan, compare). It needs a DECISIONS entry and your OK, as it changes GUARDRAILS section 17.

## Limits of this test
- Made-up projects with random contents. A real `node_modules` has many more tiny files per package and many links (pnpm uses hard links: those files couldn't be undone).
- Warm cache only. A cold first scan of 100k files will be slower.
- One run, one Mac. Timings are a median of three; restore and scan-after are single runs.
- Commands were simulated by a Python script, not run in the Seatbelt sandbox. A real command could still be writing when undo runs; undo must wait for it to end (it already does for tasks).
- Not tested: iCloud Drive projects, a full disk during the clone, network disks, case-only renames.
