# Localsmith: requirements

**Localsmith is a Mac app that runs a coding agent on your own local models.** It works much like Claude Code, but nothing is sent to a cloud model.

Status: 1 Jan 2027. Features and the plan were **approved** on 24 Nov, with defaults D1–D32 and rules N1–N9. Stages 0 to 6 are built. Stage 7, daily use, is under way, and Stage 8, open source, has begun ([PROGRESS.md](PROGRESS.md)).

| Document | What it covers |
|---|---|
| REQUIREMENTS.md (this file) | What we agreed, what's out, and what you still need to confirm |
| [GUARDRAILS.md](../GUARDRAILS.md) | Restrictions and safety: the most important part |
| [FEATURES.md](FEATURES.md) | Every feature: what it is, what it does, how it works |
| [UI.md](UI.md) | Every screen |
| [ARCHITECTURE.md](ARCHITECTURE.md) | The backend and tech stack, overview |
| [docs/backend/](backend/0-MAP.md) | The backend in full: [map](backend/0-MAP.md), [running](backend/1-RUNTIME.md), [files](backend/2-FILES.md), [models](backend/3-MODELS.md) |
| [PLAN.md](PLAN.md) | The build, step by step |

---

## 1. What you confirmed

**App**
- It's called Localsmith.
- It's a real Mac app. First for you, then open source on GitHub for anyone.
- It's coding-focused and simple.
- It looks similar to the app in the X post: sidebar, centred chat. Its colours are neutral dark greys, like ChatGPT's (changed from dark navy on 24 Nov). It has its own name, icon and artwork.
- It's built with Rust (core) and Swift (screens).

**Sidebar**
- New, Mission Control, Projects, Recents, and RAM usage at the bottom.
- There are no Recipes, Models or Settings pages in the sidebar.

**Chats and projects**
- A chat belongs to a project or sits in Recents.
- A Recents chat is chat only, plus files you attach.
- Deleting a project removes it from the app only, and never touches the folder.

**Models**
- Local models only. Cloud models never appear.
- Click a model to load it, and switch easily.
- The model menu is like Claude's, including effort.
- Each chat remembers its own model and effort.
- Switching models mid-chat continues the conversation.

**Working with the agent**
- Permission modes: Manual, Plan, Accept edits. No full-auto or bypass mode.
- Undo to a checkpoint, with copies kept for 1 day.
- `@file`.
- Stop and steer.
- Auto-check after edits.
- Ready-to-run package installs: the agent prepares the command, you audit it and press Run.
- A context ring that opens a context breakdown.
- Side panels: Tasks and Files only. Only the model changes the task list.
- Browser use through BrowserOS neo.

**Mission Control**
- It highlights important things and shows where you left off in each project.
- It's the opening page and replaces Home. It has no text box; New has one. Its simpler design was approved on 24 Nov: needs you, Running, Done, Projects, with Run tests and hide.

## 2. What's out of the first version

| Out | Decided by |
|---|---|
| Cloud models, Recipes, git commit button, Routines | You |
| Terminal, Diff and Browser side panels | You |
| Subagents, git worktrees, `/` commands | Suggested; you haven't objected |
| Other MCP servers, hooks, plugins | Suggested; you haven't objected |
| Built-in editor or full terminal | Suggested; you haven't objected |
| Menu bar icon, global shortcut, opening at login | Suggested; you haven't objected |
| Pin in Mission Control (hiding a note until tomorrow is in, approved 24 Nov) | Suggested; you haven't objected |
| Images and PDFs as attachments | Suggested; you haven't objected |
| Downloading models (added before the public release) | Suggested; you haven't objected |
| MLX models, such as the ones in `~/Models` | New: a third engine adds a lot of work |

## 3. Suggestions used unless you change them

Answer with a number, such as "D5 no".

