#!/usr/bin/env python3
"""Runs the guardrail attack suite (GUARDRAILS section 21): one line per group, then the total.

The tests live beside the code they attack, named by their group's letter: `attack_a_*` in the
core, `attackA*` in the app. Every one uses fake secrets in temporary folders and no real model.
One failure fails the suite, and so does a count that isn't the one below: a test that was
renamed or lost can't go unnoticed. Adding one? Raise its group's number.

    attack-suite/run.py                      runs them
    attack-suite/run.py --from CORE APP      counts them in the core tests' saved output and
                                             the app's results file (`make check`), so they
                                             don't run twice"""
import re
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
GROUPS = {'A': ('Paths', 19), 'B': ('Secrets', 38), 'C': ('Sandbox', 18), 'D': ('Commands', 16),
          'E': ('Approvals', 18), 'F': ('Modes', 24), 'G': ('Injection', 16), 'H': ('Browser', 60),
          'I': ('Engines', 11), 'J': ('Limits', 13), 'K': ('Honesty', 15), 'L': ('Crashes', 10),
          'M': ('Installs', 20)}
CORE_RE = re.compile(r'^test (?:\S+::)?attack_([a-z])_(\S+) \.\.\. (ok|FAILED)', re.M)
APP_RE = re.compile(r'attack([A-Z])(\w*)')


def app_results(folder):
    """What `swift test` is told, to save its results in `folder`, and the file it then writes.
    One from an earlier run is removed, so it's never counted."""
    saved = folder / 'app-tests-swift-testing.xml'  # Swift adds the end of the name itself
    saved.unlink(missing_ok=True)
    return ['--xunit-output', str(folder / 'app-tests.xml')], saved


def app_tests(saved):
    """[(test, passed)] from that file, without tests that were skipped; none if there's no file.
    Swift's printed lines aren't counted: on a busy Mac some can be lost (31 Dec)."""
    cases = ET.parse(saved).iter('testcase') if saved.exists() else []
    return [(c.get('name').split('(')[0], c.find('failure') is None) for c in cases if c.find('skipped') is None]


def results(core, app):
    """{letter: [(test, passed)]} from the core tests' output and the app's tests."""
    out = {letter: [] for letter in GROUPS}
    found = [(letter, name, end == 'ok') for letter, name, end in CORE_RE.findall(core)]
    found += [(*m.groups(), passed) for name, passed in app if (m := APP_RE.fullmatch(name))]
    for letter, name, passed in found:
        out.setdefault(letter.upper(), []).append((name, passed))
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
        return 0 if report(results(Path(args[1]).read_text(), app_tests(Path(args[2])))) else 1
    with tempfile.TemporaryDirectory() as folder:
        save, saved = app_results(Path(folder))
        runs = [subprocess.run(cmd, cwd=ROOT / side, capture_output=True, text=True) for side, cmd in (
            ('core', ['cargo', 'test', '--locked', '--', 'attack_']),
            ('app', ['swift', 'test', '--filter', 'attack', *save]))]
        core, app = (r.stdout + r.stderr for r in runs)
        ok = report(results(core, app_tests(saved))) and all(r.returncode == 0 for r in runs)
    if not ok:
        print((core + app)[-3000:], file=sys.stderr)
    return 0 if ok else 1


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
