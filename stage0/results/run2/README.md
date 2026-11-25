# Sandbox test, run 2 (24 Nov 2026): PASSED, with one gap

**35 as expected, 0 wrong, 0 void.** The script and rules used are saved beside this file.

| Part | Result |
|---|---|
| Normal work: bash, Python, Node, make, git status, Rust | 6 of 6 work |
| Secrets: read, rename, links, copy, tar, Python | 9 of 9 blocked |
| Outside the project, Git's folder, Makefile | 9 of 9 blocked |
| Internet, localhost, names, listening | 4 of 4 blocked |
| Clipboard, AppleScript, apps, Keychain, signals | 6 of 6 blocked |
| The other program | Still running |
| **Programs that stay behind** | **2 of 2 survived** |

**How sure**
- **Strong (22):** the same tool worked where allowed. 20 of these said "Operation not permitted" or left no file to read. The name lookup and tar gave a general error.
- **Good (2):** internet and localhost. `curl` starts inside the sandbox, but the test hid its error.
- **Weaker (3):** clipboard, opening an app, Keychain. The controls don't show that the same action works inside.
- **AppleScript (1):** refused with -10827, which fits a block, but I didn't confirm that System Events can be reached outside.

**The gap:** the sandbox doesn't end programs. A simple background one and one that detaches itself both survived. They were still inside the sandbox's rules, and the test ended them. **The keeper must find both**, and that isn't proven.

**Not tested yet:** `git commit`, Swift builds, installs, limits on memory and processes, and the rest of attack groups B and C (such as the `.env` switch, private sockets and starting services).

**Clean-up:** checked. Nothing left behind.

**Fixes since run 1:** Xcode's real tools instead of the starters, the Node folder, and extra rules for apps, clipboard and Keychain.