| # | Choice | Used in this plan |
|---|---|---|
| D1 | When a chat's model loads | When you send a message |
| D2 | Chat too long for a new model | Offer to summarise first |
| D3 | Chat fills up during a task | Offer at 80%; summarise automatically at 90% |
| D4 | A deleted project's chats | Move to Recents |
| D5 | `AGENTS.md` / `CLAUDE.md` | Read automatically after you approve them once per project |
| D6 | Starting mode | Manual |
| D7 | "Always allow" | Exact command, per project, never for risky actions |
| D8 | What undo restores | Files only by default; files and chat as an option |
| D9 | Undo size limit | Files up to 20 MB; the app says so before a larger one is edited |
| D10 | Large `@file` | Over about 4k tokens, offer part or all |
| D11 | Files panel | Read-only; open in your own editor |
| D12 | Panels | One at a time on the right, opened by symbols; drag to resize |
| D13 | Browsing | Off until you turn it on for that chat |
| D14 | Mission Control projects | Only ones you add to the app |
| D15 | Work done in other tools | Seen through git and project notes; their chats aren't read |
| D16 | "Next" line | The last line of a finished reply; no separate handoff note (24 Nov) |
| D17 | Quiet projects | After 14 days without activity |
| D18 | Alerts | Dock badge, and notifications for approvals and failures |
| D19 | Closing the window | App keeps running |
| D20 | Quitting | Warns if a task is running, then stops it and unloads models Localsmith loaded |
| D21 | Idle model | Unloads after 10 minutes (adjustable) |
| D22 | Sleep | Keeps the Mac awake only while a task runs; pauses on low battery |
| D23 | Theme | Neutral dark grey, plus a light theme |
| D24 | App settings | Standard `⌘,` window |
| D25 | Draft model | Used automatically when memory allows; no fast mode switch (24 Nov) |
| D26 | Usage tracking | None |
| D27 | Licence | MIT (added 23 Dec) |
| D28 | Supported Macs | Apple Silicon, macOS 26 or later; only the version on this Mac can be tested here |
| D29 | Public install | Build from source first; signed download later |
| D30 | Repo | Private until the privacy check passed; public since 23 Dec |
| D31 | Default model | Inkling 2 Mini, low effort. If it isn't on the Mac or can't run, the best model that can *(31 Dec)* |
| D32 | Default context size | 32k tokens |

## 4. Stricter rules, all confirmed on 23 Nov 2026

Working out the guardrails showed that some earlier suggestions weren't safe enough.

| # | Change | Why |
|---|---|---|
| N1 ✓ confirmed 23 Nov | **Writing outside the project is blocked.** Earlier: ask | One careless click could damage another project |
| N2 ✓ confirmed 23 Nov | **Commands can't read secret files.** Each project has one switch, off by default, that lets commands read `.env` files and turns off browsing for that whole project | A local model doesn't send secrets to a company, but a website, a commit or saved output still could |
| N3 ✓ confirmed 23 Nov | **A chat that has read a secret can't use the browser.** With the `.env` switch on, no chat in that project can | Otherwise a web page could trick the model into sending it |
| N4 ✓ confirmed 23 Nov | **Commands have no network, including `localhost`.** The one exception is a package install you audit and press Run on (you asked for this on 23 Nov) | Ollama and neo listen on `localhost`, and neo may hold your logins. So the agent can't test a local web server yet |
| N5 ✓ confirmed 23 Nov | **"Control files" always ask**, even in Accept edits: `Makefile`, `package.json`, CI files, `AGENTS.md` and similar | They can run code later, outside the sandbox |
| N6 ✓ confirmed 23 Nov | **Mission Control shows Review, not Allow** | You should see the whole action before allowing it |
| N7 ✓ confirmed 23 Nov | **Web addresses written by the model ask first**, showing the full address | Private data can be hidden in an address |
| N8 ✓ confirmed 23 Nov | **`git add` and `git commit` always ask**, can't change hooks or git settings, and pushing is blocked. You push yourself | Without this exception, commits couldn't work, because `.git` is protected |
| N9 ✓ confirmed 23 Nov | **Auto-check warns if test files were changed** | A model can "pass" by weakening the tests |
