# Dependencies: licences and known problems (3 Dec 2026)

[The check](../../deps/README.md) pins the nine Rust libraries from [the map](../../../docs/backend/0-MAP.md#5-libraries) in a throwaway Cargo project, lists everything they bring in for this Mac, checks each licence, and asks osv.dev about known problems. Only names and versions were sent. The outside programs and models were checked by hand against their own licences, GitHub's security advisories, osv.dev and the US vulnerability database (NVD). Raw list: [output.txt](output.txt).

## Rust libraries

- The nine pinned versions resolve and **build together** (`cargo check`). They bring in **51 libraries** for this Mac (60 in the lock file, counting other systems).
- **Licences: all permissive**, all fine for an MIT app. Most are MIT or Apache-2.0. The exceptions the map's note didn't mention:
  - `foldhash`: Zlib
  - `unicode-ident`: also needs Unicode-3.0, used only while building
  - `similar`: Apache-2.0 only, so its licence text must ship with the app
  - `rusqlite` and `libsqlite3-sys`: MIT only
- **Known problems: none** for any of the 60 on osv.dev, and none is withdrawn (yanked). `sha2` has a newer patch release (0.11.3).
- **SQLite 3.54.1** (inside `rusqlite`): NVD lists two entries, and **neither applies**. CVE-2022-31631 is a PHP bug. CVE-2026-119586 is in SQLite's command-line shell (`.recover`), which isn't part of the library.

## Programs and models

| Part | Version here | Licence | Known problems |
|---|---|---|---|
| llama.cpp (`llama-server`, built by Unsloth) | build 12588 | MIT | Every advisory with a fix was fixed by b8146 or earlier. One critical one has no fix (GHSA-j8rj-fmpv-wcxw): it's in llama.cpp's separate **RPC server**, which Localsmith never starts |
| Ollama | 0.40.19 (it updated itself from 0.40.18 this week) | MIT | osv.dev lists 9, all marked "every version" because no fix was recorded. GitHub's own advisories limit the serious ones to old versions (≤ 0.13.5 and ≤ 0.20.2). The rest are crashes from bad input. **Ollama has no login by design** |
| BrowserOS neo | app 0.51.2.3, MCP 0.0.104 | AGPL-3.0 | None published. Localsmith only talks to it over MCP and doesn't ship it, so AGPL doesn't reach Localsmith's code |
| Unsloth Inkling-2-Mini UD-IQ3_XXS (llama.cpp) (and its draft) | Unsloth GGUF | Apache-2.0 (Thinking Machines) | — |
| Qwen 3.6 35B-A3B | Ollama copy | Apache-2.0 (Qwen) | — |

## Found on this Mac

**Ollama listens on every network address** (`*:11434`), like neo (`*:9010`, [browser1](../browser1/README.md)). With no login, any device on the same network can use, pull or delete your models. Ollama's setting "Expose Ollama to the network" is the likely cause. Neither showed up on its own in testing, since the sandbox blocks `localhost` for commands.

## Verdict

**Go.** Every licence allows an MIT app, and no known problem affects how Localsmith uses these. Two changes, approved 3 Dec and now in the design (3-MODELS, ARCHITECTURE section 16, the runner):
1. Add `--rpc` to the engine's never-used flags, so the one unfixed llama.cpp problem can't be reached even by mistake.
2. The Settings models page checks whether Ollama listens beyond this Mac, and warns, as the browser switch now does for neo.

Done without asking, as a correction: the map's licence note now names Zlib and Unicode-3.0, and says `similar`'s Apache-2.0 text ships with the app.
