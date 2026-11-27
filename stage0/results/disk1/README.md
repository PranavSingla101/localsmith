# Disk 1: the disk limit and Swift packages (28 Nov 2026)

Run once, at the user's OK: `disk_test.py run ../results/disk1`. Steps: [DISK.md](../../sandbox/DISK.md). Sandbox draft 7, the keeper with the disk limit. No model, no network.

**Result: 5 of 5 checks passed. GO for the disk limit. Swift packages still don't build.**

## Checks

| Check | Result |
|---|---|
| A normal command, real limits (5 GB floor, 10 GB drop) | Finished |
| The command can't see the limit setting | Not seen |
| 600 MB against a 300 MB limit | Stopped, "too much disk", after 343 MB, in 0.6 s. A control with no limit finished |
| 600 MB written and deleted as it goes | Not stopped (at most 10 MB used) |
| A floor above today's free space | Stopped at once, "too little disk", 0.3 s |

## Notes

| Note | What happened |
|---|---|
| How far past the limit | 343 MB written against 300 MB, so about 43 MB over |
| Another program writes 400 MB while a command waits | **The command was stopped.** As expected: the keeper sees the whole disk, not who wrote to it. The message says why |
| 20,000 empty files | Not stopped, 2 MB used. Tiny files aren't caught, as expected |

## Swift packages, older build system (`--build-system native`)

Both tries failed, so Swift packages stay a known cost.

| Try | Error |
|---|---|
| Without Swift's own sandbox | "I/O error (code: 1) while reading …/output-file-map.json", a file in its own scratch folder. **Why isn't known**; that folder may be written and read |
| With Swift's own sandbox | "sandbox_apply: Operation not permitted": Swift can't start its sandbox inside ours. Expected |

Swift also warns that the older build system will be removed, so making it work wouldn't last.

Raw outputs: `swift-1.txt`, `swift-2.txt` (kept locally, not committed).
