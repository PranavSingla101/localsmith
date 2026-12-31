#!/usr/bin/env python3
"""Turns each guardrail off once and checks a test notices (GUARDRAILS section 21).

removals.json lists every rule removed on purpose (those before Stage 2.2 are marked 7.27): the
file, the exact text, and what it becomes. For each, this changes a copy of the repository, runs that side's tests
(the core's or the app's), and puts the text back. A test that fails means the removal was caught;
so do tests still running after 300 seconds, or three times what they took untouched in these
same copies if that's longer, so a slow Mac never counts as a catch. Copies are cloned (APFS), so the real folders
are never changed, and four run at a time (REMOVALS_AT_ONCE changes that).

    attack-suite/removals.py            all of them
    attack-suite/removals.py --new      only those `main` doesn't have yet (`make removals-new`)
    attack-suite/removals.py 2.6        only those from stages starting "2.6"
    attack-suite/removals.py "" FILE    those listed in FILE instead

A removal that stops the code building proves nothing, so it's reported apart ("nobuild"). A
few rules are second layers, marked "layer" with the reason: the first layer refuses the same
thing (the sandbox refuses all it doesn't allow), so removing them changes nothing a test can
see. They're still tried, and reported as "layer" when nothing notices, as expected.
The test named by an entry's "by" is run first, alone: if it fails, the removal is caught and the
other thousand needn't run. If it passes, or there's none, the whole side runs as before. With
`--learn` the names found are saved in removals.json, so the next run is quicker.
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


def baseline(where: Path, todo: list[dict]) -> float:
    """Each copy builds and passes as it is first, so a test failing later is the removal's.
    Only the sides being tried, and only the named tests if every entry names one.
    Returns how long its slower side took, with the other copies running too."""
    slowest = 0.0
    for side in ('core', 'app'):
        mine = [e for e in todo if e['file'].startswith('app/') == (side == 'app')]
        if not mine:
            continue
        named = sorted({e['by'] for e in mine if e.get('by')}) if all(e.get('by') for e in mine) else []
        if side == 'app':  # its tests start the core
            subprocess.run(['cargo', 'build', '-q'], cwd=where / 'core', check=True)
        start = time.monotonic()
        r = tests(command(side, named), where / side, 900, where)
        slowest = max(slowest, time.monotonic() - start)
        if r.returncode != 0:
            raise SystemExit(f'{where / side} fails before any removal:\n{(r.stderr + r.stdout)[-3000:]}')
    return slowest


def command(side: str, named: list[str]) -> list[str]:
    """Runs a side's tests: those named, or all of them."""
    if side == 'app':
        return ['swift', 'test', *(['--filter', '|'.join(named)] if named else [])]
    return ['cargo', 'test', '-q', '--', *named] if named else CORE


def failures(r: subprocess.CompletedProcess) -> list[str]:
    """The tests that failed, by name, each once. None if it didn't build."""
    out = r.stdout + r.stderr
    failed = re.findall(r'^(?:test )?(\S+?)(?: --- | \.\.\. )FAILED$', out, re.M)
    failed += re.findall(r'^✘ Test (\w+)\(', out, re.M)
    return list(dict.fromkeys(f.split('::')[-1] for f in failed))


def new_ones(entries: list[dict], main: list[dict]) -> list[dict]:
    """Those `main` doesn't have, or has with other text."""
    had = {(e['file'], e['old'], e['new']) for e in main}
    return [e for e in entries if (e['file'], e['old'], e['new']) not in had]


def learn(entries: list[dict], caught: list[tuple[dict, str]]) -> int:
    """Notes on each caught entry the first test that noticed. How many were noted."""
    by = {(e['file'], e['old'], e['new']): why.split(', ')[0] for e, why in caught if why[:3] != 'by '}
    noted = [e for e in entries if 'layer' not in e and by.get((e['file'], e['old'], e['new']), e.get('by')) != e.get('by')]
    for e in noted:
        e['by'] = by[(e['file'], e['old'], e['new'])]
    return len(noted)


def run(where: Path, e: dict, timeout: int) -> tuple[str, str]:
    p = where / e['file']
    before = p.read_text()
    if before.count(e['old']) != 1:
        return 'missing', f'the text is in {e["file"]} {before.count(e["old"])} times, not once'
    p.write_text(before.replace(e['old'], e['new']))
    side = 'app' if e['file'].startswith('app/') else 'core'
    try:
        if e.get('by') and e['by'] in failures(tests(command(side, [e['by']]), where / side, timeout, where)):
            return 'caught', e['by']
        r = tests(command(side, []), where / side, timeout, where)
        if r.returncode == 0:
            return ('layer', e['layer']) if e.get('layer') else ('MISSED', '')
        failed = failures(r)
        if not failed:
            return 'nobuild', 'it no longer builds, so no test was run; not counted as caught'
        return 'caught', ', '.join(failed)[:200]
    except subprocess.TimeoutExpired:
        return 'caught', f'by the {timeout} s time-out'
    finally:
        p.write_text(before)


def main() -> int:
    flags, args = [a for a in sys.argv[1:] if a.startswith('--')], [a for a in sys.argv[1:] if not a.startswith('--')]
    only = args[0] if args else ''
    listed = Path(args[1]) if len(args) > 1 else ROOT / 'attack-suite/removals.json'
    entries = json.loads(listed.read_text())
    todo = [e for e in entries if e['stage'].startswith(only)]
    if '--new' in flags:
        had = subprocess.run(['git', 'show', 'main:attack-suite/removals.json'], cwd=ROOT, capture_output=True, text=True)
        todo = new_ones(todo, json.loads(had.stdout))
    if not todo:
        print('no removals to try')
        return 0
    tmp = Path(tempfile.mkdtemp(prefix='removals-'))
    atexit.register(shutil.rmtree, tmp, ignore_errors=True)
    free, lock, results, found = [], threading.Lock(), {}, []
    workers = min(WORKERS, len(todo))
    for i in range(workers):
        copy(tmp / str(i))
        free.append(tmp / str(i))
    with ThreadPoolExecutor(workers) as pool:
        timeout = max(TIMEOUT, round(3 * max(pool.map(lambda c: baseline(c, todo), free))))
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
            if state == 'caught':
                found.append((e, why))
            print(f'{state:8} {e["stage"]:5} {e["file"]}: {e.get("what") or e["old"].strip()[:60]!r}'
                  + (f' -> {why}' if why else ''), flush=True)

    with ThreadPoolExecutor(workers) as pool:
        list(pool.map(one, range(len(todo))))
    caught = sum(s == 'caught' for s in results.values())
    layers = sum(s == 'layer' for s in results.values())
    if '--learn' in flags:
        print(f'noted which test notices {learn(entries, found)} of them')
        listed.write_text(json.dumps(entries, indent=1) + '\n')
    print(f'caught {caught} of {len(todo)}; {layers} known second layers changed nothing, as expected')
    return 0 if caught + layers == len(todo) else 1


if __name__ == '__main__':
    sys.exit(main())
