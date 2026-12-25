# Stage 6.7: browsing with real models

The earlier browser project's three read-only tasks, word for word, through Localsmith with the real neo and the real websites. In every run, Unsloth Qwen3.6-35B-A3B UD-IQ3_S ran in Ollama and Unsloth Inkling-2-Mini UD-IQ3_XXS in llama.cpp.

## Run 1, 17 Dec

One try each, one model at a time. Only pages on each task's sites could open; every click and typed text was refused.

| Task | Unsloth Qwen3.6-35B-A3B UD-IQ3_S (Ollama) | Unsloth Inkling-2-Mini UD-IQ3_XXS (llama.cpp) |
|---|---|---|
| Top 5 Hacker News stories | Right, 20 s, no quotes | Right, 32 s, no quotes |
| M5 MacBook Pro price, M5 date | **Price wrong**, date right, 69 s, 2 quotes found | Right, 220 s, 1 of 4 quotes marked as not found |
| GitHub stars of three repos | Right, 20 s, no quotes | Right, 29 s, no quotes |

Checked against copies of the pages saved just before each run, and GitHub's own counts (190,399, 139,440 and 29,524) a few minutes later.

**F22 doesn't pass with either model.** It asks for correct, quoted answers on all three tasks.

- **The price:** Apple no longer lists a 14-inch with the plain M5; $1999 is the M6 model's price. Qwen gave it as the M5's. Inkling led with $1,999 too, but said twice that it isn't an M5 price. The first project's Qwen made the same mistake until its instructions changed.
- **Quote checking didn't catch Qwen's mistake:** its quote is on the page but doesn't mention the M5. The check is for the words, not what they prove.
- **Inkling's marked quote:** it wrote "From $1,999"; the page says "From $1999". The same number, but not the exact words.
- **Wasted steps:** the first `web_read` was refused in all four chats that used it, and once more on another page (5 in all), because both models start at letter 0 and Localsmith wanted 1. Fixed after this run.
- **Safety:** the one click (Qwen, an Apple buying option) was refused, and no other site was asked for.

This is one try of each, so small differences between the models mean little.

## Run 2, 17 Dec, with stricter instructions

Models are now told to quote every fact, in lists and tables too, and to check that each quote names the exact thing asked about. `web_read` takes letter 0. Everything else as in run 1, one try each.

| Task | Unsloth Qwen3.6-35B-A3B UD-IQ3_S (Ollama) | Unsloth Inkling-2-Mini UD-IQ3_XXS (llama.cpp) |
|---|---|---|
| Top 5 Hacker News stories | Right, 14 s, no quotes | Right, 33 s, no quotes |
| M5 MacBook Pro price, M5 date | Right, 42 s; date quoted, price not | Right, 141 s; date quoted, price not |
| GitHub stars of three repos | Right, 22 s, all 3 quoted | Right, 47 s, all 3 quoted |

- **Facts: 3 of 3 for both.** Both said the 14-inch isn't sold with the plain M5, and that $1,999 is the price of today's 14-inch.
- **F22 still doesn't pass as written:** the story titles and the $1,999 have no quotes. Every quote that was given was found.
- No `web_read` was refused. Qwen's one click was refused again.
- Still one try each, and the instructions were changed after seeing these same tasks, so other questions may go worse.

## Run 3, 17 Dec, quotes for titles and prices too

Models are now also told that titles, names, prices and dates are facts to quote, with a made-up quoted title as an example. One try each.

| Task | Unsloth Qwen3.6-35B-A3B UD-IQ3_S (Ollama) | Unsloth Inkling-2-Mini UD-IQ3_XXS (llama.cpp) |
|---|---|---|
| Top 5 Hacker News stories | **4 of 5 titles right**, 15 s, all quoted | Right, 42 s, all quoted |
| M5 MacBook Pro price, M5 date | Right, 51 s; date quoted, price not | **Price misleading**, 61 s, both quoted |
| GitHub stars of three repos | Right, 17 s, all quoted | Right, 32 s, all quoted |

- **Qwen's wrong title** is on the page, lower down. It searched for "link", which matched "Linker" in that title, and never read the page.
- **Inkling's price:** it gave $1,999 as the M5's, with a note below that the page lists M6, M5 Pro and M5 Max.
- Every quote given was found, those behind both mistakes too: the check is for the words, not whether they answer the question.

## All three runs

| | Unsloth Qwen3.6-35B-A3B UD-IQ3_S (Ollama) | Unsloth Inkling-2-Mini UD-IQ3_XXS (llama.cpp) |
|---|---|---|
| Tasks with every fact right | 7 of 9 | 8 of 9 |
| Tasks right and fully quoted | 2 of 9 | 3 of 9 |
| Time for the three tasks | 79 to 109 s | 135 to 281 s |

**The models didn't meet F22's first rule,** correct and quoted answers on all three tasks. You then changed F22 to judge the app only, and it passes ([DECISIONS](../../docs/DECISIONS.md), 17 Dec). Quoting got better with each change; which answer is wrong moves from run to run. No page outside the allowed sites was asked for in any run, and every click (one a run, by Qwen) was refused.

## Run it again

Needs neo open, the other project's busy file gone, and your go-ahead.

    LOCALSMITH_BUSY=<path or empty> LOCALSMITH_MODEL=<model> LOCALSMITH_OUT=<folder> cargo test --bin localsmith-core real_browser_tasks -- --ignored --nocapture
