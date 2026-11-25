# Qwen 3.6 on all ten tasks (24 Nov 2026, 14:39): did not start

Another project's eval was running, with the same model loaded (context 16,384). The run checks for that first, so it stopped before loading or running anything, and left that model alone.

**Done before it:** `python3` in the sandbox is now Homebrew's, and all ten tasks score properly in the sandbox with our own answers (each reference passes; doing nothing fails).
