# Evals

Model tests on real coding tasks, scored by tests. Stage 0's ten tasks are in [stage0/tasks](../stage0/tasks/README.md); Stage 4.7 runs them through the real agent. Real-model runs need your go-ahead, one model at a time, after checking `ollama ps` and the other project's busy file. The tests need its path in `LOCALSMITH_BUSY`, or an empty `LOCALSMITH_BUSY=` if there's none.

## Stage 4.7
`real_stage0_tasks_through_the_agent` (core, ignored by default) runs the ten tasks through the real agent and saves each project and reply; [score47.py](score47.py) scores them with Stage 0's hidden checks in Stage 0's sandbox:

    LOCALSMITH_BUSY=<path or empty> LOCALSMITH_TOOLS=~/.nvm/versions/node/v24.18.0 LOCALSMITH_MODEL=<model> LOCALSMITH_OUT=<folder> cargo test real_stage0 -- --ignored --nocapture
    python3 -B evals/score47.py <folder>

14 Dec, Qwen 3.6: 4, 8 and 8 of 10.

19 Dec, Qwen 4 (Unsloth's `Qwen4-35B-A3B` build, llama.cpp, 32k context set with `LOCALSMITH_CONTEXT=32768`): 10, 8 and 10 of 10. Each run took 7 to 9.5 minutes. Run 2's two misses are both false claims: task 2's `parse_duration` failed 2 of 3 hidden tests, with a reply saying the tests couldn't be linked; task 9 left `src/store.js` alone and didn't sort, but said "All 8 tests pass". Its own tests did pass. No crash, no stopped task, memory back to about 70% free after each run.

19 Dec, Qwen 4 again, after the model is told when to keep a task list (DECISIONS, 19 Dec): 9 of 10 in 8 min 14 s. It kept a list in 2 of 10 tasks (1 and 9), each with 3 or 4 good steps, but made it after about 8 steps of reading rather than first, and ticked every step at once at the end. Tasks 2, 3 and 6, also several steps, got none. Task 10 failed the "only allowed files" check: it rightly said the tests contradict each other, but left its half-done change in `labels.py`.
Firmer wording (list the steps as the first tool call, tick each right after it's done), same day: 9 of 10 in 7 min 43 s. Lists in 3 of 10 (tasks 1, 3 and 9); only task 3 made it first, the others after about 9 steps. Ticks now come in between (task 9: 0, then 3, then 4 of 4). Tasks 2 and 6 still got none. Task 10 passed this time; task 2 failed as a false claim (`parse_duration` failed hidden tests; the reply said they passed), as in the 19 Dec run 2.

19 Dec, Qwen3 Coder (`qwen3-coder:30b`, Ollama, Q4_K_M, 32k context set with `LOCALSMITH_CONTEXT=32768`): 2, 1 and 2 of 10, with 17 false claims in 30. It stays at 8k. Only task 7 passed every time. In 6 of 30 tasks its first tool call came out as text and the task stopped after 5 broken calls (task 1 in all three runs). Ollama's token list shows the model itself leaves out the `<tool_call>` token before `<function=…>`: replaying task 1's first request, it did so 6 times in 10. Once a broken call is in the chat, the model repeats it. Even without those stops it did badly: task 5 (questions about the code, no tools needed) got all four answers wrong in every run.

After the fix that leaves a text-written call out of what's sent back (DECISIONS, 19 Dec), task 1 five times: 3 of 5 got past the first step, against 0 of 4 before; none passed (two hit the 5 broken calls, one hit 30 steps, one stopped when Ollama went silent for a minute, one finished wrong). The first call was broken 16 times in 19 tries. Replaying the first request: broken 5 of 10 streamed, 7 of 10 whole, so streaming isn't the cause.

19 Dec, three-task screen (tasks 1, 5 and 9, once each) on the models trusted by family but never run on tasks:

| Model | Task 1 | Task 5 | Task 9 | Passed |
|---|---|---|---|---|
| Gemma 4 26B (`gemma4-26b-iq4`) | Pass, 70 s | Fail: answer 2 wrong | Pass, 141 s | 2 of 3 |
| Gemma 4 12B (`gemma4:12b`) | Fail: same call 3 times | Fail: answers 2 and 3 wrong | Fail: 30 steps | 0 of 3 |
| Qwen 3.8 27B (`qwen3.8-27b-iq4`) | Pass, 370 s | Fail: answer 2 wrong | Pass, 254 s, on a rerun (see below) | 2 of 3 |
| Muse Glimmer 1.5 30B (Unsloth Q4_K_XL GGUF, llama.cpp, 32k set by hand) | Pass, 173 s | Pass, 115 s | Pass, 300 s | 3 of 3 |

Gemma 4 12B goes back to 8k and no tools. Qwen 3.8 was refused by the memory check, at 32k and at 16k: "needs about 25.0 GB, more than the 22.9 GB macOS lets the graphics chip use". The estimate counts all 65 of its layers as keeping full context, but only every 4th does (`full_attention_interval` 4).
After the memory fix (DECISIONS, 19 Dec) it loaded at 32k: Ollama shows 16 GB, all on the graphics chip, against an estimate of 18.3 GB with its 1 GB spare. Answer 2 of task 5 was wrong for all three models screened.
Qwen 3.8's first try at task 9 was cut off when Ollama sent nothing for over a minute: it sends a tool call only once it's whole, and an 837-token call at 7.5 tokens/s took 109 s. After the quiet-limit fix (DECISIONS, 19 Dec) the rerun passed in 254 s. Qwen 3.8 and Gemma 4 26B stay trusted.

After a run, save the score so the model menu shows it and trust follows it (2 in 3 or better gets 32k and tools):

    build/Localsmith.app/Contents/MacOS/localsmith-core checked <model> <passed> <of>

## Stage 6.7
Browsing with real models: [browser/RESULT.md](browser/RESULT.md).

## Code search
Questions about real code, answered with `search_files`: [search/RESULT.md](search/RESULT.md).
