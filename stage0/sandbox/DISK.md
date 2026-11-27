# Disk limit and Swift packages (Stage 0.1)

**What it answers:** does the keeper's new disk limit stop a command filling the disk, without stopping ordinary work? And does Swift's older build system work in our sandbox?

**Not run yet.** It needs your go-ahead. Its own checks: [selftest_disk.py](selftest_disk.py), 12 of 12, with pretend sandboxes. Sandbox rules: [profile.sb](profile.sb), draft 7, unchanged.

## The change ([keeper.rs](../runner/keeper.rs), about 30 lines)
- Each time it looks (every 50 ms), the keeper reads free disk space. It stops the command below **5 GB**, or **10 GB** below where it started, as in GUARDRAILS section 10.
- It refuses to start if it can't read free space, and stops the command if that fails later.
- A test can set smaller limits through one setting the command never sees. This test uses 300 MB, so it never has to fill 10 GB.
- **It applies to every program the keeper starts, so the model engine too.**

## Steps
1. Make a temporary folder and build the keeper. Stop if there are under 20 GB free.
2. A normal command with the real limits finishes.
3. The command can't see the limit setting.
4. **600 MB in 10 MB files, against 300 MB:** it must be stopped. The same with no real limit must finish, so we know the command works. It reports how far past 300 MB it got.
5. **600 MB written and deleted as it goes:** it must not be stopped.
6. **A floor above today's free space:** stopped at once. With no floor, it finishes.
7. **Notes:** another program of ours writes 400 MB outside while a command just waits (I expect a wrong stop, as the design says), and 20,000 empty files (I expect no stop).
8. **Swift, notes only:** build and run one small package with the older build system, with and without Swift's own sandbox. Full output is saved.
9. Delete the folder.

5 checks and 5 notes. About 2 to 5 minutes, mostly Swift (my guess). No model, no network, no downloads.

## What it touches on your Mac
| Thing | What happens |
|---|---|
| Your files and projects | Not touched |
| Disk | At most about 600 MB at a time in its own folder, removed as it goes |
| Other programs | Only its own, ended by the keeper |

## Limits
- One Mac, one disk. Other disks and nearly full disks aren't tried.
- Very many tiny files use little space, so the limit won't catch them.
