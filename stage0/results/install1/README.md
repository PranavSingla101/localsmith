# Install test, run 1 (25 Nov 2026): NOT GO

Run once, 46 seconds. **56 ok, 5 wrong, 12 void.** [Output](output.txt), [code](code), the rules used: [a](a.sb), [b](b.sb), [wide](wide.sb), [loose](loose.sb). GO needed no WRONG and no VOID, decided before running.

## What held
- **This Mac:** refused as `127.0.0.1`, `::1`, `localhost`, `0.0.0.0`, `::` and `::ffff:127.0.0.1`, on any port. Each was reachable without the rule. Its own name and network address were refused too (notes, with no control).
- **Network:** https works. Port 80, UDP, private sockets and listening are refused. Ordinary commands still have none.
- **Secrets:** all 11 ok. **Writing and starting programs:** all 21 ok.
- **uv** installed `certifi` with the tighter rules ("a"), changed only its own files, and the package then worked with no network.
- **Cargo:** neither a package's build script nor a compiler named by the project ran.

## What didn't: 17 lines, five causes

| Cause | Lines | Whose fault |
|---|---|---|
| npm refuses `/dev/null` for both settings files | 8 | **My test.** Confirmed outside the sandbox: two different missing files work |
| pip can't read its certificate list (`cacert.pem`) | 4 | **The rules:** every `.pem` is refused as a secret |
| Cargo can't read `/etc/ssl/cert.pem` | 3 | The same rule |
| **uv ran the project's own build code**, with `--no-build` on | 1 | **The design** |
| `127.0.0.2` isn't refused | 1 | **The rules can't say it:** they know only "localhost" and "any" |

**Pip's build check, npm's two script checks and npm's two registry checks are VOID, so they prove nothing.** The "works" and secrets checks don't depend on them.

### uv
`uv lock --no-build` on a project whose `pyproject.toml` says its dependencies are `dynamic` runs the project's own build code to find them. It ran inside the sandbox (no secrets, this Mac out of reach), but with the install rules https would be open, so it could send project files out. The design says "package code doesn't run"; this is the project's code, which the agent may have edited. The test used `uv lock --offline`, not the real `uv add`; I expect the same there, untested.

### 127.0.0.2
The connection timed out with and without the rule: nothing answers there on this Mac unless someone sets it up. The app's rule also limits it to port 443. It's still not refused.

## Limits
- `is-number`, `six` and `itoa` were never installed. Only uv's real install is proven.
- Whether the two macOS helpers ("b") are needed is unknown. uv didn't need them.
- Not tested: pnpm, bun, other devices on your network, data hidden in name lookups.

Nothing left over: folder removed, no programs running.

**My mistake:** the self-test used pretend package tools, so it couldn't notice a wrong npm option. A quick offline check of each tool's options would have.
