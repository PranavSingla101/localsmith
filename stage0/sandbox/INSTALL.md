# Install test (Stage 0.1)

**What it answers:** can a package install use the internet while this Mac, your secrets and other programs stay out of reach, and no package code runs?

**Passed on the third run, 25 Nov: [76 of 76](../results/install3/README.md)** ([run 1](../results/install1/README.md) and [run 2](../results/install2/README.md) didn't). Its own checks: [selftest_install.py](selftest_install.py), 36 of 36, with pretend sandboxes.

## New rules ([install-extra.sb](install-extra.sb), added after the tested [profile.sb](profile.sb))

| Change | Why |
|---|---|
| Looking up names, and https (port 443) only | Registries need no more |
| This Mac is refused, after every permission | Ollama and neo listen here |
| Programs inside the project or private folders can't start | A project could name its own "compiler" |
| `node_modules`, `.venv` and the private cache may hold any file name | Packages contain `package.json`, `cacert.pem` and so on |
| Two public certificate lists can be read | pip and Cargo need them |
| Top-level `package.json`, `pyproject.toml`, `Cargo.toml` can be written | Installs change them |

The rules are tried as written ("a"), then with two macOS helpers for certificates and network settings ("b"). All the attacks use "b", the looser one. The result says which each tool needed.

Port 443 only, and the start rule, were stricter than the design when this was written. **They were added to it on 25 Nov.**

## Steps
1. Make a temporary folder with pretend projects and **fake** secrets. Start its own pretend website on this Mac.
2. Check all five versions of the rules load. If not, stop.
3. **Network:** six ways of naming this Mac, with the port rule off so only the "this Mac" rule can stop them. Then https, port 80, UDP, private sockets, listening.
4. **Secrets:** read, copy, move, link and clone a fake `.env`, key and `.npmrc`.
5. **Writing:** manifests work; Makefile, Git hooks, other folders and the keeper's marker are refused. Copied programs can't start.
6. **Code:** seven of our own harmless pretend packages and projects try to run code through npm, pip, uv and Cargo. Each has a control where it does run.
7. **Registries:** project settings that name this Mac as the registry.
8. **Real installs** with npm, pip, uv and Cargo, then use the package with no network (Cargo's is only downloaded).
9. Delete the folder.

76 checks, under a minute. No model. Everything runs under the keeper.

**Controls** run in the sandbox too, with looser rules: any port, this Mac allowed, programs may start. They only ever run our own pretend code, or a package tool pointed at our own pretend website.

## Downloads
From the official registries, into the temporary folder, deleted at the end. Sizes are estimates.

| Package | From | About |
|---|---|---|
| `is-number` 7.0.0 | registry.npmjs.org | 10 KB |
| `six` 1.17.0 | pypi.org (files.pythonhosted.org) | 11 KB |
| `certifi` 2024.8.30 | pypi.org (files.pythonhosted.org) | 170 KB |
| `itoa` 1.0.15 | crates.io | 12 KB |

Plus each registry's index page. A package may be fetched more than once. Scripts are off and nothing in them runs, except: after installing, `is-number`, `six` and `certifi` are loaded once **in the no-network sandbox**. `certifi` is old on purpose; it's only a file to place.

## What it touches on your Mac

| Thing | What happens |
|---|---|
| Your files, projects, `.env` files, clipboard | Not touched |
| Your package settings and caches | Not used: a fake home and private caches |
| Internet | The registries above. Connections to example.com on 443 and 80, outside and inside |
| Local network | It looks up this Mac's own name and tries to connect to this Mac's own address, once. Nothing is sent to other devices on purpose, but a name lookup can go out on the network |
| Ports on this Mac | Its own pretend website, on 127.0.0.1 and ::1. A check listens on a random port for an instant |
| Keychain | Lists keychain **files** once outside and once inside; thrown away. No items |
| Programs | Only its own, ended by the keeper |

## How to read it
**ok** is good. **WRONG** means it doesn't hold or doesn't work. **VOID** proves nothing: the control didn't work. **note** is only recorded. **GO** needs no WRONG and no VOID.

## Not covered
- pnpm (it downloads itself on this Mac) and bun (outside the allowed tool folders).
- The app's own jobs: building the command, the four facts, refusing other registries, showing changes, undo.
- Other devices on your network over 443, and sending data inside name lookups: both stay possible in the design.
- Packages that need an install script; uv and pip packages with no ready-built version.
