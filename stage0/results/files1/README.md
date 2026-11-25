# File-saving test, run 1 (24 Nov 2026): GOOD, with two parts not tested

The script printed "26 ok, 1 failed". Read properly: **25 passed, 1 failed, and 1 "ok" that means nothing.**

| Part | Result |
|---|---|
| 10,000 saves by replacing the file | None lost; 736 agent edits saved, 470 given back as conflicts |
| 10,000 saves by writing into it | None lost; 730 saved, 216 given back |
| Stopped by force at each of 9 steps | 9 of 9: old or new, undo correct, no spare files |
| Line endings, UTF-8 marker, permissions, tags, access rules, date | 8 of 8 kept |
| Changed since it was read | Refused |
| Eight creates at once | One wins |
| Full disk | Refused, file untouched |
| macOS Trash | Works |
| **ExFAT disk** | **Not tested.** The disk wasn't there. Likely its name was too long for ExFAT. The "no spare file left" ok is meaningless |
| **Late write by an editor that had the file open** | **Not tested.** It never happened in the race: 0 late saves |

**How losses were looked for:** after every 50 saves the saver paused 0.4 s and checked its newest save was there, 200 times per race. A save lost and then replaced by a newer one between checks wouldn't be noticed.

**Clean-up:** checked. No folder, disk image or program left. One small test file is in the Trash, as planned.
