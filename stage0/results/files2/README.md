# File-saving test, run 2 (24 Nov 2026): PASSED

**29 ok, 0 failed.** This time every part ran, including the two missed in run 1.

| Part | Result |
|---|---|
| 10,000 saves by replacing the file | None found lost; 739 agent edits saved, 448 given back as conflicts |
| 10,000 saves by writing into it | None found lost; 733 saved, 181 given back |
| Stopped by force at each of 9 steps | 9 of 9: old or new, undo correct, no spare files |
| Line endings, UTF-8 marker, permissions, tags, access rules, date | All kept |
| Changed since it was read | Refused |
| **An editor that had the file open** | Its save put back: 20 ms (found at 0.1 s) and 500 ms (found at the end) |
| Eight creates at once | One wins |
| Full disk | Refused (28, no space); file not broken |
| **ExFAT** | Refused (45, not supported); file not broken, no spare file |
| macOS Trash | Works |

**Limits**
- Lost saves were looked for after every 50 saves, 200 times per race. One lost and then replaced between checks wouldn't be noticed.
- "Stopped by force" means the program was ended. Real power loss wasn't tested.
- The late-write case was tried once for each delay, with one program.
- The ExFAT error fits "swap isn't supported", but the test doesn't show which step gave it.
- When a late save is put back, the undo copy holds that save, not the version before the agent's edit. Your own editor had already replaced that version.
- Not tested: iCloud-only files, macOS's Documents permission, deleting with undo, projects on another disk.

**Clean-up:** checked. No folder, disk or program left. One small file is in the Trash, as planned.
