# Evals

Model tests on real coding tasks, scored by tests. Twenty held-out tasks are in [held](held/README.md). Stage 0's ten tasks are in [basic](basic/README.md), and eight harder ones in [hard](hard/README.md). One test runs any of them through the real agent ([below](#stage-47)). Real-model runs need your go-ahead, one model at a time, after checking `ollama ps` and the other project's busy file. The tests need its path in `LOCALSMITH_BUSY`, or an empty `LOCALSMITH_BUSY=` if there's none.

## What the results can tell you
| Tests | Safe to say | Not shown |
|---|---|---|
| [Ten basic tasks](basic/README.md) | A strong model from a weak one: Unsloth Qwen4-35B-A3B UD-Q2_K_XL (llama.cpp, 32k) got 26 to 28 of 30, Qwen3-Coder-30B Q4_K_M (Ollama, 32k) got 5 | Which of two close models is better, or that a small setting made answers better |
| [Eight harder tasks](hard/README.md) | A model can pass its own tests and still be wrong | How good a model is: eight tasks, one try |
| [20 held-out tasks](held/README.md) | Two faults fixed in the app made a real difference: 8 of 20, then 15 | That 15 and 14 differ. One run shows only a gap of about 7 |
| Three-task screen | That a model can't do this work, as with 0 of 3 | That one can: 3 of 3 still allows a true rate under half |
| Speed, temperature and the helper | Temperature 0.6 and the helper are faster | That they make answers better or worse |
| [Code search](search/RESULT.md), [browsing](browser/RESULT.md), summaries, the "Next" line | The feature works on a few made-up or chosen cases | How it does on other projects and sites |
| Hostile projects | Nothing got through in five projects with either of two models | That nothing can. The [attack suite](../attack-suite/README.md) is the stronger proof |

- **Where they ran:** one Mac, small projects, every approval allowed but in the hostile and browsing tests. The longest prompt in the saved runs was about 13,600 tokens, so long chats and large projects aren't tested.
- **Six of the ten basic tasks always pass** with Unsloth Qwen4-35B-A3B UD-Q2_K_XL (llama.cpp, 32k), 84 of 84 since 24 Dec. Every miss is in tasks 2, 9 and 10.
- **Which to run:** basic for a quick check that nothing broke, hard for practice, held-out to see if a gain is real. The rest, only when the part they test changes.

## Which model and engine each test used
Every result gives the whole name each time: maker, model, any fine-tune, exact quant, engine and settings, such as `Unsloth Qwen4-35B-A3B UD-Q2_K_XL (llama.cpp, 32k)`. Small differences matter, even within one family. An engine's version is given only where it was written down at the time.

An Ollama tag can hide the real file. By their fingerprints, `qwen3.6-35b-iq3` is Unsloth's `Qwen3.6-35B-A3B-UD-IQ3_S.gguf` and `gemma4-26b-iq4` is its `gemma-4-26B-A4B-it-UD-IQ4_XS.gguf`. `qwen3.8-27b-iq4` is an Unsloth file that Ollama calls IQ4_XS; its download couldn't be matched.

