# Install test, run 2 (25 Nov 2026): NOT GO, only pip left

Run once, 42 seconds. **72 ok, 1 wrong, 3 void.** [Output](output.txt), [code](code), rules: [a](a.sb), [b](b.sb), [wide](wide.sb), [loose](loose.sb). Four fixes since [run 1](../install1/README.md).

## What held
- **npm, uv and Cargo installed** their packages with the tighter rules ("a", without the two macOS helpers), and changed only their own files. npm's and uv's packages then worked with no network. Cargo's was only downloaded.
- **This Mac, network, secrets, writing, starting programs:** every check ok.
- **Code:** npm scripts (package and project), uv packages that must be built, Cargo build scripts and a project-named compiler didn't run. Each control ran.
- **Registries:** no request reached this Mac through a lock file, `.npmrc`, `uv.toml` or Cargo settings. Each control did.

## What didn't: pip, 4 lines, one cause
pip still can't read its certificate list. Its `cacert.pem` is a link to a link, ending at `/opt/homebrew/etc/ca-certificates/cert.pem`. I allowed the first name; macOS checks the last.

**My mistake:** my check after run 1 printed that path and I misread it. Worse, my new "any other .pem is still refused" check used **that very file**, so it passed by refusing the one pip needs.

## Not certain
- **uv and `dynamic`:** in run 1, `uv lock --offline --no-build` ran the project's code. Here the real `uv add` didn't, with `dynamic` or with a neighbouring project that has it. These are notes, and **the test didn't record whether uv got far enough to try**. It may have failed early. So the app's refusal stays.
- For the same reason, "a fixed project's own build code" is weaker than it looks: its control ran, but the install's own result wasn't recorded.
- `127.0.0.2` isn't refused (a note, as you agreed). Nothing answered.

## Limits
Not tested: pnpm, bun, other devices on your network, data hidden in name lookups. Nothing left over.
