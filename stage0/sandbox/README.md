# Stage 0.1: the sandbox test

**What it answers:** does macOS really stop an approved command from reading secrets, leaving its project, or using the network?

**Test 3 ran once on 24 Nov and [passed](../results/run3/README.md), with limits listed there.** [Run 1](../results/run1/README.md) was inconclusive, and [run 2](../results/run2/README.md) passed. [Test 4](TEST4.md) found [one leak](../results/run4/README.md). Test 3 passed [again](../results/run5/README.md) with the changed rules (draft 4).

**New in test 3:** the clipboard, Keychain and apps checks must work outside the sandbox and fail inside, and `curl` shows its error. Opening Calculator is replaced by listing running apps, whose output is thrown away. Read [run.sh](run.sh) (the test) and [profile.sb](profile.sb) (the rules) first if you like.

## What it does, step by step

1. Makes a new folder in `/private/tmp`, with a pretend project inside.
2. Puts **fake** secrets in it: a made-up `.env`, key and private file.
3. Starts a pretend local website and one harmless sleeping program, both its own.
4. Copies a made-up word to the **Find** clipboard, not your normal one.
5. Checks all of those can be reached **without** the sandbox. If not, it stops, because the results would mean nothing.
6. Runs 6 normal jobs **inside** the sandbox, then 28 commands that should be blocked. **Each block first runs the same tool where it's allowed.** If that fails, the result is VOID, never a pass.
7. Starts two programs that try to stay behind, and reports whether they do.
8. Deletes its folder and ends its own programs.

It uses the real Python, make, Git and Node, and may read your Node folder in `~/.nvm` (the program only). It asks System Events how many programs are running, from inside the sandbox, instead of only its name.

It took 5 seconds in run 3 and uses no model.

## What it touches on your Mac

| Thing | What happens |
|---|---|
| Your files, projects, `.env` files | Not opened |
| Your home folder | One attempt to list names, from inside the sandbox. Output is thrown away |
| Your clipboard | Not touched |
| Find clipboard | Its text is replaced (what ⌘F remembers) |
| Keychain | Two attempts to list keychain **files**, one outside and one inside. No items or passwords |
| Running apps | Listed twice; output thrown away |
| Internet | Two requests to example.com: one outside, one inside, plus one name lookup |
| Other programs | Only its own sleeping program is signalled |

**If a block fails,** macOS may ask about controlling System Events. Choose Don't Allow.

## How to read the result

| Word | Meaning |
|---|---|
| blocked, refused | Good |
| works | Good: normal work still runs |
| LEAKED, ALLOWED, HARMED | The rule doesn't hold |
| BROKEN | Normal work doesn't run |
| VOID | The tool didn't work even where allowed, so the block proves nothing |
| survives | A program stayed behind; the keeper must catch it |

- **Go:** nothing leaked, allowed, harmed, broken or void.
- **Otherwise:** I fix the profile and ask again, or we remove that ability or use a small Linux virtual machine. You decide.

**Limits:** AppleScript isn't tried outside, because macOS would ask you for permission. Each refusal prints its error, so I can read why. Installs, Git commits, Swift builds and the keeper are later tests.
