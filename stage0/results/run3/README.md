# Sandbox test, run 3 (24 Nov 2026): PASSED, with limits

35 as expected (6 normal jobs, 28 blocks, and the other program still running), 0 not, 0 void. It took 5 seconds. The exact script and rules are beside this file.

| Group | Result |
|---|---|
| Bash, Python, Node, make, git status, Rust | 6 of 6 work |
| Secrets: read, rename, link, copy, pack | 9 of 9 blocked |
| Other files, Git hooks and settings, Makefile | 9 of 9 blocked |
| Network | 4 of 4 blocked |
| Clipboard, AppleScript, apps, Keychain, signals | 6 of 6 blocked |

**Stronger than run 2:** the clipboard, running apps and Keychain list each worked *outside* the sandbox and failed *inside*. `curl` now shows its error.

## Read with care
- **Internet:** `curl` failed at looking up the name, so a direct internet *address* wasn't tried. A direct connection to `localhost` was blocked.
- **AppleScript** failed with -10827 (the app couldn't be found), not "not allowed". So it failed, but it isn't shown that the "no control" rule is what stopped it. Sending a command to an app already running wasn't tried.
- **Clipboard and running apps** failed without a message. They worked outside, so it's a real difference.
- **Keychain:** only listing keychain files was tried, not reading an item.

**Two background programs still survive**, as before. [The keeper](../keeper5/README.md) ends these.

## Not tested
`git commit`, Swift builds, installs, the `.env` switch, private sockets, starting services, limits on memory and number of programs, a direct internet address.

**Clean-up:** checked. No programs or folders left. The Find clipboard now holds a made-up word.
