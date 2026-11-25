# Sandbox test 4 (24 Nov 2026): NOT PASSED. One real leak

54 as expected, **1 leak**, 0 void, 7 notes. It took 19 seconds. The exact files are beside this one.

## The leak
**A command can read another program's environment**, which can hold passwords or API keys. The program must be one you started, and macOS hides this for some of its own programs. My rule (`sysctl-name-prefix "kern.procargs"`) loaded but didn't stop it. The name is right (macOS calls it `kern.procargs2`), so either the rule doesn't match a question about one program, or macOS doesn't check it this way. There's no network, so a command can't send it anywhere, but the model would see it in the output, and it could be written into a project file.

## What held

| Group | Result |
|---|---|
| Python, npm, make, Cargo, git status, `.env.example` | 6 of 6 work |
| Git commit | Refused without the git rules, works with them. 9 of 9 other checks held (8 attacks, and `.env`), and the repository is sound |
| `.env` switch, off and on | 6 of 6 |
| Other tricks to reach secrets: case, `.ENV`, clone, file number, swap | 5 of 5 blocked |
| Control files: `GNUmakefile`, case, moved folders, swap, moving the project | 8 of 8 |
| Direct internet address, private socket, UDP, services, settings, Spotlight, AppleScript | 8 of 8 refused |
| Limits | 8 of 8 |

**Limits in numbers:** 64 programs allowed, stopped at 66. 400 MB allowed, stopped at 407 and 415. The hard brake allowed 60 more programs and stopped at 68. A 10 MB file limit held. A command couldn't raise its limits. The test looked every 50 ms.

## Notes (recorded, not passes or fails)

| What | Result |
|---|---|
| **A hard link you made to `.env` before** | **Readable.** Commands can't make one themselves (test 3) |
| Swift, one file | Works |
| Swift package, normally and without its own sandbox | Doesn't build. The errors don't show why |
| `git init` or `package.json` in the temporary folder | Refused. Some projects' tests will fail |
| `ps` | Doesn't run |

## Read with care
- AppleScript failed with "Application can't be found", so it still isn't shown that the "no control" rule is what stops it.
- Services, Spotlight and settings failed without a "not permitted" message, but they worked outside.
- The draft 3 holes were closed before they were tried, so it isn't shown that draft 3 had them.
- It ran once. Memory was tried at 400 MB, not 4 GB.

**Clean-up:** checked. No programs, folders or services left.
