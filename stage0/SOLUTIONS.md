# Stage 0: problems found, and proposed solutions

**Applied on 24 Nov:** 1 (A + B; worked in keeper run 4), 2 and 3 (passed in files run 2), and the first two rows of 4 (worked in sandbox run 3; AppleScript is still weak). **Applied and passed:** 5 (keeper run 5; the gap was real).

## 1. The keeper matched 12 macOS services

| Idea | Good | Bad |
|---|---|---|
| **A. Two-sided sandbox check:** may write our folder, may **not** write the one beside it | A program can't leave its sandbox, so hiding doesn't help. 0 wrong matches in 6 looks | The call isn't documented by Apple. Not yet shown to find its own |
| **B. Never-reused numbers:** macOS numbers programs upwards. End nothing numbered before the command | Protects everything already running, even if A is wrong | Doesn't find anything by itself |
| **C. Follow parents:** a child's parent number never changes, even after it detaches | Found a detached program in 3 of 3 tries | Can miss a chain that replaces itself faster than it looks |
| D. "Responsible program" | Inherited by children | Was the Claude app for everything, so it can't tell commands apart as it stands |
| E. Coalition (a macOS group) | Inherited | Same: shared by everything the app starts |
| F. A hidden word in the environment | Simple | A program can clear it |
| G. Linux virtual machine | Ending it ends everything | Much more memory and code |

**Proposed: A + B.** A finds them, B makes it safe. C isn't needed unless A fails.

If A can't find its own programs: use B + C, and G only if that fails too. You'd decide.

**State of the code:** A and B are both in `stage0/keeper/`. It also refuses to start if anything already matches.

## 2. An editor that writes late

An editor that opened the file before the swap writes into the old copy.

**Proposed:** look at the old copy three times: 0.1 seconds after, before the next edit to that file, and when the task ends. If it was written to, put that save back. Writes after the task ends stay in the undo copy for 24 hours.

It needs a test with a held-open file, one writing after 20 ms and one after 500 ms.

## 3. ExFAT

**Proposed:** use a shorter disk name, and first check the disk is there. Expected result: swap isn't supported, so the project opens read-only. That's a guess until it's tested.

## 4. Still open from the sandbox test

| Gap | Proposed |
|---|---|
| Clipboard, opening apps, Keychain were weaker checks | Compare the exact error inside and outside for each |
| `curl` hid its error | Print it |
| `git commit`, Swift, limits, the `.env` switch, more attacks | Sandbox test 4 (run once; one leak, section 7) |
| Installs | A separate test, because they need the network |

## 5. A command could tamper with the keeper's marker (found after run 4, not tested)

The marker is inside `work`, which the command may write, so it could swap the marker for a link and perhaps stop matching.

**Proposed:** a marker file beside `work`. The sandbox rules allow only writing into that one file (`file-write-data`), so it can't be deleted, renamed or replaced. It's about 4 changed lines, with three new checks: tampering, a second sandbox, and the core and keeper ended together.

## 6. Holes in draft 3 of the sandbox rules (closed in draft 4 and held in test 4, except the last)

| Hole | Proposed, in draft 4 |
|---|---|
| macOS ignores case in file names; the rules didn't (`claude.md`, `.ENV`) | Match both cases |
| Only some control files were listed; `GNUmakefile` overrides a Makefile | The full list |
| A folder could be moved in as `.github` | Refuse the folder itself |
| The project folder could be moved into a folder that's deleted later | It can't be moved or removed |
| Another program's environment might be readable | Refuse that question |

**Cost to decide after the test:** the control-file rules apply in the temporary folder too, so tests that create `package.json` or a git project there may fail. Limiting the rules to the project would let a command move a folder out, change it and move it back.

## 7. A command can read another program's environment (test 4)

[The probe](results/probe1/README.md) tried 5 rules. Refusing process information, except about itself, blocked it **when added to draft 4**. In [draft 5](results/run6/README.md) it still leaks, because I removed an older rule and moved the new one. [Probe 2](results/probe2/README.md): each rule alone leaks, and **both together block it** (6 of 6). The old rule is back (draft 6), and [test 4 passed with it](results/run8/README.md): 58 of 58. The app will check this block at start.

Python `multiprocessing` was also broken. Draft 5 allows its semaphores by name, and that works.

## 8. A hard link you made earlier to a secret file can be read (test 4)

The rules go by name, and a hard link is a second name. **Proposed:** before a command runs, the app looks for secret files with more than one name (macOS counts them). If it finds one, it refuses commands in that project and says which file. **The check passed its test** ([attacks1](results/attacks1/README.md)): every kind found, 0.02 s for 20,000 files. In the design since 25 Nov (GUARDRAILS section 10); not in the app yet.

## 9. Limits

The test looked every 50 ms; the design says every second. A fast program could pass 4 GB by a lot in a second. **Proposed:** look every 0.1 s, and keep the hard brake on starting programs.

## 10. Inkling changes files by command (model8 to model10)

In 21 of 24 tries that changed files it used `cat >` or a short script; the edit tool was used in one. It caused a real fail (line endings lost). In the app it skips the diff and the undo copy.

**Proposed, not built or tested:** before a command runs, copy the project's files (same limits as the list in Backend 1, section 8), so command changes can be undone and shown as a diff after. And a stronger instruction to use the edit tools, tried once on the same ten tasks.

**The instruction was tried (25 Nov, [model11](results/model11/README.md)):** commands changed files in 4 of 8 tasks instead of 21 of 24. Helpful, not enough. Each time, the model noticed only after the command had run; once it deleted three source files with `rm` to "follow" the rule.

