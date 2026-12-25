shown() in src/lib.rs turns a model's file name, or its Ollama tag, into a clean name and a build. Today it gives

    "Qwen4-35B-A3B-UD-Q2_K_XL"  ->  ("", "Qwen4 35B A3B UD ...") style nonsense

Make it follow these rules. The parts of a name are split by "-", ":" or a space; empty parts and "latest" are left out.

- A size is digits and dots, then one b or B: "35B", "1.5b". It goes in the name, in capitals.
- Left out: active sizes (an a or A, then a size: "A3B"), and the words it, instruct and gguf in any letter case.
- Shrinking words go in the build, in capitals, joined by "-": ones that start with q or iq and a digit ("Q4_K_M", "iq2_xxs"), the
  words ud, f16, bf16 and fp16, and any word with a capital letter and no small ones ("GSQ"). A name's first part is never one.
- Any other word goes in the name with its first letter as a capital. If it starts with three letters or more and a digit comes straight after them, a space goes between: "qwen3.6"
  is "Qwen 3.6", but "r1" is "R1" and "Mini" stays.

So "Qwen4-35B-A3B-UD-Q2_K_XL" gives ("Qwen 4 35B", "UD-Q2_K_XL"), and "gemma4:12b" gives ("Gemma 4 12B", "").
Names can hold any letters, and it must never panic. Add tests.
