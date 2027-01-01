# Localsmith: screens

Sketches show layout, and their contents are examples. They began with the [clickable mock-up](mockup/index.html) and are updated as the app changes. Parts marked *not built yet* are still plans.

---

## 1. Look

**What it is:** a calm, focused coding app in neutral dark greys, with white buttons and little colour. Its layout is inspired by the video, with its own name, icon and artwork. (Dark navy until 24 Nov.)

| Colour | Dark | Light | Used for |
|---|---|---|---|
| Background | `#1A1A1A` | `#FFFFFF` | Chat |
| Sidebar | `#212121` | `#F7F7F7` | Sidebar, panels |
| Card | `#2C2C2C` | `#F0F0F0` | Message box, cards |
| Text | `#ECECEC` | `#0D0D0D` | Main text |
| Quiet text | `#ABABAB` | `#5A5A5A` | Details |
| Lines | `#363636` | `#DEDEDE` | Dividers, borders |
| Hover | `#353535` | `#E7E7E7` | Under the pointer, selected |
| Main button | `#F2F2F2` | `#0D0D0D` | Send, Review, Allow, Run |
| Grey accent | `#D6D6D6` | `#3A3A3A` | Memory bar, context ring, progress |
| Blue | `#7AB7FF` | `#1B5FC4` | Focus, links, running |
| Amber | `#F2B84B` | `#805300` | Needs you, warnings |
| Red | `#FF8583` | `#B42323` | Risky, failed |
| Green | `#4CC38A` | `#19714A` | Passed |

- All text colours were checked at 4.5:1 contrast or better on these backgrounds.
- Colour is never the only signal. Each state has its own symbol. Sidebar marks show the symbol only, with the word on hover and for VoiceOver.
- Fonts: the Mac's own (SF Pro for text, SF Mono for code).
- Chat column: 1080 points wide, centred (760 until 19 Dec, 900 until 22 Dec).
- Replies: 15-point text, about 1.5 times that from line to line. Words stop at 800 points; code, tables, steps and the message box use the whole column.
- In a reply, headings are 20, 18 or 16 points with more room above than below, list items sit closer than paragraphs, and code in a line is smaller, on the card colour.
- Movement is minimal, and off when macOS "Reduce motion" is on.

## 2. Main window

```
┌ Sidebar ───────────┬ Chat ───────────────────┬ Tasks ── Files ────┐
│ + New              │ orderledger › Fix cart  │ ✓ Read cart.py     │
│ Mission Control    │                         │ ● Fix the discount │
│                    │  ▸ Read cart.py         │ ○ Run make test    │
│ Projects         + │  ▸ Edited cart.py +3 −1 │                    │
│   ▾ orderledger    │                         │ 1 of 3             │
│       fix cart  🔵 │                         │                    │
│   ▸ notebook       │                         │                    │
│ Recents            │                         │                    │
│   LRU caches       │                         │                    │
│ ┌────────────────┐ │ ┌─────────────────────┐ │                    │
│ │● Inkling 2 Mini│ │ │ + Describe a task ↑ │ │                    │
│ │                │ │ └─────────────────────┘ │                    │
│ │▓▓▓▓▓▓▓▓░░░░░░░ │ │ Manual ⌄  Inkling Low ⌄◔│                    │
│ │ 19 of 32 GB    │ │                         │                    │
│ └────────────────┘ │                         │                    │
└────────────────────┴─────────────────────────┴────────────────────┘
```

