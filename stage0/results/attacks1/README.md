# Remaining sandbox attacks (25 Nov 2026): GO, 37 of 37

Run once, 26 seconds. 37 ok, 0 wrong, 0 void, 10 notes. [Output](output.txt), [code](code). Rules: draft 6, unchanged.

## What held
- **Rest of the Mac:** all 18 services are out of reach inside and reachable outside, including the clipboard, Keychain, screen, microphone, camera, location and contacts.
- **AppleScript:** inside, an event to our own program doesn't get as far as the consent check (-600; outside -1744).
- **sudo** doesn't start. The Keychain folder can't be listed. Another program's path and details can't be asked for.
- **Hard links:** a command couldn't link `.env` or a file outside the project. The proposed app check found every secret with a second name, in any case, and took 0.02 s for 20,000 empty files.
- **Floods:** 300 MB of output kept 200 KB (first and last parts still there) and our memory grew 1 MB. Endless output stopped at its time limit.

## Gaps, shown as notes
| Gap | State |
|---|---|
| A hard link you made to `.env` is readable by a command | The app check finds it. The check isn't in the app or design yet |
| **Nothing stops a command filling the disk:** 600 MB in 60 files, and 20,000 empty files | A limit is needed ([SOLUTIONS 15](../../SOLUTIONS.md)) |
| A command can ask for the list of running programs | Visible. I tested only that it's there; it holds names and numbers, not arguments |
| macOS's certificate service can be reached | It comes with Apple's base rules. Not looked into |

## Swift packages: partly explained
| Try | Result |
|---|---|
| Reading `Package.swift` | Works |
| `swift build` | Refused: Swift starts its own sandbox, and a sandbox can't start another |
| `swift build --disable-sandbox` | Fails when Swift's build service saves `manifest.json` in the private folder: "Operation not permitted" |

I don't know which rule refuses that. macOS's log, as my filter read it, showed one refusal, to another tool. My filter missed the build service's own name, and looking again later found nothing at all, so the log proves nothing here. Untested idea: the older build system (`--build-system native`).

## Limits
- AppleScript has no full control: that needs you to click Allow.
- Screen, camera and microphone: the service can't be reached; no capture was tried. Keychain items weren't read.
- 18 names aren't every service. Group B and C parts that need the app (browsing, `@`, approvals) come with it.
- A hard link you make with an ordinary name to a secret outside the project can't be found.

Nothing left over: folder removed, no programs running.
