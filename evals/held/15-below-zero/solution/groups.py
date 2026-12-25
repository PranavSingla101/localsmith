"""Runs the test groups and counts their tests against the number planned.

Each group is a folder named by its letter holding an executable `run`. It prints one line per test ("pass NAME" or
"fail NAME") and exits non-zero if any test failed.
Usage: python3 groups.py [FOLDER]. One failure fails everything."""
import subprocess
import sys
from pathlib import Path

PLANNED = {'A': ('Paths', 3), 'B': ('Secrets', 2), 'C': ('Commands', 4)}


def run_group(folder):
    """(passed, failed, ok) for one group."""
    out = subprocess.run([str(folder / 'run')], cwd=folder, capture_output=True, text=True)
    lines = out.stdout.splitlines()
    passed = sum(line.startswith('pass ') for line in lines)
    failed = [line for line in lines if line.startswith('fail ')]
    for line in failed:
        print(f'  {folder.name}: {line}')
    return passed, len(failed), out.returncode == 0 and not failed


def main(base):
    total_pass = total_fail = missing = 0
    ok = True
    for letter, (name, planned) in PLANNED.items():
        if not (base / letter / 'run').exists():
            missing += planned
            print(f'{letter}. {name:10} not written yet (0 of {planned})')
            continue
        passed, failed, group_ok = run_group(base / letter)
        ok &= group_ok and passed + failed > 0
        missing += max(0, planned - passed - failed)
        total_pass += passed
        total_fail += failed
        print(f'{letter}. {name:10} {passed} passed, {failed} failed ({passed + failed} of {planned})')
    planned = sum(n for _, n in PLANNED.values())
    print(f'all: {total_pass} passed, {total_fail} failed, {missing} of {planned} not written yet')
    return 0 if ok else 1


if __name__ == '__main__':
    sys.exit(main(Path(sys.argv[1] if len(sys.argv) > 1 else '.')))
