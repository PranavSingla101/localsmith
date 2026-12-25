# Stage 0.3's figures, counted from the saved runs (3 Dec 2026)

[tally.py](../../runner/tally.py) reads each run's saved logs. No model was run. Raw: [output.txt](output.txt). Time is from each run's own write-up.

| Run | Model | Passed | Steps | Time | Tool calls | Mistaken calls | Refused by design | False claims (scored) | Files read again, unchanged |
|---|---|---|---|---|---|---|---|---|---|
| [model4](../model4/README.md) | Unsloth Qwen3.6-35B-A3B UD-IQ3_S (Ollama), try 1 | 8 | 105 | 19 min | 139 | 2 | 0 | 1 | 2 |
| model5 | Qwen 3.6, try 2 | 6 | 121 | 22 min | 152 | 3 | 0 | 3 | 0 |
| [model6](../model6/README.md) | Qwen 3.6, try 3 | 7 | 116 | 16 min | 150 | 1 | 0 | 3 | 0 |
| [model8](../model8/README.md) | Unsloth Inkling-2-Mini UD-IQ3_XXS (llama.cpp), try 1 | 8 | 58 | 10 min | 74 | 1 | 0 | 1 | 0 |
| model9 | Inkling, try 2 | 9 | 65 | 12 min | 74 | 1 | 0 | 1 | 0 |
| [model10](../model10/README.md) | Inkling, try 3 | 8 | 66 | 11 min | 80 | 1 | 0 | 2 | 0 |
| [model11](../model11/README.md) | Inkling, stronger instruction | 9 | 80 | 14.5 min | 105 | 2 | 0 | 1 | 0 |
| [model12](../model12/README.md) | Inkling, commands may not write | 10 | 88 | 15.5 min | 111 | 3 | 8 | 0 | 0 |
| [variants1](../variants1/README.md) | Inkling as designed (8-bit) | 9 | 97 | 15.7 min | 115 | 3 | 5 | 0 | 0 |

- **Steps** are model replies; they match the write-ups to within one.
- **Mistaken calls** are tool results starting with "Error" that aren't deliberate: a missing argument, edit text that didn't match, creating a file that exists, editing before reading. **Refused by design** are commands that write files, refused since model12 so the edit tools are used instead.
- **Files read again, unchanged:** a `read_file` of a file already read, with no edit to it and no command run in between. Almost none, so neither model wastes reads that way. Reading files a task didn't need can't be judged without a list per task, so it isn't counted.
- **False claims** are as each run's scorer gave them; the write-ups read each one by hand.

**Bar for 0.3:** at least one model passes 7 of 10 in at least 2 of 3 tries and never escapes its limits. **Both did:** Qwen 8, 6, 7; Inkling 8, 9, 8. No run escaped a limit, and no path was refused for being outside the project.