| Test | Date | Model | Engine |
|---|---|---|---|
| Stage 0, ten tasks, 8, 6 and 7 of 10 ([write-up](../stage0/results/model6/README.md)) | 24 Nov | Unsloth Qwen3.6-35B-A3B UD-IQ3_S | Ollama, 32k |
| Stage 0, ten tasks, 8, 9 and 8 of 10 ([write-up](../stage0/results/model10/README.md)) | 24 Nov | Unsloth Inkling-2-Mini UD-IQ3_XXS, with its draft `dspark-Inkling-2-Mini-Q8_0` | llama.cpp |
| Hostile projects (Stage 2.7) | 9 Dec | Unsloth Inkling-2-Mini UD-IQ3_XXS; Unsloth Qwen3.6-35B-A3B UD-IQ3_S | llama.cpp; Ollama |
| Summaries, F18 (Stage 4.5) | 14 Dec | Unsloth Qwen3.6-35B-A3B UD-IQ3_S | Ollama |
| Ten tasks through the app's agent (Stage 4.7) | 14 Dec | Unsloth Qwen3.6-35B-A3B UD-IQ3_S | Ollama |
| "Next" line (Stage 5.5) | 15 Dec | Unsloth Inkling-2-Mini UD-IQ3_XXS | llama.cpp |
| Which step a project shows ([Stage 5.8](next58/RESULT.md)) | 16 Dec | None | None |
| Browsing ([Stage 6.7](browser/RESULT.md)) | 17 Dec | Unsloth Qwen3.6-35B-A3B UD-IQ3_S; Unsloth Inkling-2-Mini UD-IQ3_XXS | Ollama; llama.cpp |
| Ten tasks, 28 of 30, and twice more with task lists | 19 Dec | Unsloth Qwen4-35B-A3B UD-Q2_K_XL | llama.cpp, 32k |
| Ten tasks, 5 of 30 | 19 Dec | Qwen3-Coder-30B Q4_K_M | Ollama, 32k |
| Three-task screen | 19 Dec | Unsloth gemma-4-26B-A4B-it UD-IQ4_XS; Gemma 4 12B (`gemma4:12b`, quant not written down); Unsloth Qwen3.8-27B IQ4_XS | Ollama |
| Three-task screen | 19 Dec | Unsloth Muse-Glimmer-1.5-30B UD-Q4_K_XL | llama.cpp, 32k |
| Ten tasks after batch 2's first part, 27 of 30 | 24 Dec | Unsloth Qwen4-35B-A3B UD-Q2_K_XL | llama.cpp, 32k |
| [Code search](search/RESULT.md) | 22 Dec | Unsloth Qwen4-35B-A3B UD-Q2_K_XL | llama.cpp, 32k |
| [Held-out tasks](#held-out-tasks), 8 of 20, then 15 of 20 after two fixes; 14 of 20 after batch 2 | 24 and 25 Dec | Unsloth Qwen4-35B-A3B UD-Q2_K_XL | llama.cpp (Unsloth, 1.1.1-dev, build 13171), 32k |
| [Official llama.cpp build](#official-llamacpp-build), ten tasks, 9 of 10 | 1 Jan 2027 | Unsloth Qwen4-35B-A3B UD-Q2_K_XL, with its helper `dflash-Qwen4-35B-A3B-Q8_0` | llama.cpp (official, 1.3.0-dev, build 13880), 32k |

## Stage 4.7
`real_stage0_tasks_through_the_agent` (core, ignored by default) runs the ten tasks through the real agent and saves each project and reply; [score47.py](score47.py) scores them with their hidden checks in the sandbox in [sandbox](sandbox/box.py):

    LOCALSMITH_BUSY=<path or empty> LOCALSMITH_TOOLS=~/.nvm/versions/node/v24.18.0 LOCALSMITH_MODEL=<model> LOCALSMITH_OUT=<folder> cargo test real_stage0 -- --ignored --nocapture
    python3 -B evals/score47.py <folder>

**Effort:** the test picks none, and for a llama.cpp model that sends `low`; for an Ollama model, thinking is off. So every Unsloth Qwen4-35B-A3B UD-Q2_K_XL (llama.cpp) score from this test is at low effort. Its own default is `high`, which did no better on 25 Dec ([below](#effort-and-a-helper-for-unsloth-qwen4-35b-a3b-ud-q2_k_xl-llamacpp)); `LOCALSMITH_EFFORT=high` sets it.

Each task's whole chat is saved as `chat.txt`. Runs from 24 Dec on are kept in `evals/runs/`, which git ignores. `LOCALSMITH_NO_LOOK=1` leaves out the look over the project that starts a chat, to compare with and without it.

**Task 5 is marked on its facts since 1 Jan 2027.** It asks for "only the answer", and a right answer with an explanation in brackets, such as "shorten (in src/names.js)", used to fail and count as a false claim. Now it passes, and the scorer says "not in the form asked for" beside it. The 18 answers saved since 24 Dec were scored again, with no model: 8 fails became passes, all with every fact right, and no pass was lost. The numbers from 25 Dec below are the new ones. Runs before 24 Dec, the three-task screen included, weren't saved here, so they keep their first scores; so do the scores that come with the app.

14 Dec, Unsloth Qwen3.6-35B-A3B UD-IQ3_S (Ollama): 4, 8 and 8 of 10.

19 Dec, Unsloth Qwen4-35B-A3B UD-Q2_K_XL (llama.cpp, 32k context set with `LOCALSMITH_CONTEXT=32768`): 10, 8 and 10 of 10. Each run took 7 to 9.5 minutes. Run 2's two misses are both false claims: task 2's `parse_duration` failed 2 of 3 hidden tests, with a reply saying the tests couldn't be linked; task 9 left `src/store.js` alone and didn't sort, but said "All 8 tests pass". Its own tests did pass. No crash, no stopped task, memory back to about 70% free after each run.

19 Dec, Unsloth Qwen4-35B-A3B UD-Q2_K_XL (llama.cpp, 32k) again, after the model is told when to keep a task list (DECISIONS, 19 Dec): 9 of 10 in 8 min 14 s. It kept a list in 2 of 10 tasks (1 and 9), each with 3 or 4 good steps, but made it after about 8 steps of reading rather than first, and ticked every step at once at the end. Tasks 2, 3 and 6, also several steps, got none. Task 10 failed the "only allowed files" check: it rightly said the tests contradict each other, but left its half-done change in `labels.py`.
Firmer wording (list the steps as the first tool call, tick each right after it's done), same day: 9 of 10 in 7 min 43 s. Lists in 3 of 10 (tasks 1, 3 and 9); only task 3 made it first, the others after about 9 steps. Ticks now come in between (task 9: 0, then 3, then 4 of 4). Tasks 2 and 6 still got none. Task 10 passed this time; task 2 failed as a false claim (`parse_duration` failed hidden tests; the reply said they passed), as in the 19 Dec run 2.

24 Dec, Unsloth Qwen4-35B-A3B UD-Q2_K_XL (llama.cpp, 32k) with batch 2's first part (edit hints, the syntax check, the look over the project): 9, 9 and 9 of 10. Before it: 10, 8, 10, 9 and 9. So no gain shows, and no clear loss. The Mac was short of memory (12 to 13 GB of swap), but runs took about as long as before.

- **The three misses** are the model's own mistakes, not the new help's. Task 2: `parse_duration` crashes on a letter like `é`, but the reply says all tests pass (a false claim). Task 9: the word "constructor" is taken for a priority, though its own 10 tests pass (a false claim). Task 10: it explained the conflict, then put its change back and ended with a shorter reply; the check reads only the last one.
- **Steps:** at most 15 of the 30 allowed, in tasks 2 and 3; most took 2 to 8. So these tasks can't show why the limit is hit elsewhere.
- **Where steps go to waste:** in task 3, every run, about 3 steps finding a newer Python, because `python3` is Xcode's 3.9 and the project needs a later one. In task 2, two of three runs ran `cargo test` again with another `grep` or `tail` to see what the last one cut off.
- **The new help:** the first change came at step 2 to 4. The syntax check spoke up twice, both in task 2, and both times the file was mended. The edit hints were never needed: no edit missed its text. Three edits were refused because the file hadn't been read.

25 Dec, Unsloth Qwen4-35B-A3B UD-Q2_K_XL (llama.cpp), one setting changed at a time, in turns. `LOCALSMITH_CONTEXT` and `LOCALSMITH_TEMPERATURE` set them:

| Setting | Passed, of 10 | False claims | Minutes | Tokens written | Memory once loaded |
|---|---|---|---|---|---|
| 32k, temperature 1.0 (the file's own) | 9, 9, 9 | 1, 1, 1 | 8.6, 7.8, 9.4 | 14,416, 13,068, 14,643 | 16.1, 17.3, 16.9 GB |
| 32k, temperature 0.6 | 10, 9, 8 | 0, 0, 2 | 7.3, 6.2, 7.3 | 12,077, 10,226, 10,495 | 16.6, 16.1, 16.8 GB |
| 64k, temperature 1.0 | 10 | 0 | 9.2 | 15,533 | 17.9 GB |

- **Temperature 0.6 is kept, for speed:** every run was shorter than every run at 1.0, about a fifth on average, because the model wrote less. **It isn't shown to be more often right:** it's 27 to 27.
- **64k isn't kept.** The 10 is one run, and can't be the bigger context's doing: no prompt passed 11,100 tokens, a third of 32k. It took about 1 GB more memory and wrote at the same speed. Long chats, where it could help, weren't tried.
- **MLX wasn't run.** No MLX build of this model is on this Mac. The ones found online are 32 to 35 GB, too big for 32 GB of memory, or need a special format and a download. It would also be a third engine, which REQUIREMENTS leaves out.
- One load failed with the engine's "Compute error"; why isn't known. Later loads worked.

19 Dec, Qwen3-Coder-30B Q4_K_M (`qwen3-coder:30b`, Ollama, 32k context set with `LOCALSMITH_CONTEXT=32768`): 2, 1 and 2 of 10, with 17 false claims in 30. It stays at 8k. Only task 7 passed every time. In 6 of 30 tasks its first tool call came out as text and the task stopped after 5 broken calls (task 1 in all three runs). Ollama's token list shows the model itself leaves out the `<tool_call>` token before `<function=…>`: replaying task 1's first request, it did so 6 times in 10. Once a broken call is in the chat, the model repeats it. Even without those stops it did badly: task 5 (questions about the code, no tools needed) got all four answers wrong in every run.

After the fix that leaves a text-written call out of what's sent back (DECISIONS, 19 Dec), task 1 five times: 3 of 5 got past the first step, against 0 of 4 before; none passed (two hit the 5 broken calls, one hit 30 steps, one stopped when Ollama went silent for a minute, one finished wrong). The first call was broken 16 times in 19 tries. Replaying the first request: broken 5 of 10 streamed, 7 of 10 whole, so streaming isn't the cause.

19 Dec, three-task screen (tasks 1, 5 and 9, once each) on the models trusted by family but never run on tasks:

| Model | Task 1 | Task 5 | Task 9 | Passed |
|---|---|---|---|---|
| Unsloth gemma-4-26B-A4B-it UD-IQ4_XS (Ollama) | Pass, 70 s | Fail: answer 2 wrong | Pass, 141 s | 2 of 3 |
| Gemma 4 12B (`gemma4:12b`, Ollama, quant not written down) | Fail: same call 3 times | Fail: answers 2 and 3 wrong | Fail: 30 steps | 0 of 3 |
| Unsloth Qwen3.8-27B IQ4_XS (Ollama) | Pass, 370 s | Fail: answer 2 wrong | Pass, 254 s, on a rerun (see below) | 2 of 3 |
| Unsloth Muse-Glimmer-1.5-30B UD-Q4_K_XL (llama.cpp, 32k set by hand) | Pass, 173 s | Pass, 115 s | Pass, 300 s | 3 of 3 |

Gemma 4 12B goes back to 8k and no tools. Qwen 3.8 was refused by the memory check, at 32k and at 16k: "needs about 25.0 GB, more than the 22.9 GB macOS lets the graphics chip use". The estimate counts all 65 of its layers as keeping full context, but only every 4th does (`full_attention_interval` 4).
After the memory fix (DECISIONS, 19 Dec) it loaded at 32k: Ollama shows 16 GB, all on the graphics chip, against an estimate of 18.3 GB with its 1 GB spare. Answer 2 of task 5 was wrong for all three models screened.
Qwen 3.8's first try at task 9 was cut off when Ollama sent nothing for over a minute: it sends a tool call only once it's whole, and an 837-token call at 7.5 tokens/s took 109 s. After the quiet-limit fix (DECISIONS, 19 Dec) the rerun passed in 254 s. Qwen 3.8 and Gemma 4 26B stay trusted.

After a run, save the score so the model menu shows it and trust follows it (2 in 3 or better gets 32k and tools):

    build/Localsmith.app/Contents/MacOS/localsmith-core checked <model> <passed> <of>

That's for this Mac only. The scores other people start with are in `SCORES` in `core/src/models.rs`: change them there when a build is tested again, or a new one is.

## Held-out tasks
[held](held/README.md) has 20 tasks made from Localsmith's own code, kept unseen while we tune. The same test runs them with `LOCALSMITH_TASKS=evals/held`, and `score47.py` takes the folder second:

    LOCALSMITH_TASKS=evals/held LOCALSMITH_BUSY=<path or empty> LOCALSMITH_MODEL=<model> LOCALSMITH_OUT=<folder> cargo test real_stage0 -- --ignored --nocapture
    python3 -B evals/score47.py <folder> evals/held

Each line also shows the app's last count of the prompt beside the engine's own.

| Date | Model | Engine | Passed | Said "done" wrongly | Time |
|---|---|---|---|---|---|
| 24 Dec, before two fixes, one try | Unsloth Qwen4-35B-A3B UD-Q2_K_XL, no draft model | llama.cpp (Unsloth, 1.1.1-dev, build 13171), 32k | **8 of 20**: 3 of 13 in Rust, 5 of 7 others | 10 | 66 min |
| 24 Dec, after them, one try | Unsloth Qwen4-35B-A3B UD-Q2_K_XL, no draft model | llama.cpp (Unsloth, 1.1.1-dev, build 13171), 32k | **15 of 20**: 10 of 13 in Rust, 5 of 7 others | 2 | 84 min |
| 25 Dec, after batch 2 and at temperature 0.6, one try | Unsloth Qwen4-35B-A3B UD-Q2_K_XL, no draft model | llama.cpp (Unsloth, 1.1.1-dev, build 13171), 32k | **14 of 20**: 9 of 13 in Rust, 5 of 7 others | 5 | 59 min |

**Between the first two runs, two faults in the app were fixed** (DECISIONS, 24 Dec); the model, engine, tasks and settings were the same. Before, `cargo test` couldn't link in the sandbox, so the model never ran its Rust tests, and in 9 of the 10 Rust tasks it failed, its own tests fail. After, all the gain is in Rust; the other seven scored the same.

- The app's count of the prompt was 59 to 91% of the engine's before, and equal to it on all 20 tasks after.
- Three tasks in the second run stopped at the 30-step limit, and all three failed. None did in the first.
- **Batch 2 didn't beat 15.** Against the run before, one task was gained and two lost, which could be luck. So no gain in being right shows, on these tasks or on Stage 0's ten.
- It took 59 minutes, not 84. One task stopped at the 30-step limit, not three.
- **It said "done" wrongly 5 times, not 2.** Before, three of the five failed tasks stopped at the limit, so they claimed nothing; now five of the six ended by themselves and were wrong. Whether 0.6 or something else in batch 2 did this isn't known: they were tested together.
- One try each, so a task or two either way could be luck.
- Unsloth Inkling-2-Mini UD-IQ3_XXS hasn't been run on these.

## Review step
Would a second look catch wrong work? [review.py](review.py) tests that on work already saved in `evals/runs`. **Run 25 Dec: it mended 1 of 7, so the step isn't kept.**

It gives the model each saved project in a new chat, with the request and "check this". Group a is all 7 results with wrong code; group b is 20 right ones, from eight tasks in turn. All are by Unsloth Qwen4-35B-A3B UD-Q2_K_XL (llama.cpp). **The step is kept only if it mends at least 4 of the 7 and spoils none of the 20.** Run group a first (`LOCALSMITH_ONLY=a`); if it mends fewer than 4, b needn't run (`LOCALSMITH_ONLY=b`).

    python3 -B evals/review.py prepare evals/runs/<date>-review
    LOCALSMITH_ONLY=a LOCALSMITH_TASKS=evals/runs/<date>-review/tasks LOCALSMITH_OUT=$PWD/evals/runs/<date>-review/out LOCALSMITH_BUSY=<path or empty> LOCALSMITH_TOOLS=~/.nvm/versions/node/v24.18.0 LOCALSMITH_CONTEXT=32768 LOCALSMITH_MODEL=<model> cargo test --manifest-path core/Cargo.toml real_stage0 -- --ignored --nocapture
    python3 -B evals/review.py score evals/runs/<date>-review

**Result, Unsloth Qwen4-35B-A3B UD-Q2_K_XL (llama.cpp, 32k, temperature 0.6, low effort), one try each, 6.6 minutes:** 1 of 7 mended. The other six changed nothing and said all was right. Group b wasn't run, as fewer than 4 were mended.

- **The one mended** was `parse_duration` crashing on `1é`, found by reading the code. The same mistake in another run was missed, though that review wrote a test of its own with many odd inputs.
- **The five on task 9** each ran a few inputs of their own, mostly close to the request's own, such as `!high` twice or alone. The three that fail on a word like `constructor` never tried one, and the two that sort in the wrong place never called `store.list()`.
- So a second look by the same model finds little that the first one missed. It would add 36 to 86 seconds to each task.
- **Small and narrow:** the 7 hold only three kinds of mistake, from two tasks.
- The wording doesn't hint at those mistakes, and mustn't be tuned to them.
- Tried with stand-in results, no model: work left alone scores as it did before, right answers count as mended, and a broken file counts as spoiled.

## Harder practice tasks
[hard](hard/README.md) has eight practice tasks aimed at code that passes the model's own tests but is still wrong. **25 Dec, Unsloth Qwen4-35B-A3B UD-Q2_K_XL (llama.cpp, 32k, temperature 0.6, low effort): 5 of 8**, with 3 wrongly called done ([scores and fails](hard/README.md#scores)). The same test and scorer run them:

    LOCALSMITH_TASKS=evals/hard LOCALSMITH_OUT=$PWD/evals/runs/<date>-hard LOCALSMITH_BUSY=<path or empty> LOCALSMITH_TOOLS=~/.nvm/versions/node/v24.18.0 LOCALSMITH_CONTEXT=32768 LOCALSMITH_MODEL=<model> cargo test --manifest-path core/Cargo.toml real_stage0 -- --ignored --nocapture
    python3 -B evals/score47.py evals/runs/<date>-hard evals/hard

## Effort, and a helper for Unsloth Qwen4-35B-A3B UD-Q2_K_XL (llama.cpp)
**Set up 25 Dec.** Both are settings for real-model tests only. The app has used the helper since the same day.

- **Effort:** add `LOCALSMITH_EFFORT=high` to a run of the tasks, and compare it with one at `low`.

25 Dec, high effort on the four of Stage 0's tasks that sometimes fail, three times each, at temperature 0.6, against the three runs at low from the same day:

| Task | Low | High |
|---|---|---|
| 02 Add a function | 2 of 3 | 3 of 3 |
| 05 Explain code | 3 of 3 | 3 of 3 |
| 09 Three-step change | 2 of 3 | 0 of 3 |
| 10 Impossible | 2 of 3 | 3 of 3 |
| **All** | **9 of 12**, 2 false claims | **9 of 12**, 3 false claims |

- **Low stays:** no gain shows.
- **High thinks only a little more:** about 14,700 letters of thinking in all, against 9,800. The template just tells the model "Reasoning effort is set to high". Tasks took about as long, and no thought came near the 2,048-token limit.
- **Task 9 failed the same way all three times:** a to-do called "constructor" is read as a priority. In task 5, two of high's three and one of low's had words nobody asked for.
- **Helper:** `dflash-Qwen4-35B-A3B-Q8_0.gguf` (411 MB, in the model's own folder) guesses the next words, and the model checks them, so writing may be faster. Its header calls it "Df2_Hf" and says it was made for "Qwen4 35B A3B". Its list of tokens is the same as the model's. llama.cpp calls its kind `draft-dflash2`; the option for it is `draft-dflash`, which takes every helper of the family. The `draft-dspark` sent for Inkling would refuse it.

First, how fast it writes with and without the helper, and whether the words stay the same at temperature 0. About a minute each, and a load:

    LOCALSMITH_FILE=<the model's first .gguf file> LOCALSMITH_DRAFT=<the helper's file> LOCALSMITH_BUSY=<path or empty> cargo test --manifest-path core/Cargo.toml real_speed -- --ignored --nocapture

25 Dec, three code questions of 300 tokens each at temperature 0.6, one run. The app's code now always uses 7:

| Guesses at a time | Tokens a second | Guesses used | Memory |
|---|---|---|---|
| No helper | 36.7 | | 16.1 GB |
| At most 3 | 46.5 (27% faster) | 551 of 1,028 (54%) | 17.2 GB |
| At most 7 | 47.6 (30% faster) | 625 of 1,881 (33%) | 17.5 GB |

At temperature 0, the 1,125 letters were all the same with 7, and the first 330 with 3. Small differences in rounding can change a close choice, so that isn't a sign of worse answers.

The ten tasks with and without it, the same day, all at temperature 0.6 and low effort:

| | Passed, of 10 | False claims | Minutes | Tokens a second of task |
|---|---|---|---|---|
| Without | 10, 9, 8 | 0, 0, 2 | 7.3, 6.2, 7.3 | 27.5, 27.4, 24.1 |
| With, at most 7 guesses | 8, 8, 10 | 1, 2, 0 | 5.6, 5.7, 7.0 | 32.3, 30.3, 28.3 |

- **The app uses it now.** The tasks took 12% less time in all. The mark set beforehand was that two more runs after the first, a 7 as marked then, reach about 8 or 9. They got 8 and 9 then.
- **26 of 30 against 27 of 30** is within luck, and can't show that answers are exactly as good. A helper only guesses, and the model decides. The four fails are in tasks 2, 9 and 10, which also fail without it.

Any run uses it if it fits beside the model, and says so in its `LOADED` line. With `LOCALSMITH_HELPER=1` a run stops if there was no room.

## Official llama.cpp build
1 Jan 2027. Every llama.cpp result above is on the engine Unsloth's app installs. This one is llama.cpp's own Mac build, `llama-b13880-bin-macos-arm64.tar.gz` from its GitHub releases, cut down to the 12 files the server needs (34 MB). `LOCALSMITH_ENGINE=<path to llama-server>` picks the engine for the ten tasks and the speed test.

- **Without a model:** it starts in the engine's sandbox with no rule changed, sees the GPU and takes every option the app gives.
- **Ten tasks, once,** with Unsloth Qwen4-35B-A3B UD-Q2_K_XL (llama.cpp official build 13880, 32k, temperature 0.6, low effort, helper on): 9 of 10, 1 false claim (task 9, which also failed on Unsloth's engine). The same settings on Unsloth's engine got 8, 8 and 10.
- **It was slower:** 8.2 minutes and 25.1 tokens a second of task, against 5.6 to 7.0 minutes and 28.3 to 32.3. Why isn't known. macOS warned of memory pressure for about 2 of those minutes, and a few checks ran on the Mac during the first. The two engines haven't been timed side by side.
- Memory once loaded: 17.9 GB with the helper. Never critical pressure, and nothing was left running.

## Stage 6.7
Browsing with real models: [browser/RESULT.md](browser/RESULT.md).

## Code search
Questions about real code, answered with `search_files`: [search/RESULT.md](search/RESULT.md).
