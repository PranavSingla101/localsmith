# Keeper test

**What it answers:** can the keeper end everything a command started, and nothing else, even when the command tampers?

**Test 5 ran once on 24 Nov and [passed 32 of 32](../results/keeper5/README.md), with limits listed there.**

| Run | Result |
|---|---|
| [1](../results/keeper1/README.md) | Stopped itself safely: it matched 12 macOS services |
| [2](../results/keeper2/README.md) | Missed a program that keeps replacing itself |
| [3](../results/keeper3/README.md) | Caught it; half the run didn't count |
| [4](../results/keeper4/README.md) | 20 of 20 printed, but 3 "was running first" checks proved nothing |
| [5](../results/keeper5/README.md) | **Passed, 32 of 32** |

## How the keeper finds its own
Each command's sandbox may write into one **marker file** that nothing else can. A program belongs to a command if it's sandboxed, may write that marker, **and may not write the one beside it**. If anything matches before a command starts, the keeper refuses to start it.

**New in test 5:** the marker is outside every folder the command can change. The command may write into it, but not delete, rename, replace or re-permission it.

**Second rule:** macOS numbers every program upwards and never reuses a number. The keeper never ends a program numbered before itself, so nothing already running can be ended, even if the first rule is wrong. The check uses `sandbox_check`, a macOS call Apple doesn't document.

## Steps
1. Make a temporary folder and build the small keeper there.
2. Start two **bystanders**: an ordinary sleeping program, and a sandboxed one with a different folder. Both must survive.
3. Run commands under the keeper that end normally, leave a background program, hide one, keep replacing one every 10 ms, and run past a 2-second limit.
4. End a pretend core by force. Everything must go.
5. End the keeper by force. The core's clean-up must find what's left.
6. **New:** a command tries 8 ways to tamper with the markers, then hides a program. All must be refused and the program ended. It also swaps the *old* marker, to show the tricks work and whether test 4's design would have missed it.
7. **New:** a program tries to add a second, stricter sandbox to itself.
8. **New:** the core and keeper are ended together. Clean-up at the next start must end everything.
9. Check the bystanders, then delete the folder and end its own programs.

32 checks, about a minute. No model, no network.

**Also fixed:** each case must now be *seen running* first, by a match the keeper's own command line can't satisfy. A program frozen by mistake is unfrozen.

## What it touches
- It runs `sandbox-exec` with `../sandbox/profile.sb`, plus one new line for the marker.
- It **lists all your programs' numbers** and asks macOS whether each is in its sandbox.
- It freezes and ends **only** programs that match both rules. Before ending anything, it checks that it sees **no** program as its own, and that it sees exactly the other folder's. If either fails, the script stops there.
- The tampering happens only inside the test's temporary folder. One link there points at `/private/etc/hosts`; nothing writes to that file.
- Step 7 runs `sandbox-exec` once outside, around `/usr/bin/true`, which does nothing.
