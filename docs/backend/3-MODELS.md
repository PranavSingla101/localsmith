# Backend 3: how models load and run

Start with [0-MAP.md](0-MAP.md).

**Built, Stages 1 to 7.** "Checked" means read on the Mac it was built on, on 24 Nov 2026, without loading any model. *(Stage 0)* marks what had to be proven before building.

---

## 1. What was on this Mac (checked 24 Nov 2026)

| Model | Engine | Size on disk | Built-in context | Effort |
|---|---|---|---|---|
| Unsloth Inkling-2-Mini UD-IQ3_XXS | llama.cpp | 11.66 GB | 1,048,576 | 0.0–0.99; default 0.9 |
| Its draft, dspark-Inkling-2-Mini Q8_0 | llama.cpp | 0.40 GB | — | — |
| Unsloth Qwen3.6-35B-A3B UD-IQ3_S | Ollama | 14.58 GB | 262,144; **its file asks for 65,536** | Off, On |
| Unsloth Qwen3.8-27B IQ4_XS | Ollama | 15.18 GB | Read in Stage 1 | Off, On |
| Gemma 4 12B | Ollama | 7.71 GB | 262,144 | Off, On |
| Unsloth gemma-4-26B-A4B-it UD-IQ4_XS | Ollama | 14.79 GB | 262,144 | None |
| Unsloth Muse-Glimmer-30B UD-Q3_K_XL, UD-IQ2_XXS | Ollama | 14.76, 12.15 GB | Read in Stage 1 | None |
| `gpt-oss:20b-cloud` | Remote | 0 | — | **Hidden** |

**Seven findings that shape the design**

1. **Both engines would use far too much memory if left alone.** Inkling's file says a million tokens, and Qwen 3.6's asks for 65k. Localsmith always sets the size itself.
2. **`llama-server` is a 33 KB starter.** The real code is in libraries beside it, so fingerprinting only that file would miss a change. The whole folder is fingerprinted.
3. **Inkling keeps detailed memory for only 8 of its 48 layers.** The other 40 remember the last 1,024 tokens. Going back further needs saved checkpoints, or it rereads everything.
4. **Each checkpoint may be about 170 MB** by my estimate, and the default allows 32. Localsmith sets 2. *(Stage 0)*
5. **Tools and effort sit near the start of Inkling's prompt.** Changing effort, mode or Browser mid-chat makes it reread everything.
6. **Ollama can cut a long prompt.** It has `truncate` and `shift` options; both are set to off, so an over-long prompt fails instead of quietly losing its start. *(Stage 0)*
7. **The two Qwen imports have odd stop words**, including `<think>`, and in 3.6 a piece of template. Localsmith sends its own list. *(Stage 0)*

## 2. Finding models

**Ollama**
1. Ask `127.0.0.1:11434` for its version, to be sure it's Ollama.
2. List its models.
3. Drop any with a remote host or remote model, under 1 MB, or ending in `-cloud`.
4. Ask for each one's details: abilities, context, template.
5. Drop any that Ollama says can't both chat and use tools, such as a "decision" or embedding model. An Ollama too old to say keeps them.

**GGUF files**
1. Look in the Hugging Face cache and folders you add.
2. Read only the header: a few MB of facts such as layers, context and chat template. The model isn't loaded.
3. Sort each file: model, draft, vision part, or a piece of a split model.
4. Attach drafts and vision parts to their model by name and matching facts. *(25 Dec: also a helper in the model's own download whose header says it was made for that model, such as Qwen 4's.)*
5. A model split into parts (`-00001-of-00003` and so on) is listed once, sized with every part, as the memory check needs the whole. If a part is missing it isn't listed, as it couldn't load. A part holding only Qwen 4's n-gram table (`per_layer_token_embd`) isn't counted: llama.cpp reads it from the disk a row at a time.
6. Two files from different Hugging Face accounts with the same model name are both listed, each with its account in front, such as "ISTA-DASLab-Qwen4-35B-A3B" and "unsloth-Qwen4-35B-A3B". A name nobody shares keeps no account. When a model's name changes this way, its chats and your default follow its file *(31 Dec)*.
7. A header with no name, or named only by its number format ("Bf16", "F16", "F32"), is named by its file instead, without `.gguf` and the part number.
8. Refuse damaged headers and impossible sizes.

