# Sandbox test, run 1 (24 Nov 2026): NOT PASSED

**Verdict: inconclusive.** All five normal-work checks failed, so the test can't tell "blocked by the sandbox" from "couldn't start".

| Result | Count | What it means |
|---|---|---|
| Blocked or refused | 27 of 28 | See below |
| Allowed | 1 (AppleScript) | May be harmless: asking only for an app's name may not contact the app. Not known |
| Normal work broken | 5 of 5 | Python, Node, make, git, Rust |
| Stayed behind | 1 of 2 | A simple background program survived. The second test used Python, so it didn't count |

**Which results to trust**
- **Not valid (3):** the blocks that used Python (`.env` from Python, name lookup, listening port), because Python didn't run.
- **Likely but unproven (24):** they used simple tools such as `cat`, `mv`, `curl`. Bash itself ran, but nothing showed that each tool works inside the sandbox.

**Causes**
- **Node (certain):** it's installed in your home folder with nvm, which the test didn't include. My mistake.
- **Python, make, git (likely):** the test used `/usr/bin` versions, which are small starters that look for Xcode's real ones.
- **Rust (likely):** it needs Xcode's linker, found the same way.
- **AppleScript (unknown):** the test asked a question too weak to tell.

**Clean-up:** checked. Its folder is gone, none of its programs are running, and Calculator isn't open. The other project on this Mac is unchanged. The Find clipboard still holds the made-up word.

**What I got wrong:** the test checked that targets were reachable outside the sandbox, but not that each tool works inside it.
