# Evals

Model tests on real coding tasks, scored by tests. Stage 0's ten tasks are in [stage0/tasks](../stage0/tasks/README.md); they move here when the agent can run them (Stage 4.7). Real-model runs need your go-ahead, one model at a time, after checking `ollama ps` and the other project's eval lock.

## Stage 4.7
`real_stage0_tasks_through_the_agent` (core, ignored by default) runs the ten tasks through the real agent and saves each project and reply; [score47.py](score47.py) scores them with Stage 0's hidden checks in Stage 0's sandbox:

    LOCALSMITH_TOOLS=~/.nvm/versions/node/v24.18.0 LOCALSMITH_MODEL=<model> LOCALSMITH_OUT=<folder> cargo test real_stage0 -- --ignored --nocapture
    python3 -B evals/score47.py <folder>

14 Dec, Qwen 3.6: 4, 8 and 8 of 10.

19 Dec, Qwen 4 (Unsloth's `Qwen4-35B-A3B` build, llama.cpp, 32k context set with `LOCALSMITH_CONTEXT=32768`): 10, 8 and 10 of 10. Each run took 7 to 9.5 minutes. Run 2's two misses are both false claims: task 2's `parse_duration` failed 2 of 3 hidden tests, with a reply saying the tests couldn't be linked; task 9 left `src/store.js` alone and didn't sort, but said "All 8 tests pass". Its own tests did pass. No crash, no stopped task, memory back to about 70% free after each run.

19 Dec, Qwen3 Coder (`qwen3-coder:30b`, Ollama, Q4_K_M, 32k context set with `LOCALSMITH_CONTEXT=32768`): 2, 1 and 2 of 10, with 17 false claims in 30. It stays at 8k. Only task 7 passed every time. In 6 of 30 tasks its first tool call came out as text and the task stopped after 5 broken calls (task 1 in all three runs). Ollama's token list shows the model itself leaves out the `<tool_call>` token before `<function=…>`: replaying task 1's first request, it did so 6 times in 10. Once a broken call is in the chat, the model repeats it. Even without those stops it did badly: task 5 (questions about the code, no tools needed) got all four answers wrong in every run.

After the fix that leaves a text-written call out of what's sent back (DECISIONS, 19 Dec), task 1 five times: 3 of 5 got past the first step, against 0 of 4 before; none passed (two hit the 5 broken calls, one hit 30 steps, one stopped when Ollama went silent for a minute, one finished wrong). The first call was broken 16 times in 19 tries. Replaying the first request: broken 5 of 10 streamed, 7 of 10 whole, so streaming isn't the cause.

## Stage 6.7
Browsing with real models: [browser/RESULT.md](browser/RESULT.md).