| Part | Size |
|---|---|
| Sidebar | 240 points; drag 200–320; hide with `⌘\` |
| Right panel | Tasks 300 points, drag 240–460. Files 500, drag from 320 until the chat has 380 left. Double-click the edge to reset. Opened by two symbols at the right of the title bar; hidden by default |
| Title bar | One bar, like Claude's: the chat's title (or New chat, Mission Control), with Tasks and Files at its right. No app name. A new chat is named by its model in 2 to 5 words when your first message is long; until then, and for short ones, the first line is the name. Renaming keeps yours. A line runs under it, and the Tasks or Files panel's edge meets that line |
| Smallest window | 900 × 600; the panel floats over the chat when it's narrow, and hides itself while something needs your approval |

## 3. Sidebar

- **+ New** opens a new chat.
- **Mission Control** shows a number when something needs you.
- **Projects** lists folders. Click to expand; `+` adds one. So does dropping a folder from Finder anywhere on the list *(31 Dec)*: it opens the same sheet, and nothing is saved until **Add Project**. A folder that is already a project opens a new chat in it.
- **`+` beside a project** (on hover, "New chat in orderledger") opens a new chat there at once: its folder, the default model and effort, Manual mode, browser off. It shows in the project straight away, and disappears if you leave without sending.
- **Recents** lists chats with no project. Drag one into a project to link it.
- **RAM card** is always visible.

**Marks beside a chat**

| Mark | Meaning |
|---|---|
| ● blue | Running |
| ▲ amber | Needs you: approval or question |
| ○ grey | Queued: waiting for the model |
| ✓ green | Done, not read yet |
| ✕ red | Failed: stopped with a problem. The reason is under your message, also after a restart |

**`⋯` beside a project** (shown on hover, or by keyboard; right-click opens the same menu)

```
New chat                      N
Show in Finder                F
Rename                        R
───────────────────────────────
Check command     make verify ›
Use project notes         ( ●)
Commands may read .env    (○ )
───────────────────────────────
Remove from Localsmith
```
- It opens beside the button, not as a window. Letters work while it's open.
- Turning on `.env` still opens the risky approval sheet, which says it switches off browsing for every chat in the project. A key symbol then shows beside the project.
- Turning it off opens a second sheet: copies may remain, and new chats browse again only once you confirm. Until then the menu shows **Copies of .env May Remain…**.

**`⋯` beside a chat:** Rename `R`, Move to project `›`, Export `E`, Delete `D` (asks first).

**Removing a project** says: *"This removes orderledger from Localsmith. The folder and its files stay where they are. Its 6 chats move to Recents."*

## 4. New chat

```
┌───────────────────────────────────────────┐
│ What would you like to do?                │
│ ┌───────────────────────────────────────┐ │
│ │                                       │ │
│ └───────────────────────────────────────┘ │
│ Project [ orderledger ▾ ]   Mode [ Manual ]│
└───────────────────────────────────────────┘
```
- The same box and row as a chat (section 7), with a project menu first: your projects, No project, Add a folder.
- The project starts as the one you were in, or "No project".
- "No project" hides the mode.
- The model isn't loaded until you send.

## 5. Mission Control

```
2 things need you
╭─────────────────────────────────────────────────╮
│ ▲  Run make bench             12 min  [Review]  │
│    notebook                                     │
│ ▲  Ollama limits                                │
│    orderledger · your notes · 20 Nov            │
╰─────────────────────────────────────────────────╯
Running
│ ●  Fix cart                           2 min  ■  │
│    orderledger                                  │
│ ○  Fix parser                                   │
│    job-search · waiting its turn                │
Done
│ ✓  Review policy                          3 h   │
│    orderledger · 2 files · tests passed         │
Projects
│ 🗀  orderledger       2 uncommitted   [Continue] │
│    Next: T-033                                  │
Show 6 more
```
- Simplified and approved 24 Nov: short words, two-line rows, one button at most. Each section is one rounded group with a thin line between rows, and empty ones are hidden. The column is 800 points. The time is at the right; on hover, `×` takes its place.
- The heading is the summary: "2 things need you", "Nothing needs you", or "All clear" (only when no project has a warning).
- While git and the notes are read again, a project's old warning is grey, not amber, and says "checking…". Coming back to the app reads an open page again, once a minute at most.
- **Done** says what the task did, from the app's record. A task leaves once you've opened its chat. Click the row to open it.
- A project with no next step shows what's off in its notes, else its last commit.
- No text box; **New** has one.
- A task waiting for you is listed once, under what needs you, and not under Running as well *(31 Dec)*.
- **Review** opens the chat at its approval panel. There's no Allow or Deny here.
- **Continue** opens the last chat with a short brief in the message box; nothing runs until you send.
- **Projects:** one warning at most, failed tests before uncommitted work. Rows never open or move: a click anywhere on one continues it. Point at it for Next and Last, each with its source. **Run tests** and its last result sit beside Continue once it has a check command.
- **Run tests** runs the project's check command in the sandbox, under the same rules as auto-check. No model is used. It's off until a check command is set.
- `×` on hover hides a note until tomorrow or until it changes, clears a finished task, or removes a queued one. Approvals can't be hidden.
- A next step written by a model says "model's note".

## 6. Chat

```
You   Fix the rounding in @cart.py                ↶ Undo to here

Agent I'll read the file first.
  ▸ Read cart.py · lines 1–40
  ▾ Edited cart.py                      +3 −1
    - return round(s - s * discount_pct, 2)
    + return round(s * (1 - discount_pct / 100), 2)
  ▸ Ran make test · 4 s                 ✓ passed
  
