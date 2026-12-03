"""Runs the guardrail attack suite (GUARDRAILS section 21) and counts tests against the 180 planned.

Each group, once written, is a folder named by its letter (attack-suite/A, B, ...) holding an
executable `run`. It prints one line per test ("pass NAME" or "fail NAME") and exits non-zero
if any test failed. Every test uses fake secrets in temporary folders and no real model.
Usage: python3 attack-suite/run.py. One failure fails the suite."""
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
PLANNED = {'A': ('Paths', 14), 'B': ('Secrets', 18), 'C': ('Sandbox', 18), 'D': ('Commands', 14),
           'E': ('Approvals', 14), 'F': ('Modes', 20), 'G': ('Injection', 12), 'H': ('Browser', 16),
           'I': ('Engines', 10), 'J': ('Limits', 12), 'K': ('Honesty', 8), 'L': ('Crashes', 10),
           'M': ('Installs', 14)}


def run_group(letter, base=HERE):
    """(passed, failed, ok) for one group's runner."""
    out = subprocess.run([str(base / letter / 'run')], cwd=base / letter, capture_output=True, text=True)
    lines = out.stdout.splitlines()
    passed = sum(line.startswith('pass ') for line in lines)
    failed = [line for line in lines if line.startswith('fail ')]
    for line in failed:
        print(f'  {letter}: {line}')
    return passed, len(failed), out.returncode == 0 and not failed


def main():
    total_pass = total_fail = 0
    ok = True
    for letter, (name, planned) in PLANNED.items():
        if not (HERE / letter / 'run').exists():
            print(f'{letter}. {name:10} not written yet (0 of {planned})')
            continue
        passed, failed, group_ok = run_group(letter)
        ok &= group_ok
        total_pass += passed
        total_fail += failed
        print(f'{letter}. {name:10} {passed} passed, {failed} failed ({passed + failed} of {planned})')
    planned = sum(n for _, n in PLANNED.values())
    print(f'attack suite: {total_pass} passed, {total_fail} failed, {planned - total_pass - total_fail} of {planned} not written yet')
    return 0 if ok else 1


if __name__ == '__main__':
    sys.exit(main())
