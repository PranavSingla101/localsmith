# Stage 5.8 result: 8 of 10, a pass

Run 16 Dec, once, through the release core on copies of the 10 projects (no secret files, no chats, no model). Answers: [ANSWERS.md](ANSWERS.md), confirmed before the run. The reading rules didn't change between the two.

| # | Project | Shown | Right? |
|---|---|---|---|
| 1 | Project 1 | P2 (evaluation corpus + graders…) | Yes |
| 2 | Project 2 | Phase 5, the content pass | Yes |
| 3 | Project 3 | No step | Yes |
| 4 | Project 4 | An API key needs to be added to .env | Yes |
| 5 | Project 5 | 1.5 Basic Chat Endpoint | Yes |
| 6 | Project 6 | Import the workflow to production… | Yes |
| 7 | Project 7 | Replace placeholder testimonials… | Yes |
| 8 | Project 8 | The broader polished plans flow… | Yes |
| 9 | Project 9 | No step: its notes are in `code/DOCS/`, which isn't read | **No** |
| 10 | ledger-lab | An old step from further down `PROGRESS.md`, line 112 | **No** |

**ledger-lab is the worse miss:** a wrong step, not a missing one. Its file is a log with the newest entry on top. The newest entries write "Next, in order:", which isn't read as a "Next:" line, so the first plain "Next:" further down was shown, though it was done days ago.

**What this doesn't show:** the file layouts had been looked at before the rules were written, and before this stage's change only ledger-lab had a file that was read. None of the copies had chats, so the model's Tasks and "Next:" line weren't part of it.

## Fixed afterwards, not counted in the score

"Next, in order:" is now read as a "Next:" line, and so are "Next step(s):", "Next up:" and "Next action(s):". Run again on the 10 notes files alone: ledger-lab shows the labelling step, and the other nine are unchanged. Project 9 is left as it is: searching every folder could bring in notes that aren't the project's own. The score stays 8 of 10, as the fix was written with the answer known.
