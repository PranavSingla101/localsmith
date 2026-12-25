# Stage 0.5: Ollama's long prompts and Qwen's stop words

**The questions** ([Backend 3](../../docs/backend/3-MODELS.md), findings 6 and 7):
- Does Ollama refuse a too-long prompt, or quietly cut its start?
- Can Localsmith replace Unsloth Qwen3.6-35B-A3B UD-IQ3_S's odd stop words? The model's own list is `<|im_start|>`, `<|im_end|>`, `<think>` and `.Prompt }}<|im_end|>`.

## The test ([limits_test.py](limits_test.py))
One load of Qwen 3.6, with the context at 32,768.
1. **Calibration:** two prompts of random four-digit numbers tell how many tokens a number takes. The numbers are random, so Ollama's cache can't hide what it read.
2. **Too long:** a prompt of about 41,000 tokens is sent the way Localsmith sends it, with `truncate` and `shift` off. It must be refused. The same prompt with `truncate` on is the control: it should be cut. If even that is refused, the check is void.
3. **Over by the reply:** a prompt that leaves room for about 200 tokens, asking for 2,000. With `shift` off, the reply must not run past the context. How it stops is reported.
4. **Stop words:** the model is asked for the line `the tag <think> opens a block`, 3 times with Localsmith's list and 3 times with the file's.
   - With ours, the line must arrive whole every time. If it's cut right at `<think>`, Ollama is adding the file's list to ours rather than replacing it.
   - No reply may show a turn marker.

## Result
[3 Dec](../results/limits1/README.md): refused, never cut, even with truncate on (so the control is void). The reply stopped exactly at the context. Our stop list replaces the model's.

## Checks without a model
[selftest_limits.py](selftest_limits.py): **14 of 14**, with a pretend Ollama. It passes a proper one. It fails one that:
- reads a too-long prompt
- refuses even with truncate on (void)
- lets a reply run past the context
- adds the file's stop words to ours
- shows a turn marker

It also tells "cut by a stop word" apart from "the model didn't write the tag".

Usage: `python3 -B limits_test.py go OUT [--memory-ok]`. Needs your go-ahead.