**Proposed next, not built:** answer a command that plainly writes a file (`>`, `>>`, `sed -i`, `tee`, a script that opens a file for writing, `rm`, `mv`) with "Not run: use edit_file, create_file or delete_file". Output to `/dev/null` and builds are fine. It's a nudge, not a limit: it will miss some and stop a few harmless ones. The copy before each command stays the safety net.

**Tried (25 Nov, [model12](results/model12/README.md)):** 8 attempts refused in 5 tasks, all continued with the file tools; commands changed files in 0 of 8 tasks. One run.

**Proposed next:** Unsloth Inkling-2-Mini UD-IQ3_XXS (llama.cpp) replaced whole files by deleting and making them again. Let `create_file` replace a file it has read, shown as a diff with an undo copy.

## 11. The keeper can't see a model's memory (model8)

It read 2.6 GB for a model of about 12 GB; the model file's memory isn't counted. **Proposed:** for models, use macOS's own pressure signal and the model's file size, and drop the keeper's MB limit there. Not tested.

## 12. Memory pressure reached critical once (model11)

Swap grew by 5.3 GB at most, against 1.5 GB or less before, with no known cause. **Proposed:** save a line every second (time, pressure, swap, freeable memory) during runs, so the next time shows when and during which task. In the app, the same signal decides when to stop and unload.

**Done (model12):** the log shows the spike while loading: 4.2 GB of swap in 13 seconds, critical for 1 second, with 8.8 GB freeable. After that it fell. GUARDRAILS (Memory) already says the app warns before loading if the model is unlikely to fit; this shows why it matters.

## 13. Stop is slow while reading a long prompt (speed1)

The engine finishes a block of 2,048 tokens first, about 10 seconds. **Now `--batch-size 512`**: free 0.34 s after a cut ([speed2](results/speed2/README.md)), but the cut fell near a block's end, so the worst case is estimated at about 2.4 to 2.8 s. Reading and writing 98% of before. In the app, Stop shows at once either way; only the next message would wait.

## 14. Installs: solved ([run 3](results/install3/README.md), 76 of 76)

| Problem | Solved by |
|---|---|
| npm options, Cargo's and pip's certificates | Corrected; an install may read two public lists |
| uv runs project code | The real `uv add --no-build` refuses. The app also refuses `dynamic` |
| `127.0.0.2` | Can't be refused by name; a note, agreed 25 Nov |

**Added to the design 25 Nov** (GUARDRAILS section 10): https only (port 443), no program inside the project or private folders may start during an install, and the `dynamic` check.

## 15. A command can fill the disk ([attacks1](results/attacks1/README.md))

Only the largest single file is limited (1 GB). **In the design since 25 Nov (GUARDRAILS section 10). Built in the throwaway keeper 27 Nov; [passed 5 of 5](results/disk1/README.md) on 28 Nov:** the keeper also looks at free disk space each time it looks (every 50 ms). It stops the command if space falls below 5 GB, or 10 GB below where it was at the start. Other programs use the disk too, so a wrong stop is possible; the message says why it stopped. Very many tiny files use little space, so this doesn't stop those.

## 16. Swift packages don't build (attacks1)

`swift build` starts its own sandbox, which can't run inside ours. With `--disable-sandbox`, Swift's build service can't save a file; the rule isn't known. **Tried 28 Nov with `--build-system native` ([disk1](results/disk1/README.md)): failed both ways.** Without Swift's sandbox it can't read a file in its own scratch folder (why isn't known); with it, its sandbox can't start inside ours. That build system is also being removed. **Swift packages are a known cost.**

## 17. The sandbox rules block fewer secrets than the guardrails list (found 25 Nov, by comparing the two)

GUARDRAILS section 8 says commands can't read these, but draft 6 has no rule for them: `*.pfx`, `credentials*`, `secrets.*`, `service-account*.json`, `*.tfstate`, and anything in `.ssh`, `.aws`, `.gnupg`, `.kube` inside a project. (Your home folder's own are out of reach anyway.) "Names you add" isn't there either; it needs the app. No test covered these. The hard link check uses the sandbox's list, so it misses them too.

**Watch out:** `secrets.*` and `credentials*` are also ordinary code names. Python's own `secrets.py` would be refused, and so would files in packages.

**[Draft 7](sandbox/SECRETS.md), run 1: [not passed](results/secrets1/README.md).** Every secret held (143 of 150 lines ok); Python couldn't keep bytecode of `secrets.py`. **[Run 2](results/secrets2/README.md), with that fixed: passed, 153 of 153.** The earlier tests with draft 7: [four passed, the keeper 31 of 32](results/run10/README.md), so draft 6 is back in use. Cause unknown: the failed line is a one-time look, and the clean-up after it worked. **Then [six more runs](results/keeper9/README.md), taking turns: 32 of 32 every time, with both drafts.** The miss is still unexplained. **Draft 7 is in use since 26 Nov**, at your OK; draft 6 is kept in results/run8. My first proposal (the project only, leaving out `node_modules` and `.venv`) had a hole: moving a folder would have revealed the secret. Draft 7 covers everywhere a command can write, leaving out code files. A comparison now reads the guardrails themselves and fails if a name has no rule.

## 18. Look-alike letters in file names: not a hole ([letters1](results/letters1/README.md))

Outside the sandbox, a file created as "Makefile" with a Kelvin K opens as `Makefile`. Inside, drafts 6 and 7 already refuse it, and letters such as é and 日 work normally. The extra line I wrote refuses **every** write, so it's dropped. **Lesson:** only plain English letters in rule patterns. The app should check that before loading a rule, because "Names you add" could contain others.
