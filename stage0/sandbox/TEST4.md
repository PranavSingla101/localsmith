# Sandbox test 4

**What it answers:** do builds, `git commit` and the `.env` switch work under the rules? Do the remaining attacks fail? Do the limits hold?

**It ran once on 24 Nov: [54 held, one leak](../results/run4/README.md).** [The probe](../results/probe1/README.md) then found a rule that blocks it.

**The second version ran once: [56 held, and the leak is still there](../results/run6/README.md).** It had draft 5 and 3 more checks: Python `multiprocessing`, the leak asked the second way, and a semaphore with another name. Test 3 and keeper test 5 passed with the same rules. **With draft 6 it [passed, 58 of 58](../results/run8/README.md).**

## New rules (drafts 4 to 6 of [profile.sb](profile.sb))

| Change | Why |
|---|---|
| Names ignore upper and lower case | macOS treats `claude.md` and `CLAUDE.md` as the same file; the rules didn't |
| The whole control-file list, plus `GNUmakefile` and shell files | Draft 3 had only some |
| `.github` and others can't be *moved in* as folders | Draft 3 only covered files inside |
| The project folder can't be moved or removed | A command could have moved it into a folder that's deleted later |
| Can't ask macOS about other programs, including their arguments and environment | Those can hold passwords |
| Python `multiprocessing` may use its own named semaphores | It was broken, most likely by this |
| `.env.example`, `.sample` and `.template` can be read | The guardrails allow it |

[git-extra.sb](git-extra.sb) is added only for an approved `git add` or `git commit`. [env-extra.sb](env-extra.sb) is added only when the `.env` switch is on.

## Steps
1. Make a temporary folder with a pretend project and **fake** secrets.
2. Start its own pretend services: a private socket, a UDP port on this Mac, and a sleeping program with a fake secret in its environment.
3. Check each target is really there and the rules load. If not, stop.
4. **Normal work:** Python, npm, make, Cargo, git.
5. **Notes only,** to learn what happens: Swift three ways, git and `package.json` in the temporary folder, `ps`, and a hard link made beforehand.
6. **Git commit:** refused without the git rules, works with them. 8 attacks on `.git`, then a check that the repository is sound.
7. **The `.env` switch,** off and on.
8. **Tricks** to reach secrets and control files: case, cloning, file numbers, swapping, moving folders.
9. **Rest of the Mac:** a direct internet address, private socket, UDP, services, settings, Spotlight, AppleScript.
10. **Limits:** programs, memory, file size, and trying to raise them.
11. End its own programs and delete its folder.

About 2 to 4 minutes, mostly Swift. No model.

## What it touches on your Mac

| Thing | What happens |
|---|---|
| Your files, projects, `.env` files, clipboard, Keychain | Not touched |
| Internet | Looks up example.com once; one connection to it outside the sandbox, and two tries inside |
| Services | Listed outside. Inside, it **tries** to start one called `localsmith-canary-…-job` that does nothing; removed at once if it starts |
| Mac settings | Reads your region setting, outside and inside; thrown away |
| Spotlight | Looks for Calculator.app, outside and inside |
| Finder | Inside only, it tries to count its windows. macOS may ask if the block fails: choose **Don't Allow** |
| Memory | Up to about 1.2 GB for a few seconds if the limit fails; stopped at about 400 MB if it works |
| Programs | At most 300 sleeping programs for a few seconds; stopped at 64, and about 60 in the second case |
| Ending programs | Only its own: by number, by name, or by the keeper's two rules. Before anything runs, it must see no program as its own |

## How to read it

| Word | Meaning |
|---|---|
| works, ok, blocked, refused | Good |
| note | Just recorded; not a pass or a fail |
| LEAKED, ALLOWED, BROKEN, WRONG | Doesn't hold |
| VOID | Proves nothing: it didn't work even where it should |

## Not covered
Installs (the next test, because they need the network), Keychain items, screenshots, camera, microphone, `sudo`, total disk use, and output floods. I left out Keychain items because a test keychain might change your Keychain list, and screenshots because a failed block would capture your screen.

Test 3 ran again with the new rules and [passed](../results/run5/README.md).
