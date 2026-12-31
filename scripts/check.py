#!/usr/bin/env python3
"""Everything to check before a commit, side by side, with one line each: `make check`.

Formatting, Clippy, the code's shape, the core's tests, the app's, the scripts' (which scan for
secrets), and that every attack test is among them and passed. Nothing runs twice. Whole output
is kept in build/check/. A test that fails here is run again by the command it prints: alone, a
speed limit missed on a busy Mac passes, and a real fault still fails."""
import re
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'build/check'
CORE = ['--locked', '--manifest-path', 'core/Cargo.toml']
FAILED_RE = re.compile(r'^test (\S+) \.\.\. FAILED|^✘ Test (\w+)\(.*failed after', re.M)


def step(name, cmd):
    """Runs one command and prints how it went. True if it passed."""
    start = time.monotonic()
    r = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True)
    out = r.stdout + r.stderr
    (OUT / f'{name.replace(" ", "-")}.txt').write_text(out)
    counts = [int(n) for n in re.findall(r'(\d+) passed;', out)] or [int(n) for n in re.findall(r'with (\d+) tests', out)]
    said = f', {sum(counts)} tests' if counts else ''
    print(f'{"ok    " if r.returncode == 0 else "FAILED"} {name}{said}, {time.monotonic() - start:.0f} s', flush=True)
    if r.returncode:
        print(explain(name, out), flush=True)
    return r.returncode == 0


def explain(name, out):
    """The tests that failed and how to run them again, or the end of the output."""
    failed = list(dict.fromkeys(a.split('::')[-1] or b for a, b in FAILED_RE.findall(out)))
    if not failed:
        return '\n'.join('    ' + line for line in out.strip().splitlines()[-25:])
    again = f'swift test --package-path app --filter "{"|".join(failed)}"' if name == 'app tests' else \
        f'cargo test {" ".join(CORE)} -- {" ".join(failed)}'
    return '\n'.join([*(f'    {t}' for t in failed), f'    again: {again}'])


def core():
    ok = step('clippy', ['cargo', 'clippy', *CORE, '--all-targets', '--', '-D', 'warnings'])
    return step('core tests', ['cargo', 'test', *CORE]) and ok


def lint():
    swift = ['app/Package.swift', 'app/Sources', 'app/Tests']
    return all([step('rust format', ['cargo', 'fmt', '--manifest-path', 'core/Cargo.toml', '--check']),
                step('swift format', ['swift', 'format', 'lint', '--strict', '--recursive', *swift]),
                step('shape', [sys.executable, 'scripts/shape.py']),
                step('script tests', [sys.executable, '-m', 'unittest', 'scripts/test_scripts.py'])])


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    start = time.monotonic()
    with ThreadPoolExecutor(3) as pool:
        lanes = [pool.submit(core), pool.submit(lint),
                 pool.submit(step, 'app tests', ['swift', 'test', '--package-path', 'app'])]
        ok = all([lane.result() for lane in lanes])
    saved = [OUT / 'core-tests.txt', OUT / 'app-tests.txt']
    ok &= all(p.exists() for p in saved) and step(
        'attack tests', [sys.executable, 'attack-suite/run.py', '--from', *map(str, saved)])
    print(f'{"All passed" if ok else "NOT all passed"} in {time.monotonic() - start:.0f} s')
    return 0 if ok else 1


if __name__ == '__main__':
    sys.exit(main())
