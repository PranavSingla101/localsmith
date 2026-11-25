# Engine sandbox probe, run 1 (24 Nov 2026): held, 21 of 21

A small Python program of ours ran in the engine's rules ([engine.sb](engine.sb)), plus only what Python needs to start. No model. [Output](output.txt).

- **Allowed and worked:** read its model, write in its folder, listen on its own socket.
- **Refused:** your home folder, projects and other models; files outside; changing its model; replacing the keeper's marker; moving its folder; other sockets, ports, the internet, name lookup, UDP, Ollama; other programs and splitting itself; another program's environment.

## Read with care
- **No comparison outside the sandbox.** Most refusals are macOS's "Operation not permitted". Two don't say why: name lookup, and the environment question.
- Not tried: Keychain, clipboard, screenshots, starting services, other macOS services, attacking through the GPU.
- It's our program in the rules, not `llama-server` itself.
