#!/usr/bin/env python3
"""Runs the guardrail attack suite (GUARDRAILS section 21): one line per group, then the total.

The tests live beside the code they attack, named by their group's letter: `attack_a_*` in the
core, `attackA*` in the app. Every one uses fake secrets in temporary folders and no real model.
One failure fails the suite, and so does a count that isn't the one below: a test that was
renamed or lost can't go unnoticed. Adding one? Raise its group's number.

    attack-suite/run.py                      runs them
    attack-suite/run.py --from CORE APP      counts them in saved output of all the tests
                                             (`make check`), so they don't run twice"""
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
GROUPS = {'A': ('Paths', 19), 'B': ('Secrets', 38), 'C': ('Sandbox', 18), 'D': ('Commands', 16),
          'E': ('Approvals', 18), 'F': ('Modes', 24), 'G': ('Injection', 16), 'H': ('Browser', 60),
          'I': ('Engines', 10), 'J': ('Limits', 13), 'K': ('Honesty', 15), 'L': ('Crashes', 10),
          'M': ('Installs', 20)}
CORE_RE = re.compile(r'^test (?:\S+::)?attack_([a-z])_(\S+) \.\.\. (ok|FAILED)', re.M)
APP_RE = re.compile(r'^[✔✘] Test attack([A-Z])(\w*)\([^)]*\)(?: with \d+ test cases?)? (passed|failed)', re.M)


def results(core, app):
    """{letter: [(test, passed)]} from the core's and the app's test output."""
    out = {letter: [] for letter in GROUPS}
    for letter, name, end in CORE_RE.findall(core) + APP_RE.findall(app):
        out.setdefault(letter.upper(), []).append((name, end in ('ok', 'passed')))
    return out


def report(found):
    """Prints each group and the total. True if every test is there and passed."""
    ok, total = True, 0
    for letter, tests in found.items():
        name, want = GROUPS.get(letter, ('Unknown', 0))
        failed = [t for t, passed in tests if not passed]
        total += len(tests) - len(failed)
        ok &= not failed and len(tests) == want
        print(f'{letter}. {name:10} {len(tests) - len(failed)} passed, {len(failed)} failed'
              + ('' if len(tests) == want else f' — found {len(tests)}, not {want}'))
        for t in failed:
            print(f'   failed: {t}')
    print(f'attack suite: {total} passed' + ('' if ok else ', NOT all of them'))
    return ok


def main(args):
    if args[:1] == ['--from']:
        core, app = (Path(p).read_text() for p in args[1:3])
        return 0 if report(results(core, app)) else 1
    runs = [subprocess.run(cmd, cwd=ROOT / side, capture_output=True, text=True) for side, cmd in (
        ('core', ['cargo', 'test', '--locked', '--', 'attack_']), ('app', ['swift', 'test', '--filter', 'attack']))]
    core, app = (r.stdout + r.stderr for r in runs)
    ok = report(results(core, app)) and all(r.returncode == 0 for r in runs)
    if not ok:
        print((core + app)[-3000:], file=sys.stderr)
    return 0 if ok else 1


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
