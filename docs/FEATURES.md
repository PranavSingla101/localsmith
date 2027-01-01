# Localsmith: features

For each feature: **what it is**, **what it does**, **how it works** and **done when**. Screens are in [UI.md](UI.md), safety in [GUARDRAILS.md](../GUARDRAILS.md). "Stage" refers to [PLAN.md](PLAN.md).

---

## F1. Loading and switching models · Stage 1
- **What it is:** a menu of the local models on your Mac.
- **What it does:** click one and Localsmith loads it.
- **How it works**
  1. Finds models from Ollama and GGUF files.
  2. Hides cloud models.
  3. You choose one, for this chat.
  4. When you send, it checks memory, unloads its previous model and loads this one.
  5. A small test message confirms it works.
- **Done when:** every local model listed in ARCHITECTURE section 7 loads, answers and unloads 10 times in a row with no leftover process, and no cloud model appears.

## F2. Effort · Stage 1
- **What it is:** how hard the model thinks.
- **What it does:** lower effort answers sooner. There's no fast mode switch (removed 24 Nov); Inkling's helper model is used automatically when memory allows.
- **How it works**
  1. The menu shows only choices that model supports.
  2. Inkling starts at Low, which scored 10/10 in your test against 9/10 at default.
  3. Changing effort applies to the next message. For Inkling the chat is reread, so the menu shows the likely time.
- **Done when:** each choice changes what's sent to the engine, and unsupported ones are hidden.

## F3. Per-chat model, and switching mid-chat · Stage 1
- **What it is:** each chat remembers its model and effort.
- **What it does:** you can change model and carry on the same conversation.
- **How it works**
  1. Opening a chat loads nothing.
  2. Sending loads that chat's model.
  3. The new model reads the conversation, with progress shown.
  4. If it's too long, you're offered a summary first.
  5. A divider marks the switch.
- **Done when:** a chat survives switching between two models and back, with tool results intact.

## F4. RAM usage · Stage 1
- **What it is:** a card showing memory use.
- **What it does:** tells you what the model uses and whether the Mac is under pressure.
- **How it works:** updates every 2 seconds while visible, stops when hidden, and follows macOS memory pressure.
- **Done when:** the model's number is within 5% of the engine process's footprint plus its model files in memory, as `vmmap` reports them after the model has answered a real prompt. Mixture-of-experts models may read higher: their whole file is in memory, but `vmmap` counts only the parts used so far. (Activity Monitor leaves out the model files, so a 12 GB model would show as 1 GB. Changed 6 Dec.)

## F5. Context ring · Stage 1
- **What it is:** a ring that fills as the chat gets longer.
- **What it does:** click it to see what's using the space, and to summarise.
- **How it works:** exact counts from llama.cpp; totals from Ollama, with the split estimated.
- **Done when:** the total matches the engine's own count, and estimates are labelled.

## F6. Chat and Recents · Stage 1, files in Stage 4
- **What it is:** conversations without a project.
- **What it does:** questions and code in the chat, with files you attach. No file or command tools.
- **How it works**
  1. Attaching uses the macOS file window.
  2. The file's text goes with that message only.
  3. Drag the chat into a project to give it that folder.
- **Done when:** tests show a Recents chat can't list, read or change any file.

## F7. Projects · Stage 2
- **What it is:** a folder the agent may work in.
- **What it does:** groups chats, project notes, the check command and saved rules.
- **How it works**
  1. `+` opens the macOS folder window.
  2. Localsmith checks the folder and shows what it found.
  3. You approve its notes, or leave them off.
  4. The `.env` switch starts off (GUARDRAILS section 8).
  5. Removing it keeps the folder and moves its chats to Recents.
- **`+` on a project** opens a new chat there with default settings. Nothing is saved until you send.
- **Done when:** removing a project leaves every file identical, byte for byte.

## F8. Reading and editing files · Stage 2
- **What it is:** the agent's file tools.
- **What it does:** lists, searches, reads, creates, edits and trashes files in the project.
- **How it works:** every path goes through the Guard; edits need one exact match; diffs show in the chat.
- **Done when:** path and secret attack tests pass, a crash mid-edit never leaves a half-written file, and 10,000 saves by another program during edits lose nothing.

## F9. Running commands · Stage 2
- **What it is:** shell commands in a sandbox.
- **What it does:** runs builds and tests after you approve.
- **How it works:** shows the exact command and limits, runs it sandboxed, streams output, ends everything it started.
- **Done when:** all sandbox and command attack tests pass.