Runs at opening and when you open the model menu. Results are remembered by file size and time, so it's quick.

## 3. A model's settings

Each model has one saved record:

| Setting | Inkling | Ollama models |
|---|---|---|
| Context | 32,768 | 32,768 |
| Reply limit | 4,096 | 4,096 |
| Temperature and sampling | From its file: 1.0, no cuts. Only Unsloth Qwen4-35B-A3B UD-Q2_K_XL gets its own, 0.6, which was faster *(25 Dec)* | From its file |
| Effort | The words `low`, `medium`, `high` (Inkling's template makes them 0.2, 0.7, 0.9). Only those the template names are offered: Qwen 4's has no `medium` | `think` off or on |
| Thinking limit | 2,048 tokens | Counted by Localsmith |
| Draft | DSpark, when it fits. If the model won't load with it, it's tried without | — |
| Stop words | From its template | Localsmith's list |
| Keeps thinking between steps | Yes (Stage 0: 9 of 10 tasks kept, 6 of 10 dropped) | Per model |

**Untested models** *(31 Dec)*, with no score and from a family never tried, get 32,768 if three things hold, else 8,192:
- The model's file says it can hold that many tokens.
- At 32,768 it would need at least 3 GB less than macOS lets the graphics chip use, by section 4's sum, or by what it used once it has loaded.
- It isn't loaded now. A loaded model keeps the context it was loaded with.

What other apps use at the moment doesn't count, so the context doesn't change from day to day; section 4's check still runs at each load. A model that passed under 2 in 3 test tasks stays at 8,192. Every model gets the same tools: the Guard checks each action, whichever model asks.

**Scores that come with the app** *(31 Dec)*: `models.rs` holds the test-task scores in [evals](../../evals/README.md), so a new Mac shows them and sets context by them. Each is for one exact build on one engine: a GGUF file by its Hugging Face account and file name, an Ollama tag by its name and size. Any other build says "Not checked yet". A score saved on this Mac with `localsmith-core checked` wins.

**The model for new chats** *(31 Dec)*: your default, or Inkling 2 Mini if you never chose one. If it isn't on this Mac or can't run, new chats use the best model that can, by score, then a family we've tried, then size. A model can run if it's under the graphics chip's limit and its engine is there: Ollama is on, or for llama.cpp the built-in engine or one you chose.
- It's worked out each time the models are listed, and shown on New before you send. Your choice in Settings isn't changed.
- While Ollama is off, a default of its own is kept: it isn't gone.
- With no model at all, the message isn't sent. It stays in the box, and the app says what to do. Sending again looks for models again.

## 4. Will it fit?

```
need = file size + context memory + checkpoints + helper + 1 GB
```

**Context memory** comes from the header: layers × tokens × (key + value size) × 1 byte, since it's stored in 8 bits. For Inkling at 32k:

| Part | Estimate |
|---|---|
| Model | 11.66 GB |
| 8 full layers, 8-bit | 0.54 GB |
| 40 short layers, 8-bit | 0.13 GB |
| Checkpoints, up to 2 | 0.34 GB |
| Prompt cache | Off |
| Helper (draft), if it all fits | 0.5 GB; up to 1.4 GB for Qwen 4's |
| Other | 1 GB |
| **Most it should need** | **about 14.2 GB** |

*Measured (Stage 0, [memory1](../../stage0/results/memory1/README.md)), with 16-bit context: 13.5 GB resident at most, 2.4 GB of it the engine's own. 8-bit used 0.74 GB less.*

**Prompt cache off**: it would keep other chats ready in memory, up to 1 GB. Without it, coming back to another chat rereads it, about 50 s at 10k tokens for Inkling. The chat you're in stays fast.

**Context memory is stored in 8 bits.** In Stage 0 it saved 0.74 GB, with every answer the same word for word and no change in speed ([memory1](../../stage0/results/memory1/README.md)). The coding tasks in [evals](../../evals/README.md) have all run with it since; none was long. A 1 GB prompt cache and 32 checkpoints were also tried: both cost memory for no gain.

Inkling runs some layers more than once. If those passes keep separate memory, the estimate is too low. My earlier test measured about 12 GB, before its memory filled. After the first real load, the **measured** number replaces the estimate.

**Compared with**
- What macOS can free now: free, purgeable, and cached file memory.
- The GPU's own limit, read from Metal.

| Result | What happens |
|---|---|
| At least 3 GB to spare | Loads |
| Fits, under 3 GB to spare | Loads with a "Low memory" note |
| Doesn't fit | Asked as you pick the model (`model.fit`): a pop-up with the numbers, **Load Anyway** and Cancel. Cancel keeps the chat's model. If memory changes and it no longer fits when you send, the problem bar offers Load Anyway too. Either way it's for that chat's next task only; macOS then squeezes other apps |
| More than macOS lets the graphics chip use (about two thirds of memory up to 36 GB) | Doesn't load, even anyway |
| Memory pressure already red | Doesn't load, even anyway |

## 5. Loading, step by step

```
None → Checking → Unloading old → Starting → Loading → Testing → Ready ⇄ Busy → Unloading → None
                                      └──────────→ Failed
```

**Every model**
1. **Checking:** nothing generating, no busy file (such as another project's eval lock), file unchanged, memory fits, and not a cloud model (checked again).
2. **Unloading old:** only one Localsmith loaded. Wait until its memory is back, up to 10 seconds.
3. Start it (below).
4. **Testing:** "Reply with OK", at most 8 tokens. Checks that text comes back and how fast.
5. **Ready:** saves load time, memory and speed.

**What you see:** "Loading Inkling 2 Mini · 6 s · usually 9 s". The usual time is the middle of the last five. There's no percentage, because neither engine gives an honest one. After 2 minutes it offers Cancel.

### Inkling (llama.cpp)

1. While you've chosen no engine, run a copy of the one that comes with the app, only if its files are exactly the ones the core expects *(1 Jan 2027)*. Otherwise run Localsmith's copy of the engine you trusted (`engine/<fingerprint>/` in the data folder), and check its fingerprint. If it changed, refuse and say so. An engine chosen before copies is copied the first time, only if it's still what you trusted.
2. Make a private folder, a random key file, and the socket path. A split model (`-00001-of-0000n`, up to 8 parts) gets links in that folder named as its parts, since llama.cpp finds the rest by name and Hugging Face's cache names the real files by hash. Every part must be there.
3. Start it through the keeper, in its own sandbox. The sandbox may read each part's real file, named exactly, and nothing beside them:

```
llama-server
  --model <file> --alias localsmith
  --host <temporary folder>/e.sock --api-key-file <key>
  --ctx-size 32768 --parallel 1 --batch-size 512
  --n-gpu-layers all --fit off
  --cache-ram 0 --ctx-checkpoints 2
  --cache-type-k q8_0 --cache-type-v q8_0
  --jinja --reasoning-format deepseek --reasoning-budget 2048
  --spec-type draft-dspark --spec-draft-model <draft>
  --offline --no-ui --no-slots --sse-ping-interval 10
  --log-verbosity 1
```

The two helper options are Inkling's. Any other helper gets `--spec-type draft-dflash --spec-draft-n-max 7` *(25 Dec)*.

4. Ask `/health` every 0.2 seconds until it's ready.
5. Remove the key file.

| Setting | Why |
|---|---|
| Socket and key file | No network port; the key isn't visible in the process list |
| `--ctx-size 32768` | Otherwise it may use its million-token default |
| `--fit off` | It can't shrink the context without telling you |
| `--batch-size 512` | Stop is noticed only between blocks: 0.34 s instead of 7.8 s while reading a long prompt, with the same speed ([Stage 0.2](../../stage0/results/speed2/README.md)) |
| `--cache-ram 0` | Default is 8 GB. At 1 GB it kept another chat but didn't reuse it |
| `--cache-type-k/-v q8_0` | 8-bit context memory: 0.74 GB less, same answers |
| `--no-ui --no-slots` | Turns off its web page and monitoring |
| Never used | `--tools`, `--agent`, `--mcp…`, `--connect`, `--slot-save-path`, `--media-path`, `--log-prompts-dir`, any `--hf…` download, `--rpc` (llama.cpp's RPC has an unfixed critical problem; [Stage 0.9](../../stage0/results/deps1/README.md)) |

- Every option above is in this build's own help text. Each is checked again when the engine changes, since names move between versions.
- `--reasoning-format` and the draft settings were confirmed in Stage 0. Keeping thinking between steps matters: without it, Inkling passed 6 of 10 tasks instead of 9 and took half again as long. The draft makes writing 9% faster, with answers as good ([variants1](../../stage0/results/variants1/README.md)).
- The test passes only if `/props` reports the context and model that were asked for.

### Ollama models

1. Check what Ollama already has loaded.
   - Same model, loaded by something else: ask before using it, because a different context size would reload it.
   - A different model: show it and its memory.
2. Send an empty request with `num_ctx: 32768` and `keep_alive: 15m`.
3. Ask `/api/ps` until it's listed. Check its context and that it's fully on the GPU. A partly loaded model is shown as slow.
4. Remember "loaded by Localsmith".

- **Every** later request sends the same `num_ctx`. A different one makes Ollama reload.
- `keep_alive` is a safety net: if Localsmith disappears, Ollama unloads it within 15 minutes.
- Localsmith never uses Ollama's pull, push, create, copy or delete.
- Ollama has no login. If it listens beyond this Mac (its "Expose Ollama to the network" setting), the Settings models page warns, since any device on the network could then use or delete your models. *(Stage 0.9)*

## 6. One reply

1. The context builder makes the prompt (section 8).
2. It's counted. llama.cpp lays out the whole prompt with the model's own template, tools and tool calls included (`/apply-template`), then counts it. If it can't, the parts are counted one by one. Ollama's is estimated, with 10% spare.
3. If prompt + reply doesn't fit, summarising is offered. It's never sent too long.
4. It's sent, and text streams back.
5. The stream is split into **thinking**, **text** and **tool calls**.
6. Tool calls are used only when complete and valid.
7. At the end: tokens read, reused and written; speed; why it stopped.

| Watch for | Limit | Then |
|---|---|---|
| No first word | 3 minutes, or 3× the expected reading time | Offers Stop |
| Silence mid-reply | 60 seconds | Stops the step |
| Thinking | 2,048 tokens or 2 minutes | llama.cpp ends thinking at 2,048 tokens; Ollama has no such limit. Past either, the task stops |
| Reply | 4,096 tokens | Cut. In a tool call, none is made and the model is told to use smaller parts; an answer in words ends the task |
| The same line over and over | 12 times | Stops the step |
| Prompt read is smaller than sent | Any | Stops: something was cut |

**Stop** closes the connection, which ends generating. If the engine is still busy after 1 second, it's ended and reloaded next time.

**How each engine is asked**

| | llama.cpp | Ollama |
|---|---|---|
| Address | `/v1/chat/completions` on the socket | `/api/chat` |
| Stream | Server-sent events | One JSON per line |
| Effort | `chat_template_kwargs.reasoning_effort` | `think` |
| Tools | Standard tool list | Same |
| Reused tokens | Reported | Reported by this version |

Both become the same events inside Localsmith, so the rest of the app doesn't know which engine is running.

## 7. Tool calls that come out wrong

1. Bad JSON, unknown tool, missing field: a one-line error goes back with the right shape.
2. A call written as plain text isn't run. The model is told to use a tool.
3. Five in a row stops the task.

Localsmith doesn't repair calls by guessing.

## 8. The prompt

```
tools → app instructions → effort → project notes → summary → messages → newest
└──────────── stays the same ───────────┘                     └ grows ┘
```

- Reading costs about **1 second per 200 tokens** for Inkling, so reuse matters more than anything.
- The first parts don't change within a chat. Tools are always in the same order.
- **Within a chat, Inkling's thinking is kept**, because removing it changes the text and forces a reread. My earlier test kept it, and later steps read only 4–260 new tokens. It's dropped when summarising or switching model. Stage 0 compares both ways.
- **These make it reread everything**, so the app says so first with the likely time:

| Change | Why | About, at 10k tokens |
|---|---|---|
| Effort (Inkling) | Near the start of its prompt | 50 s |
| Browser on or off | Tools change | 50 s |
| Into or out of Plan mode | Tools change | 50 s |
| Switching model | Nothing to reuse | Depends on the model |
| Summarising | Text changes | Less, as it's shorter |

- Manual ↔ Accept edits doesn't change tools, so it's instant.

## 9. Switching models

1. You choose in the menu. The app asks whether it fits now (section 4); nothing loads until you send.
2. Does the chat fit the new model? If not: summarise first with the current one, or cancel.
3. Unload, load, read the whole chat with progress, and continue.
4. Your messages, replies, tool calls and results are sent. Thinking isn't.
5. A divider is added to the chat.
6. If loading fails, you're told why. The chat keeps the model you picked; pick another yourself.

## 10. Unloading

| When | Details |
|---|---|
| 10 minutes idle | Can't be changed in Settings yet |
| Switching | Before the next one loads |
| You press Unload | If busy, it asks |
| Memory turns red | Offers; never forces during a reply |
| Quitting | Only Localsmith's |
| A deleted chat was loaded | At once |

**llama.cpp:** asked to stop, then forced after 5 seconds. Checked: process gone, memory back within 500 MB, socket removed.

**Ollama:** `keep_alive: 0`, then checked in `/api/ps`. If something else used it meanwhile, its expiry will have moved, so Localsmith asks first.

## 11. Memory card

- Every 2 seconds while visible: macOS memory pressure, free memory, swap, and the engine's use.
- Engine use is its macOS footprint plus the model file it has mapped, or Ollama's own figure. Both are compared with Activity Monitor. *(Stage 0)*
- "Swap growing" means over 200 MB more in a minute.

## 12. When it goes wrong

| Problem | What you see | What Localsmith does |
|---|---|---|
| File missing or changed | "Model file has changed" | Reads it again before using |
| Unknown model type | "This engine can't run it" | Shows the engine's reason |
| Out of memory while loading | "Didn't fit" with numbers | Unloads, offers smaller |
| Engine stops mid-reply | "Interrupted" | Keeps the text so far, offers reload |
| Ollama not running | Greyed out, "Start Ollama" | Nothing |
| Ollama updated | — | Reads abilities again |
| Built-in engine changed | "The model engine that comes with Localsmith was changed, so it isn't run" | Doesn't start it; offers Choose llama-server… |
| Engine updated | "Unsloth updated its engine. Localsmith keeps using the version you trusted." Update… or Not now | Keeps running the trusted copy; Update… asks, then trusts and copies the new folder; Not now isn't asked again for that version |
| Socket already there | — | Uses a new random one |
| Draft fails | "Running without its helper" | Reloads without it once |
| Another program loads a big model | Memory warning | Never closes it |

## 13. Adding an engine later

An engine must provide five things: `load`, `chat` (stream), `count`, `stop`, `unload`. Everything else stays the same. MLX would fit here; it's out of the first version.
