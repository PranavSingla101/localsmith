# Ollama's long prompts and Qwen's stop words (3 Dec 2026): what Localsmith needs holds; control void

[The test](../../ollama/README.md), on Unsloth Qwen3.6-35B-A3B UD-IQ3_S in Ollama 0.40.18, with the context at 32,768. It ran under the memory rule at your OK. Raw files: [output.txt](output.txt), [results.json](results.json), [memory.csv](memory.csv).

| Check | Result |
|---|---|
| Too long, about 41,000 tokens, truncate and shift off | **Refused in 0.1 s:** "request (40960 tokens) exceeds the available context size (32768 tokens)" |
| The same prompt with truncate and shift on (the control) | **Refused too**, the same way |
| Prompt that leaves about 200 tokens, asked for 2,000 | Read 32,579, wrote 189: **exactly 32,768**, then stopped ("length"). No shifting |
| `the tag <think> opens a block` with Localsmith's stop list | **Whole, 3 of 3** |
| The same with the model's own list | **Cut right at `<think>`, 3 of 3**: "the tag " |
| A turn marker in any reply | none |

**The test calls itself void,** because the control was meant to show cutting and couldn't: this Ollama refuses an over-long chat prompt whether `truncate` is on or off. For Localsmith that's the safe outcome. A too-long prompt is never quietly cut, and the refusal comes before any reading, in 0.1 s. What can't be shown is whether `truncate: false` itself matters. It's still sent, in case a later Ollama changes.

## What this means
- **Finding 6 (Ollama can cut a long prompt):** not in 0.40.18, in chat. It refuses, and its message gives the exact token count.
- **Finding 7 (odd stop words):** real, and fixed by sending our own list. **Ollama replaces the model's list; it doesn't add to it.** With the model's own list, any reply that mentions `<think>`, such as code or docs about the tag, would be cut off.
- **A reply cut by the context end looks like one cut by the reply limit:** both say "length". The app can tell them apart because prompt read + written equals the context. Its "Reply: cut; the model is told" rule should name which one.

## Memory
- Swap didn't grow, and pressure peaked at the warning level.
- The run took 81 s.
- Afterwards nothing was left loaded, and macOS could free 20.3 GB.
