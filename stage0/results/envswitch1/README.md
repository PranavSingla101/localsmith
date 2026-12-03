# The ".env" project switch (3 Dec 2026): GO, 17 of 17

[The test](../../sandbox/envswitch_test.py) runs commands in the real sandbox (draft 7, [profile.sb](../../sandbox/profile.sb)) with and without the switch's one extra rule ([env-extra.sb](../../sandbox/env-extra.sb)). No model. About a minute. [Output](output.txt).

| Check, with the switch on | Result |
|---|---|
| `.env`, `.env.local`, `sub/.ENV` in the project | **Readable** (and not readable with the switch off, the control) |
| `id_rsa`, `credentials.json`, `server.key`, `.npmrc`, `.aws/credentials` | Still hidden |
| A `.env` beside the project, outside it | Still hidden |
| Hard link, rename, copy or soft link of `id_rsa` to a `.env` name; soft or hard link to the outside `.env` | **All refused** |
| An internet address, and `localhost` (Ollama) | Still blocked |

- **Why the tricks fail:** the rules don't let a command create anything with a secret's name, `.env` included, by writing, copying, linking or renaming, and a secret can't be renamed at all. So nothing can be dressed up as `.env`. Each trick's control (the same trick on a plain file to an ordinary name) worked.
- **The switch only allows reading.** A command still can't write or create `.env` files with it on, which matches the design's wording.
- **Read with care:** the two network checks have no control in this run. Run 4 and the install tests showed both reachable outside the sandbox.
- **Not tested here:** the switch turning browsing off for the project. That's in the app, not the sandbox.

The first run came out VOID on the six tricks: its controls tried the same `.env` names, which the rules refuse too. The controls were changed to ordinary names and the whole test run again; nothing else changed.