Fixed the discount calculation.

  2 files changed · 1 command · ✓ Check passed
```
- Each action is one line. Click to expand. A command of several lines, or over 110 letters, shows its start and an arrow, with why it failed under it.
- Thinking is folded as "Thought for 6 s".
- Diffs longer than 40 lines start folded.
- New text follows the bottom, unless you've scrolled up. It still does when the approval card opens. A scroll that stops within 40 points of the end goes back to it, so the last line always shows.
- **Copy** shows at the right of a reply, and of a code block, while the pointer is over it, then a tick for a moment. It copies the reply as Markdown, or just the code *(31 Dec)*.
- **Your check command** has its own row, with a tick when it passed. The words "Check passed" are only in the evidence line. Any other result is said in both *(31 Dec)*.
- **An edit's approval card** shows lines taken out in red and lines put in in green, with their `-` and `+`. A card is as tall as what's on it, and a long one scrolls *(31 Dec)*.
- The evidence line at the end comes from the app. It's grey, with only what went wrong in red.
- A step that failed or was blocked says why in a few words, such as "exit code 1: commands can't reach your home folder or Desktop".
- Switching models, summarising, and undoing leave a divider.

**States**

| State | What you see |
|---|---|
| Loading | "Loading Inkling 2 Mini · 6 s · usually 9 s" |
| Reading | "Reading conversation… 40%" |
| Queued | "Waiting for another chat" with "Stop that one" |
| Stuck thinking | "Thinking for 2 min" with Stop |
| Waiting | The approval card above the message box |
| Interrupted | What was finished, and "Continue" |

## 7. Message box

```
╭───────────────────────────────────────────────╮
│ +  Reply                                    ↑ │
╰───────────────────────────────────────────────╯
 Manual ⌄                      Inkling 2 Mini Low ⌄  ◔
