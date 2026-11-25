# Sandbox test 4 with draft 6 rules (24 Nov 2026): PASSED, with limits

58 as expected, 0 not, 0 void, 7 notes, in 19 seconds. The rules are the ones [probe 2](../probe2/README.md) passed (version 1), compared line by line before the run, comments aside. **The environment leak is blocked**, asked both ways.

The rest is as in [run 4](../run4/README.md) and [run 6](../run6/README.md), with the same notes and the same "read with care" list. Still open:
- **A hard link you made earlier to `.env` is readable.** (A note, not a check. The proposed app check isn't built.)
- Swift packages don't build; the reason isn't known.
- `git init` and `package.json` in the temporary folder are refused, so some projects' tests will fail.
- AppleScript fails for an unclear reason. Keychain items, screenshots, camera, microphone, `sudo`, total disk use, output floods and installs aren't tested.
- Other ways to ask about another program, and a command looking at its own child programs, aren't tested.

**Clean-up:** checked. No programs, folders or services left.
