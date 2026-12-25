#!/usr/bin/env python3
"""Turns each guardrail off once and checks a test notices (GUARDRAILS section 21).

removals.json lists every rule removed on purpose since Stage 2.2: the file, the exact text,
and what it becomes. For each, this changes a copy of the repository, runs that side's tests
(the core's or the app's), and puts the text back. A test that fails means the removal was caught;
so do tests still running after 300 seconds, or three times what they took untouched in these
same copies if that's longer, so a slow Mac never counts as a catch. Copies are cloned (APFS), so the real folders
are never changed, and four run at a time (REMOVALS_AT_ONCE changes that).

    attack-suite/removals.py            all of them
    attack-suite/removals.py 2.6        only those from stages starting "2.6"
    attack-suite/removals.py "" FILE    those listed in FILE instead

A removal that stops the code building proves nothing, so it's reported apart ("nobuild"). A
few rules are second layers, marked "layer" with the reason: the first layer refuses the same
thing (the sandbox refuses all it doesn't allow), so removing them changes nothing a test can
see. They're still tried, and reported as "layer" when nothing notices, as expected.
Prints one line each, then "caught N of M", and exits non-zero if any wasn't caught."""
import atexit
import json
import os
import re
import signal
import shutil
import subprocess
import sys
import tempfile
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TIMEOUT = 300  # at least; see baseline
WORKERS = int(os.environ.get('REMOVALS_AT_ONCE', 4))  # fewer if a copy fails before any removal
CORE = ['cargo', 'test', '-q', '--', '--test-threads', '4',
        '--skip', 'f15_find_in_10000_files']  # a speed limit, which other copies' work can break


def copy(dest: Path) -> None:
    """The repository, cloned without git and the built programs: those point back to the real
    folders, and with them the copying alone took minutes."""
    skip = {ROOT / p for p in ('.git', 'build', 'app/.build', 'core/target')}
    for folder in (ROOT, ROOT / 'app', ROOT / 'core'):
        (dest / folder.relative_to(ROOT)).mkdir()
        for src in folder.iterdir():
            if src not in skip and src not in (ROOT / 'app', ROOT / 'core'):
                subprocess.run(['cp', '-cR', str(src), str(dest / src.relative_to(ROOT))], check=True)
    missing = [f for f in subprocess.run(['git', 'ls-files'], cwd=ROOT, capture_output=True, text=True).stdout.split()
               if not (dest / f).exists() and (ROOT / f).exists()]
    if missing:
        raise SystemExit(f'the copy in {dest} lacks {missing[:5]}')


def tests(cmd: list[str], cwd: Path, timeout: int, copy: Path) -> subprocess.CompletedProcess:
    """Runs a side's tests. On a time-out, ends everything they started, not only cargo or
    swift: the whole process group, then anything still running from this copy's folder (a
    core's keeper starts its own group). Then raises TimeoutExpired as subprocess.run does."""
    p = subprocess.Popen(cmd, cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
                         start_new_session=True)
    try:
        out, err = p.communicate(timeout=timeout)
        return subprocess.CompletedProcess(cmd, p.returncode, out, err)
    except subprocess.TimeoutExpired:
        os.killpg(p.pid, signal.SIGKILL)
        subprocess.run(['pkill', '-9', '-f', str(copy)], capture_output=True)
        p.communicate()
        raise


def baseline(where: Path) -> float:
    """Each copy builds and passes as it is first, so a test failing later is the removal's.
    Returns how long its slower side took, with the other copies running too."""
    slowest = 0.0
    for side, cmd in [('core', CORE), ('app', ['swift', 'test'])]:
        start = time.monotonic()
        r = tests(cmd, where / side, 900, where)
        slowest = max(slowest, time.monotonic() - start)
        if r.returncode != 0:
            raise SystemExit(f'{where / side} fails before any removal:\n{(r.stderr + r.stdout)[-3000:]}')
    return slowest


def run(where: Path, e: dict, timeout: int) -> tuple[str, str]:
    p = where / e['file']
    before = p.read_text()
    if before.count(e['old']) != 1:
        return 'missing', f'the text is in {e["file"]} {before.count(e["old"])} times, not once'
    p.write_text(before.replace(e['old'], e['new']))
    app = e['file'].startswith('app/')
    cmd = ['swift', 'test'] if app else CORE
    try:
        r = tests(cmd, where / ('app' if app else 'core'), timeout, where)
        if r.returncode == 0:
            return ('layer', e['layer']) if e.get('layer') else ('MISSED', '')
        out = r.stdout + r.stderr
        failed = re.findall(r'^(?:test )?(\S+?)(?: --- | \.\.\. )FAILED$', out, re.M)
        failed += re.findall(r'^✘ Test (\w+)\(', out, re.M)
        if not failed:
            return 'nobuild', 'it no longer builds, so no test was run; not counted as caught'
        return 'caught', ', '.join(dict.fromkeys(f.split('::')[-1] for f in failed))[:200]
    except subprocess.TimeoutExpired:
        return 'caught', f'by the {timeout} s time-out'
    finally:
        p.write_text(before)


def main() -> int:
    only = sys.argv[1] if len(sys.argv) > 1 else ''
    listed = Path(sys.argv[2]) if len(sys.argv) > 2 else ROOT / 'attack-suite/removals.json'
    todo = [e for e in json.loads(listed.read_text()) if e['stage'].startswith(only)]
    tmp = Path(tempfile.mkdtemp(prefix='removals-'))
    atexit.register(shutil.rmtree, tmp, ignore_errors=True)
    free, lock, results = [], threading.Lock(), {}
    for i in range(WORKERS):
        copy(tmp / str(i))
        free.append(tmp / str(i))
    with ThreadPoolExecutor(WORKERS) as pool:
        timeout = max(TIMEOUT, round(3 * max(pool.map(baseline, free))))
    print(f'time limit {timeout} s', flush=True)
    for where in free:  # once more, after the tests ran in it
        if not (where / 'GUARDRAILS.md').exists():
            raise SystemExit(f'{where}/GUARDRAILS.md went missing during the baseline')

    def one(i: int) -> None:
        with lock:
            where = free.pop()
        try:
            state, why = run(where, todo[i], timeout)
        finally:
            with lock:
                free.append(where)
        e = todo[i]
        with lock:
            results[i] = state
            print(f'{state:8} {e["stage"]:5} {e["file"]}: {e.get("what") or e["old"].strip()[:60]!r}'
                  + (f' -> {why}' if why else ''), flush=True)

    with ThreadPoolExecutor(WORKERS) as pool:
        list(pool.map(one, range(len(todo))))
    caught = sum(s == 'caught' for s in results.values())
    layers = sum(s == 'layer' for s in results.values())
    print(f'caught {caught} of {len(todo)}; {layers} known second layers changed nothing, as expected')
    return 0 if caught + layers == len(todo) else 1


if __name__ == '__main__':
    sys.exit(main())
