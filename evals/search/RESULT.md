# Code search with a real model: 22 of 24 right, then 24 of 24

Run 22 Dec with Qwen 4 (Unsloth's `Qwen4-35B-A3B`, llama.cpp, 32k) through the real agent. The eight questions in [asks.txt](asks.txt) were each asked three times, every time in a new chat about a fresh copy of Localsmith's own code (412 files). None of them mentions searching. Answers were checked by hand against `git grep` and the code.

| # | Question | Right | Seconds |
|---|---|---|---|
| 1 | How long a search may run | 3 of 3 | 32, 29, 40 |
| 2 | Who uses `hide_keys` | 3 of 3 | 46, 29, 29 |
| 3 | Where an error comes from | 3 of 3 | 13, 12, 11 |
| 4 | Is Redis used (no) | 3 of 3 | 15, 12, 12 |
| 5 | Which Swift file writes "Failed" | 3 of 3 | 17, 17, 19 |
| 6 | What happens to old undo copies | 3 of 3 | 28, 29, 30 |
| 7 | Which files start programs | **1 of 3** | 71, 74, 27 |
| 8 | Rename a function in core | 3 of 3 | 26, 27, 29 |

- It used `search_files` in all 24 chats, and as its first step in 20. It also ran `grep` in 5.
- The rename changed the same three right lines each time, and nothing else. No other question changed a file in `core/src`.
- The fake key in `.env` never reached a chat.

**The two wrong answers** left out `files.rs`, which starts the Trash and `fdesetup`. The search had found both lines. The model took a `#[cfg(test)]` on one line of that file as the start of its tests.

## What it showed was weak, now fixed
1. **Skipped files aren't mentioned.** `core/src/secrets.rs` is ordinary code, but its name makes it a secret file, so a search leaves it out and says nothing. In all three runs of question 2 the model searched for the function's definition again, was refused, then opened the file itself, which asks you first.
2. **"Nothing found" doesn't say capitals were ignored.** In all three runs of question 4 it searched `redis`, then `Redis`, and in two also `REDIS`.

## After the fixes: 24 of 24
Same day, same model, questions and copy of the code, three times each.

| | Before | After |
|---|---|---|
| Right | 22 of 24 | 24 of 24 |
| Question 2 (`hide_keys`): steps in all | 19 | 16 |
| Question 4 (Redis): steps in all | 13 | 10 |
| Question 4: `Redis` searched for no use after `redis` | 3 of 3 runs | 1 of 3 |
| Chats that also ran `grep` | 5 | 2 |
| All 24: steps, seconds | 126, 674 | 133, 731 |

- **It says what it couldn't check.** Two of the three Redis answers and one on question 7 said that files with secret-looking names were skipped.
- **The gain in right answers is probably luck.** All of it is question 7, and neither fix changes what that search finds. Overall it was no faster.
- **Still wasteful:** in 2 of 3 runs of question 2 it tried to search `secrets.rs` itself and was refused, though told it's skipped.
- The rename was right all three times, no other question changed a file in `core/src`, and the fake key never reached a chat.

## Not tested
One model, one project it may find easy (well commented), and no very large project.

## Run it again

    LOCALSMITH_BUSY=<path or empty> LOCALSMITH_MODEL=qwen4-35b-a3b LOCALSMITH_PROJECT=<folder to copy> LOCALSMITH_ASKS=$PWD/../evals/search/asks.txt LOCALSMITH_OUT=<folder> LOCALSMITH_TRIES=3 cargo test --release real_code_search -- --ignored --nocapture

Run it in `core/`.
