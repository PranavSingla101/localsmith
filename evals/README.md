# Evals

Model tests on real coding tasks, scored by tests. Stage 0's ten tasks are in [stage0/tasks](../stage0/tasks/README.md); they move here when the agent can run them (Stage 4.7). Real-model runs need your go-ahead, one model at a time, after checking `ollama ps` and the other project's eval lock.

## Stage 4.7
`real_stage0_tasks_through_the_agent` (core, ignored by default) runs the ten tasks through the real agent and saves each project and reply; [score47.py](score47.py) scores them with Stage 0's hidden checks in Stage 0's sandbox:

    LOCALSMITH_TOOLS=~/.nvm/versions/node/v24.18.0 LOCALSMITH_MODEL=<model> LOCALSMITH_OUT=<folder> cargo test real_stage0 -- --ignored --nocapture
    python3 -B evals/score47.py <folder>

14 Dec, Qwen 3.6: 4, 8 and 8 of 10.

19 Dec, Qwen 4 (Unsloth's `Qwen4-35B-A3B` build, llama.cpp, 32k context set with `LOCALSMITH_CONTEXT=32768`): 10, 8 and 10 of 10. Each run took 7 to 9.5 minutes. Run 2's two misses are both false claims: task 2's `parse_duration` failed 2 of 3 hidden tests, with a reply saying the tests couldn't be linked; task 9 left `src/store.js` alone and didn't sort, but said "All 8 tests pass". Its own tests did pass. No crash, no stopped task, memory back to about 70% free after each run.

## Stage 6.7
Browsing with real models: [browser/RESULT.md](browser/RESULT.md).