## F10. Permission modes · Stage 2
- **What it is:** Manual, Plan, Accept edits.
- **What it does:** sets what needs your approval.
- **How it works:** the core holds the mode; you change it by the message box. (`⇧⇥` isn't built yet.)
- **Done when:** every cell of the table in GUARDRAILS section 6 has a passing test.

## F11. Plan mode · Stage 2
- **What it is:** a read-only mode that ends in a plan.
- **What it does:** the agent studies the project and proposes steps.
- **How it works**
  1. It reads and lists only.
  2. It submits a plan, shown as a card.
  3. You choose Keep planning, Approve in Manual, or Approve in Accept edits.
  4. Approved steps become the task list.
- **Done when:** no file changes or commands are possible before your click.

## F12. Stop and steer · Stage 2 (Stop), Stage 3 (steer)
- **What it is:** control while the agent works.
- **What it does:** Stop ends the task. Steer adds a correction for the next step.
- **How it works:** Stop doesn't need the model. Steering messages wait, and can be edited or deleted until read.
- **Done when:** Stop works within 1 second at every state, including during a command and an approval.

## F13. Undo to a checkpoint · Stage 3
- **What it is:** a way back to how files were before any of your messages.
- **What it does:** restores files the agent changed, for 24 hours.
- **How it works**
  1. Copies each file before its first change.
  2. Shows what would change.
  3. Stops if you edited a file since.
  4. Saves the current state, then restores.
- **By typing:** a message that is only "undo" (or "undo that") opens the same preview, for the newest task with something left to undo. It isn't sent to the model. The model is told it can't undo, and is told when you did.
- **Limits:** can't undo commands or websites.
- **Done when:** 1,000 random edit and undo sequences restore exact bytes, and your own edits are never overwritten.

## F14. Auto-check · Stage 3
- **What it is:** your project's tests, run by the app after edits.
- **What it does:** sends failures to the model, up to 3 tries.
- **How it works:** see ARCHITECTURE section 9.
- **Done when:** pass, fail, timeout, couldn't run, stale and edited-tests results are all shown correctly.

## F15. `@file` · Stage 4
- **What it is:** pointing at a file while typing.
- **What it does:** includes its text in your message.
- **How it works**
  1. Type `@` and part of a name.
  2. Recent files come first; ignored files are left out.
  3. `@cart.py:20-60` includes those lines.
  4. Folders include only names.
  5. Over 4k tokens, choose part or all.
- **Done when:** results appear within 0.1 s in a 10,000-file project, and secrets always ask.

## F16. Tasks panel · Stage 4
- **What it is:** a checklist beside the chat.
- **What it does:** keeps the model on track and shows you progress.
- **How it works:** only the model adds, ticks and removes steps; you only read it. Unfinished steps appear in Mission Control.
- **Done when:** nothing in the panel can be edited by you, and lists survive a restart.

## F17. Files panel · Stage 4
- **What it is:** the project's folder tree.
- **What it does:** a viewer like Claude's: tabs, path, folder tree with a name filter, coloured code, and formatted Markdown. It also shows changes and opens your editor.
- **How it works:** read-only; loads folders as you open them.
- **Not included:** searching inside files, and editing.
- **Done when:** a 10,000-file project opens smoothly, resizing is smooth, and secrets never preview.

## F18. Summarising · Stage 4
- **What it is:** shortening old messages for the model.
- **What it does:** keeps long chats working.
- **How it works:** see ARCHITECTURE section 6.
- **Done when:** after a summary, the model still knows the goal, changed files and next step in at least 8 of 10 test chats.

## F19. Mission Control · Stage 5
- **What it is:** the opening page.
- **What it does:** shows what needs you, what's running, what's done, and the next step in each project. It can also run a project's tests without a model.
- **How it works:** see ARCHITECTURE section 11.
- **Order of importance**
  1. Approvals and questions
  2. Failed or interrupted tasks
  3. Items your notes mark as waiting on you
  4. Finished work you haven't seen
  5. Uncommitted or unpushed work left for 3 days
- **Done when**
  - it opens within 1 second with 20 projects
  - opening it never loads a model or changes a project
  - every project detail shows its source
  - it can't approve anything, and approvals can't be hidden
  - disagreements are flagged
  - in a 10-project test, the right next step shows for at least 8

## F20. "Next" line · Stage 5
- **What it is:** one line ending a finished reply, such as "Next: test refunds".
- **What it does:** tells Mission Control the next step when tasks, boards and notes don't.
- **How it works:** part of the reply, so no extra model call. 200 characters at most, labelled as the model's.
- **Done when:** it can't hide a fact from git, and a missing line breaks nothing.

## F21. Notifications · Stage 5
- **What it is:** Mac notifications and a Dock badge.
- **What it does:** tells you when approval is needed or a task fails.
- **How it works:** off while Localsmith is in front. Clicking opens the item.
- **Done when:** no notification can approve anything, or show code or secrets.

## F22. Browsing with neo · Stage 6
- **What it is:** web browsing through BrowserOS neo.
- **What it does:** finds, reads and, with approval, clicks on pages.
- **How it works:** see ARCHITECTURE section 12 and GUARDRAILS section 13.
- **Done when:** all browser attack tests pass; on the earlier browser project's three read-only tasks, with real models, the tools work and the limits hold; and every quote marked as found is on a page it read. How often the models answer right is reported ([result](../evals/browser/RESULT.md)) but doesn't decide it. *(Changed 17 Dec, after the runs: it asked for correct, quoted answers on all three.)*

## F23. Data and export · Stage 1 basics, Stage 7 complete (built 17 Dec)
- **What it is:** control of your own data.
- **What it does:** export a chat as Markdown, see storage, delete everything.
- **Done when:** deleting a chat leaves none of its text in the data folder.

## F25. Ready-to-run installs · Stage 4
- **What it is:** a card for adding packages.
- **What it does:** prepares the exact command and the facts to audit, with a Run button.
- **How it works**
  1. The agent proposes packages and why.
  2. You press Check to see four facts: age, licence, known problems, install script.
  3. You press Run, or Deny.
  4. It installs with scripts off and shows what changed.
  5. The agent continues with the result.
- **Limits:** npm, pnpm, bun, uv, pip and cargo. Homebrew and `git push` get Copy and Open in Terminal.
- **Done when:** attack group M passes, and each of the six tools installs, fails and undoes its manifest correctly in a test project.

## F24. Setup for others · Stage 8
- **What it is:** what other people need.
- **How it works:** an engine comes with the app. The [README](../README.md#build-and-open-it) says which model to download and how, and with none on the Mac the app says so.
- **Left out** *(1 Jan 2027, your choice)*: setup screens and a model downloader in the app.
- **Done when:** a Mac with no models reaches a first reply by following the README.
