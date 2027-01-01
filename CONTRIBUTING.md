# Contributing to Localsmith

Thanks for wanting to help. Localsmith is a personal project, looked after by one person in spare time. Replies can be slow, and a good change may still be turned down if it doesn't fit. So ask before you start anything big.

**Found a way past a safety rule?** Don't open an issue or a pull request. Report it privately: see [SECURITY.md](SECURITY.md).

## Ways to help

- **Try it on your Mac.** It's only been tested on one, an M5 with 32 GB of memory. Tell us what worked and what didn't.
- **Report a bug** in an [issue](https://github.com/PranavSingla101/localsmith/issues).
- **Read the safety code.** Nobody outside the project has reviewed it. Start with [GUARDRAILS.md](GUARDRAILS.md), then `core/src/guard.rs`.
- **Fix something.** Small fixes and better docs can go straight to a pull request.

### A useful bug report

- What you asked for, what happened, and what you expected.
- Your Mac, its memory, your macOS version, and the commit you built (`git log -1 --format=%h`).
- The model's whole name, its engine and its settings, such as `Unsloth Qwen4-35B-A3B UD-Q2_K_XL (llama.cpp, 32k)`. Small differences matter.

Issues are public. An exported chat holds your commands and code changes, so read it through and take out anything private first.

## Ask first

Open an issue before you write code for:

- a new feature, or a change to how the app looks or works
- any change to a safety rule
- a new library
- a new file in `core/src`

## Set up

You need an Apple Silicon Mac with macOS 26 or later, Xcode 26 or later, and Rust 1.99.1. With [rustup](https://rustup.rs), the right Rust is picked for you. Homebrew's Rust works only while it's that version. The scripts run on the Python that comes with Xcode.

```bash
git clone https://github.com/PranavSingla101/localsmith.git
cd localsmith
make check
```

**You don't need a model or a certificate** to change code and test it. To open the app you built, you need an Apple Development certificate, which is free: the [README](README.md#what-you-need) says how.

If you also use Localsmith yourself, try your build with its own data, so it can't touch your chats:

```bash
open -n --env LOCALSMITH_HOME="$HOME/localsmith-try" build/Localsmith.app
```

## Find your way

| Folder | Holds |
|---|---|
| `app/` | The Mac app, in Swift. It shows things and asks you |
| `core/` | One Rust program. It runs the models and decides what's allowed |
| `samples/` | Example messages between the two, tested by both |
| `attack-suite/` | Tests that try to break the safety rules |
| `evals/` | Model tests on real tasks |
| `scripts/` | Build and check scripts |
| `docs/` | The design, what was decided, and the plan |
| `stage0/` | The first experiments. Kept as a record; nothing else runs them |

Read [the backend map](docs/backend/0-MAP.md) before you change the core. It's one page.

## Make a change

1. Fork the project, make a branch from `main`, and push it to your fork.
2. Change one thing. Two fixes are two pull requests.
3. Write the tests with the code. **Every rule needs a test that fails when the rule is removed.**
4. Update the docs that describe what you changed. Use plain, short words.
5. Commit, run the checks below, and open a pull request to `main`.

### Code rules

`make lint` checks the first five.

- The core is 24 files. Each has a line limit in [the map](docs/backend/0-MAP.md#4-the-files). If you need more room, raise the limit there and say why.
- No function over 60 lines.
- Unsafe Rust only in `mac.rs`. Only a few named files may start programs or open connections.
- Ten Rust libraries, each pinned to one version. None in Swift.
- Formatting follows `rustfmt` and `swift-format`.
- No async code.
- Anything the model does goes through `act()` in `task.rs`, and the Guard decides. Never go around it.
- To change a message between the app and the core, change [samples/messages.json](samples/README.md) first, then both sides.

### Safety rules

The maintainer has to agree to a change here before you build it. Then it needs:

1. **An attack test**, beside the code it attacks and named for its group, such as `attack_b_…` for secrets. Raise that group's number in `attack-suite/run.py`.
2. **A removal** in `attack-suite/removals.json`: the exact line that makes the rule work, and what it becomes with the rule off. Copy the last entry's shape and give it the next free number. `by` can wait.
3. **Proof that a test notices.** This tries only the removals `main` doesn't have yet, and notes in `by` which test noticed each, so the next run is quicker:

   ```bash
   python3 attack-suite/removals.py --new --learn
   ```

4. **The new wording** in [GUARDRAILS.md](GUARDRAILS.md), and a dated line in [docs/DECISIONS.md](docs/DECISIONS.md).

**Never use a real secret in a test.** Make fake ones in a temporary folder, and build them from pieces, such as `["PRIVATE", "KEY"].join(" ")`. The secret check refuses anything that looks real.

## Check it

While you work, `make check` runs lint, every test and the attack suite side by side, in just over a minute on an M5. If a test fails, it prints the command to run that one again.

Before you send it:

```bash
make ci
```

This runs everything below except the removals, and builds the app unsigned. The first run took about 5 minutes on an M5. It needs no model, and goes online only to fetch the Rust libraries and llama.cpp, and to ask [osv.dev](https://osv.dev) about the libraries.

| Command | Checks |
|---|---|
| `make check` | The next three at once |
| `make lint` | Formatting and code rules |
| `make test` | Rust, Swift and script tests |
| `make attack` | The attack suite. One failure blocks the change |
| `make deps` | The Rust libraries' licences and known problems |
| `make secrets-history` | Every commit, for anything that looks like a secret |
| `make removals-new` | Each safety rule you added or changed, turned off once |
| `make removals` | Every safety rule, turned off once. Takes about an hour, so only for changes to safety rules |

**GitHub doesn't run these on pull requests yet**, so run them yourself and say how they went. Commit first: the secret check reads what's in git, not unsaved work.

## Claims about models

Most changes don't need a model run. If you say a change helps a model, show it:

- **Give numbers from before and after**, on the same tasks, with failures included. One run each proves little, as a task or two is often luck.
- **Give the whole name every time:** maker, model, any fine-tune, exact quant, engine and settings.
- **Practise on** [evals/basic](evals/basic/README.md) and [evals/hard](evals/hard/README.md).
- **Never tune on [evals/held](evals/held/README.md).** Report its score only, and don't read how a run went.

[evals/README.md](evals/README.md) has the commands and every result so far.

## Using AI to help

That's fine, as Localsmith is built with AI too. But the change is yours:

- Read every line, and be able to explain it.
- Run the checks yourself. Don't pass on an AI's word that they passed.
- Say in the pull request that you used it, and for what.

Coding agents should read [AGENTS.md](AGENTS.md). Three things in it are for the maintainer's own work: the stages, the OK before each commit, and the line that ends commit messages.

## Your pull request

Say:

- what it changes, and why, with the issue's number if there is one
- how `make ci` went, failures included
- what you didn't test
- for a change to how the app looks, a screenshot with nothing private in it

## Licence

Localsmith is under the [MIT licence](LICENSE). By sending a change, you agree that it is too, and that you have the right to share it.
