# Stage 5.8 result: 8 of 10, a pass

Run 16 Dec, once, through the release core on copies of the 10 projects (no secret files, no chats, no model). Answers: [ANSWERS.md](ANSWERS.md), confirmed before the run. The reading rules didn't change between the two.

| # | Project | Shown | Right? |
|---|---|---|---|
| 1 | Gavel | P2 (evaluation corpus + graders…) | Yes |
| 2 | Macfolio | Phase 5, the content pass | Yes |
| 3 | applyr | No step | Yes |
| 4 | Interview-Agent | DEEPGRAM_API_KEY needs to be added to .env | Yes |
| 5 | Research-agent | 1.5 Basic Chat Endpoint | Yes |
| 6 | N8N projects | Import the workflow to production n8n… | Yes |
| 7 | bookly | Replace placeholder testimonials… | Yes |
| 8 | kns | The broader polished matrimony/plans flow… | Yes |
| 9 | Triage-agent | No step: its notes are in `code/DOCS/`, which isn't read | **No** |
| 10 | refundtrail | An old step from further down `PROGRESS.md`, line 112 | **No** |

**refundtrail is the worse miss:** a wrong step, not a missing one. Its file is a log with the newest entry on top. The newest entries write "Next, in order:", which isn't read as a "Next:" line, so the first plain "Next:" further down was shown, though it was done days ago.

**What this doesn't show:** the file layouts had been looked at before the rules were written, and before this stage's change only refundtrail had a file that was read. None of the copies had chats, so the model's Tasks and "Next:" line weren't part of it.

## Fixed afterwards, not counted in the score

"Next, in order:" is now read as a "Next:" line, and so are "Next step(s):", "Next up:" and "Next action(s):". Run again on the 10 notes files alone: refundtrail shows the labelling step, and the other nine are unchanged. Triage-agent is left as it is: searching every folder could bring in notes that aren't the project's own. The score stays 8 of 10, as the fix was written with the answer known.