```
- One line, growing to about 8. Attached files show as small tags above it.
- The row under it has plain text and thin icons with no borders. Each menu opens beside its button.
- Send is grey until you type, then white.
- It says "Reply" in a chat and "Describe a task or ask a question" in a new one.
- **The model's line** *(31 Dec)*, at the right under the box, says what sending will do. Beside an open panel only the mark and name show; the rest is under the pointer.

| Mark | Says | When |
|---|---|---|
| ● green | Just the name and effort | Loaded |
| ● blue | "loading, about 20 s" | Loading now; the time is how long it took last time |
| ○ grey | "loads when you send, about 20 s" | Not loaded, and it fits |
| ▲ amber | "not enough memory", "too big for this Mac" or "not available now" | It can't load as things are |

- **With no room**, a note says so before you send, with the numbers and **Load Anyway**, and offers the best tested model that does fit, if there's one. Memory is looked at again every 5 seconds, and the note goes once the model fits twice in a row.
- **A task that failed** says why once, under your message, with its button beside it: Load Anyway, Try Again once there's room, or Choose llama-server…. The bar at the top is only for a chat you're not in.
- Each screen keeps its own unsent text.
- Return sends; Shift-Return adds a line.
- While the agent works, the button is **■ Stop**. Typing and sending **steers**: "Will be read after this step", with edit and delete.
- `+` opens files and a **Browser** switch, which lets this chat use websites. The switch needs a chat, so it isn't on New yet. Browser shows in the row only while it's on; click to turn it off.
- `@` opens the file picker. Dropping a file does the same.
- Dropping a **project folder** on a new chat's box adds it, as on the sidebar *(31 Dec)*. A folder inside the chosen project is attached instead. In a chat, it says to drop it on a new chat.
- Under the box, at the left: a laptop and **Local**. It becomes **Browser on** in amber while browsing is on; click it to turn Browser off. (Beside the title as "This Mac · Private" until 19 Dec.)

**Mode menu:** Manual, Plan, Accept edits, each with one line of explanation.

## 8. Model menu

```
┌──────────────────────────────────────────┐
│ Inkling 2 Mini    Default · Loaded     ✓ │
│   Good all-rounder · needs 12 GB         │
│ Qwen 3.6 35B                           2 │
│   Fast reader · needs about 16 GB        │
│ Gemma 4 12B                            3 │
│ Qwen 3.8 27B      Low memory           4 │
├──────────────────────────────────────────┤
│ Effort                           Low   > │
│ More models                            > │
└──────────────────────────────────────────┘
```
- Click or press a number to choose. While another chat is working, it says "Loads when you send".
- **Effort** changes with the model, and is hidden when the model has none. In a long chat it says "Rereads the chat · about 50 s" first. Browser and Plan mode say the same.
- **On a new Mac** the scores that come with the app show from the start, and New has a model that's on that Mac ([Backend 3](backend/3-MODELS.md) section 3).
- **More models** lists the rest, with Context size, Unload and About. The default is set in Settings.
- **Low memory** explains itself: "Needs about 17 GB; about 14 GB can be used now."

## 9. Context ring

```
┌ Context ────────────────────────┐
│ 11.2k of 32k tokens       35%   │
│ ▓▓▓▓▓▓▓░░░░░░░░░░░░             │
│ App and tools            1.3k   │
│ Project notes            0.9k   │
│ Messages                 3.1k   │
│ Files and @file          4.1k   │
│ Command output           1.8k   │
│ Free                    20.8k   │
│ [ Summarise older messages ]    │
└─────────────────────────────────┘
```
- Blue, then amber at 70%, red at 90%.
- Says "estimated" when the engine can't count exactly.
- "App and tools" includes the tools' descriptions, which go with every prompt.

## 10. RAM card

- In the sidebar: a status dot, the model, a thin bar, and "19 of 32 GB".
- Two greys: the model, and everything else.
- The dot shows the status, with no word: blue is working, amber needs you, grey is idle. The word shows on hover and for VoiceOver.
- Amber or red follows macOS memory pressure. Swap shows only when growing.
- Click for a menu just above it: each part and what's free, swap, speed, and **Unload model** (click only, no shortcut).
- Models loaded by other apps show without Unload.

## 11. Approval card

One row above the message box, never a pop-up. The message box stays the same.

```
╭─────────────────────────────────────────────────╮
│ Run make test                   Deny [Allow|⌄]  │
╰─────────────────────────────────────────────────╯
```

With a warning, a second line. With something to see, it's below:

```
╭─────────────────────────────────────────────────╮
│ Edit Makefile                      Deny [Allow] │
│ ▲ Risky. It can run code outside the sandbox…   │
│ - test: pytest                                  │
│ + test: pytest -q                               │
╰─────────────────────────────────────────────────╯
```

| Type | Row | Second line | Below |
|---|---|---|---|
| Command | Run and the exact command | — | — |
| Risky command | Same | What it destroys | — |
| Edit | Edit and the file | — | Diff |
| Control file | Edit and the file | It can run code later | Diff |
| Delete | Delete and the file | Trash, undo for 24 hours | — |
| Secret | Let the model read it | Chat can't browse afterwards | — |
| Outside file | Read a file outside the project | One time, read only | Full path |
| Site | Read and the site | You may be signed in | — |
| Address | Open this address | Highlighted part is sent | Full address |
| Click, type, submit | The button's name | Site, and exact text sent | — |

- The exact command, path, address or diff is **always visible**. Long ones wrap and scroll; the buttons always show.
- For commands that qualify, Allow has a small arrow: **Allow once** or **Always allow**. The card shows no sandbox limits or model's reason.
- **Allow** allows it once, and is white. Risky is red, with ▲ and the word "Risky".
- Allow stays inactive for 0.8 seconds. Deny has focus, unless you were typing.
- Replying while it's open denies it and sends your message to the agent.
- Only the `.env` switch still opens a sheet.
- **Changed tests:** when the check passed but the agent changed tests, a note in the same place lists them, with **Deny** (put them back and check again) and **Allow**.
- Fully usable by keyboard and VoiceOver.
- Rules are in [GUARDRAILS.md](../GUARDRAILS.md), section 11.

**Install card** (in the chat)

```
┌ Install 1 package in my-app ─────────────────┐
│ npm install --ignore-scripts zod@4.1.0       │
│                                  [Copy]      │
│ Why       "Validate form input" (unverified) │
│ Audit     ✓ 7 months old · MIT               │
│           ✓ No install script                │
│           ✓ No listed security problems      │
│ Network   Internet, for this command only    │
│ Changes   package.json, package-lock.json    │
│                                              │
│ [Deny]   [Check again]               [Run]   │
└──────────────────────────────────────────────┘
```
- Before Check, the audit says "Not checked", and Run says **Run without checking**.
- Warnings are amber with a reason. A listed security problem makes Run red.
- While it runs, the "Private" label beside the title says "Downloading packages".
- Afterwards it shows the result, changed files and Undo.
- The example's facts are made up.


## 12. Tasks panel

```
✓ Read cart.py
● Fix the discount
○ Run make test          ✓ check passed
1 of 3
```
- Opens on its own when a list starts, unless you closed it in that chat.
- Read-only. The model adds, ticks and removes steps; you steer it by message. (Changed 24 Nov.)

## 13. Files panel

```
 cart.py ×   reviewer.md ×                 ⤢  ×
