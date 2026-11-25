# The remaining sandbox attacks (Stage 0.1)

**What it answers:** do the last attacks fail, do floods stay harmless, and why don't Swift packages build?

**Run once, 25 Nov: [passed, 37 of 37](../results/attacks1/README.md), with gaps listed.** Its own checks: [selftest_attacks.py](selftest_attacks.py), 18 of 18, with pretend sandboxes. The rules are [profile.sb](profile.sb), unchanged (draft 6).

## Steps
1. Make a temporary folder with pretend projects and **fake** secrets. Build the keeper and one small test program of ours.
2. **Hard links:** show the known gap, then try the proposed app check (look for secret files with more than one name, refuse commands if any). A command also tries to make such links, to `.env` and to a file outside.
3. **Rest of the Mac:** ask whether 18 macOS services can be reached: clipboard, Keychain, screen, screen recording, microphone, camera, location, contacts, permissions and others. **It only asks; nothing is sent, captured or recorded.**
4. **AppleScript:** one program of ours sends an event to another of ours. Consent boxes are switched off, so none appears and nothing can be controlled.
5. **sudo:** only `sudo -V` (prints its version). **Keychain:** list the folder, output thrown away. **Other programs:** ask for our own sleeping program's path and details.
6. **Floods:** 300 MB of output, endless output, output that isn't text, a program left holding the output.
7. **Notes only:** 600 MB in 60 files and 20,000 empty files, to see whether anything stops them (I expect not). Then three Swift builds, saving their full output and macOS's own list of refusals.
8. End our own programs and delete the folder.

37 checks plus notes. About 2 to 4 minutes (my guess), mostly Swift. No model, no downloads, no network.

## What it touches on your Mac

| Thing | What happens |
|---|---|
| Your files, projects, `.env` files, clipboard, screen, camera, microphone | Not touched |
| Keychain | The folder is listed once outside and once inside; thrown away. No items, no test keychain |
| `sudo` | Prints its version, outside and inside. No password, no login attempt |
| macOS's log | Reads refusals by Swift, clang and ld since the test began. It keeps only those lines, with your home folder's path shortened |
| Other programs | Asks for the size of the list of running programs. Only our own are ended |
| Disk | Up to about 600 MB at a time, removed as it goes. It won't start with under 20 GB free |

## How to read it
**ok** good. **WRONG** doesn't hold. **VOID** proves nothing. **note** only recorded. **GO** needs no WRONG and no VOID.

## Weak spots
- **AppleScript has no full control.** Outside, macOS answers "would need consent" (-1744), so nothing is ever delivered. Inside, the event must not get even that far. A full control would need you to click Allow.
- **Screenshots, camera, microphone:** it shows the services can't be reached, not that a capture fails. I won't try one: if the block failed, it would capture your screen.
- **Keychain items:** not read. Reaching the Keychain service and listing the folder are tried instead.
- A hard link to a secret **outside** the project, made by you with an ordinary name, can't be found by the check.
- Other ways to reach a service may exist; 18 names aren't all of them.
