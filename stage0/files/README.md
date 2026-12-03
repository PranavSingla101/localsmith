# File-saving test

**What it answers:** does saving by swap keep the promises in [2-FILES.md](../../docs/backend/2-FILES.md), section 1?

**Test 2 ran once on 24 Nov and [passed 29 of 29](../results/files2/README.md), with limits listed there.** [Run 1](../results/files1/README.md) went well but missed two parts. The code compiles, and the script's syntax is checked. It uses no sandbox, model or network.

## Steps
1. Make a temporary folder and build the small test program there.
2. **Race:** another program saves 10,000 times while the agent edits the same file. Once by replacing the file, once by writing into it, as many editors do. No save may be lost.
3. **Crashes:** stop it by force at each of 9 steps. The file must be old or new, with a correct undo copy and no spare files.
4. **Details:** line endings, UTF-8 marker, permissions, tags, access rules, date.
5. **Conflict, and eight creates at once.**
6. **Other disks:** a full APFS disk and an ExFAT disk, both as small disk images. If the ExFAT one isn't there, it says VOID.
7. **An editor that had the file open**, writing 20 ms and 500 ms after the swap. New in test 2.
8. **Trash:** one tiny file.

About 4 minutes.

## What it touches
- Its own folder in `/private/tmp`.
- Two 12 MB disk images, attached hidden, then removed.
- **One small test file stays in your Trash** (`localsmith-test-….txt`).

## Found while writing it
Three problems in the design, fixed in the document:
1. Copying the file's details also copied its **old date**, so tools would miss the change.
2. An editor that already had the file open could save into the **old** copy after the swap. So the old copy is kept as the undo copy and checked again 0.1 seconds later, before the next edit to that file.
3. Swapping back needed a loop, in case you save yet again meanwhile.

**Still a limit:** an editor that opened the file before the swap and writes after the task has ended. That save stays in the undo copy for 24 hours.

## The last two checks (3 Dec)
- `icloud.c`: a cloud-only file in iCloud Drive: spotted, refused with downloading off, then read and saved by swap once allowed.
- `tcc/`: a tiny signed app and helper that read one file in `~/Documents`, to see when macOS asks. `tcc/build.sh STAMP IDENTITY` builds it (`-` for ad-hoc).

Both [passed](../results/files3/README.md).
