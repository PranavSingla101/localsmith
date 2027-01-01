# Localsmith

**A Mac app that runs a coding agent on your own local models.** It reads your project, edits files, runs commands and tests, and shows you what it did. No cloud model is ever used: your code and chats stay on your Mac unless you approve something that goes online.

> **Early software.** This is a personal project in daily testing. It has a large set of safety tests, but nobody outside the project has reviewed its security. Use it on projects that are in git.

![A finished task: the agent fixed two bugs in a small café project and the tests pass, with the changed file open beside the chat](docs/images/chat.png)

*A real task on a made-up project, done by a model running on the Mac.*

## What it does

- **Works on your code:** reads, searches and edits files, runs commands, and can check its own edits with your project's tests.
- **Asks first:** you see the exact command or diff before you allow it. There's no "skip all approvals" mode.
- **Three modes:** Manual asks before each change. Plan only reads. Accept edits changes ordinary files without asking, and still asks before commands.
- **Undo:** takes files back to how they were before a message. Copies are kept for one day. It can't undo what a command did.
- **Honest results:** the line under each task comes from what the app recorded, not from what the model says it did.
- **Mission Control:** shows what needs you, and where you left off in each project.
- **Files and Tasks panels:** coloured code, what changed, and the model's checklist beside the chat.
- **Package installs:** you see each package's age, licence and known problems before you press Run.
- **Browsing, if you want it:** through [BrowserOS neo](https://www.browseros.com), off until you turn it on for a chat.

![Mission Control: one task is waiting for you, and each project shows its next step and test result](docs/images/mission-control.png)

*Mission Control: what needs you, what's running, and what's next in each project.*

## How it stays safe

The model never touches your files, commands or the internet directly. It asks, and a separate program written in Rust decides.

![An approval card showing the exact line the agent wants to change, with Deny and Allow buttons](docs/images/approve.png)

*In Manual mode, nothing changes until you've seen it and pressed Allow.*

- Commands run in a macOS sandbox with **no network**.
- Known kinds of secret files, such as `.env` and SSH keys, are hidden from commands. The model can only read one if you allow it.
- Text in files, web pages and command output can never give permission.
- If a safety check can't run, the action doesn't happen.

An attack suite of 278 tests tries to break these rules. A second check removes the rules one at a time, to see whether a test notices.

**What it can't protect you from:** code the agent wrote that you later run yourself, an action you approved, or malware already on your Mac. Read the diff before you run anything. The full list of rules and limits is in [GUARDRAILS.md](GUARDRAILS.md).

## What you need

- A Mac with Apple Silicon and **macOS 26 or later**. It's only been tested on one Mac, an M5 with 32 GB of memory.
- At least one local model that can use tools, through either:
  - [Ollama](https://ollama.com), or
  - [llama.cpp](https://github.com/ggml-org/llama.cpp), which comes with the app, with GGUF models in your Hugging Face cache.
- To build it: Xcode 26 or later, and Rust 1.99.1.
- An **Apple Development certificate**. A free Apple account is enough: in Xcode's settings, add your account, then choose Manage Certificates and add one.

There's no ready-made download yet, so you build it yourself. The first build downloads llama.cpp (18 MB) from its GitHub releases and checks it.

## Build and open it

```bash
git clone https://github.com/PranavSingla101/localsmith.git
cd localsmith
make build
open build/Localsmith.app
```

Then:

1. **Download a model** from [Hugging Face](https://huggingface.co/models?library=gguf) (a GGUF file) or [Ollama](https://ollama.com/library), unless you have one. The one we've tested most is [Unsloth Qwen4-35B-A3B UD-Q2_K_XL](https://huggingface.co/unsloth/Qwen4-35B-A3B-GGUF). It's a 28 GB download and uses about 17 GB of memory, so it needs a Mac with 32 GB:

   ```bash
   brew install hf
   hf download unsloth/Qwen4-35B-A3B-GGUF --include "UD-Q2_K_XL/*"
   ```

2. Click New, pick a project folder, and **choose the model** in the menu under the message box. Hugging Face models run on the engine that comes with the app, and Ollama's run while Ollama is open. To use your own `llama-server`, choose it in Settings, Models.
3. Say what you want done.

## Good to know

- **Local models make mistakes.** On our 10 small coding tasks, three runs each, Unsloth Qwen4-35B-A3B UD-Q2_K_XL (llama.cpp, 32k, low effort) got 8, 8 and 10 right with today's settings, Unsloth Qwen3.6-35B-A3B UD-IQ3_S (Ollama) got 4, 8 and 8, and Qwen3-Coder-30B Q4_K_M (Ollama, 32k) got 2, 1 and 2. They sometimes say a job is done when it isn't, so check their work. On 20 harder tasks we never tune on, the first got 14 right, and wrongly said "done" on 5 ([all results](evals/README.md)).
- Commands have no network, so tests that open a local server fail. Swift and Xcode builds may fail too.
- The browser part can go online, and so can package installs: the app asks the package registries and [osv.dev](https://osv.dev) about a package. Both wait for your click.

## For developers

The app is Swift (`app/`) and the core is one Rust program (`core/`). They talk over a private pipe.

| Command | Does |
|---|---|
| `make build` | Builds and signs the app |
| `make check` | Everything below, side by side, in about a minute |
| `make test` | Rust, Swift and script tests |
| `make lint` | Formatting and code rules |
| `make attack` | The attack suite |

None of these needs a model. **Want to help?** Start with [CONTRIBUTING.md](CONTRIBUTING.md). [AGENTS.md](AGENTS.md) has the working rules for coding agents.

| Read | For |
|---|---|
| [GUARDRAILS.md](GUARDRAILS.md) | Every safety rule, and its limits |
| [FEATURES.md](docs/FEATURES.md) | Every feature, and how it works |
| [ARCHITECTURE.md](docs/ARCHITECTURE.md) | How it's built |
| [docs/DECISIONS.md](docs/DECISIONS.md) | What was decided, and why |
| [PLAN.md](docs/PLAN.md) and [docs/PROGRESS.md](docs/PROGRESS.md) | What's done and what's next |

## Security problems

Please report them privately: see [SECURITY.md](SECURITY.md).

## Licence

[MIT](LICENSE). Other people's work in it is listed in [CREDITS.md](CREDITS.md).