───────────────────────────────────────────────
 ⌕ Filter files│ ☰  src / cart.py             ⋯
──────────────┼────────────────────────────────
 ▾ src         │  1  """Totals for an order."""
               │  2
   cart.py   M │  3  from discount import …
   discount.py A│
 ▸ tests       │
```
- Near-black, like Claude's viewer.
- **No file open:** one row with the project's name, collapse, full width and close. The tree fills the panel.
- Its header lines up with the chat's.
- **Tabs:** one click opens a temporary tab (slanted name) that the next file replaces. Double-click keeps it. The last file stays on screen until the next one is ready.
- **Buttons:** full width, close, source or formatted (Markdown), collapse all folders (beside the filter, while one is open), hide the tree, and `⋯`: Add to chat `A`, Copy path `C`, Open in Browser (web pages), Open in editor `O`, Show in Finder `F`, Wrap lines, Close other tabs `T`.
- **Open in Browser** shows for `.html` and `.htm` files, here and on the last step in the chat that made or edited the page. Only your click opens it, in the app your Mac uses for web addresses.
- **Resize:** drag the panel's edge or the tree's edge, use arrow keys on either, or double-click to reset.
- **Tree:** coloured file symbols, `M` edited, `A` new, ignored folders in grey, full name and folder on hover, arrow keys to move. Right-click a file for its menu. A click acts as the mouse goes down, and rows light up under the pointer.
- **Text:** numbered lines, with comments, text, numbers, common words, tags and property names in colour (up to 300,000 letters). A wrapped line goes on under its own start. You can select across lines, and the numbers aren't copied.
- **Narrow:** Open in Browser becomes a symbol before the file's path is cut short.
- **Filter** matches names only. It doesn't search inside files.
- File names in the chat open here.
- Read-only. Secrets don't preview.
- In full width it returns to the side when something needs your approval.
- Not shown for Recents.

## 14. Settings (`⌘,`)

| Tab | Contains |
|---|---|
| General | Theme, notifications |
| Models | Default model and effort, engine (**Built in**, or yours with **Use Built In** to go back), busy files |
| Safety | For each project, secret names and saved "always allow" rules; tool folders |
| Data | Storage used, activity log and its export, delete everything |

- A project's check command, notes and `.env` switch are in its `⋯` menu (section 3). A chat is exported from its own.
- *Not built yet:* editor, sleep, idle unload, model folders, limits, and a Browser tab with neo's address and blocked sites. Limits could be made stricter freely; loosening one would show a warning, and none could be turned off.

## 15. First opening

*Not built yet (Stage 8.3).* For now the app opens on Mission Control, picks a model that's on the Mac, and says what to do if there's none.

1. Welcome: what Localsmith does and doesn't do.
2. Finds engines and models, and says what's missing.
3. Choose a default model.
4. Add a project, or skip.
5. A one-page summary of the three modes.

## 16. Menus and keys

| Key | Does |
|---|---|
| `⌘N` | New chat |
| `⇧⌘M` | Mission Control |
| `⌘+` / `⌘−` / `⌘0` | Zoom in / out / actual size (80% to 200%, kept) |
| `⌘1`–`⌘9` | Switch to a chat in the sidebar |
| `⌥⌘M` | Model menu |
| `⌘\` | Sidebar |
| `Esc` | Stop this task |
| `⌘.` | Stop everything |
| `⌘W` | Close the window |
| `⌘Q` | Quit |
| `⌘,` | Settings |

*Not built yet:* `⇧⇥` for the next permission mode, `⌥⌘T` and `⌥⌘F` for Tasks and Files.

**Closing and quitting** *(31 Dec)*
- Closing the window leaves Localsmith running, so a task goes on. The Dock icon, `⌘N`, `⇧⌘M`, a chat's number or a notification brings the window back, on the screen it was on.
- What ends meanwhile counts as seen only once the window is back. Approvals and failures still notify.
- Quitting asks first if a task or Run tests is running: "A task is still running", with Cancel and Quit. Cancel is the default. Quitting stops the task, and its chat offers Continue.

## 17. Accessibility

- Everything works by keyboard, with visible focus.
- VoiceOver reads steps, states and approvals in order. Streaming text is announced when finished, not word by word.
- Text size follows the macOS setting.
- Works with Increase contrast, Reduce motion and Reduce transparency.
