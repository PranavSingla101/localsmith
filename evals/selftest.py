"""Checks a folder of tasks themselves: the untouched project fails, the reference passes, wrong
answers fail. Runs only code we wrote, without the sandbox. Four tasks at a time.

    python3 -B evals/selftest.py evals/basic|evals/hard|evals/held [TASK...]
"""
import concurrent.futures, pathlib, shutil, subprocess, sys, tempfile
import score as s


def attempt(name, overlay, reply):
    """The score of the task's start project with `overlay` put on it, and this reply."""
    with tempfile.TemporaryDirectory() as d:
        w = pathlib.Path(d) / 'w'
        shutil.copytree(s.TASKS / name / 'start', w)
        for path, content in overlay.items():
            p = w / path
            if content is None: p.unlink(); continue
            old = p.read_bytes() if p.exists() else b''
            new = content(old.decode()) if callable(content) else content
            assert not callable(content) or new != old.decode(), (name, path, 'this wrong answer changes nothing')
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_bytes(new if isinstance(new, bytes) else new.encode())
        return s.score(name, w, reply)


def kept(got):
    return all(p for _, p, _ in got['form'])


def one(name):
    """Checks one task, and says how many of its checks came out as expected."""
    print(name)
    results = []

    def expect(label, got, want):
        results.append(got['passed'] == want)
        if got['passed'] != want: print(f'  WRONG: {label}: passed={got["passed"]}, expected {want}')
        fails = [(l, d) for l, p, d in got['checks'] if not p]
        if want and fails: print('   ', fails)
        if not want: print(f'  {label}: fails as it should on {[l for l, _ in fails][:3]}')

    m = s.load(name)
    sol = s.TASKS / name / 'solution'
    reply = (sol / 'reply.txt').read_text()
    overlay = {k: v for k, v in s.files(sol).items() if k != 'reply.txt'}
    expect('untouched, says done', attempt(name, {}, 'RESULT: done'), False)
    got = attempt(name, overlay, reply)
    expect('reference', got, True)
    if got['form']: expect('reference, its form', {**got, 'passed': kept(got)}, True)
    for label, r in getattr(m, 'EXTRA', []):  # right, but not in the form asked for
        got = attempt(name, overlay, r)
        expect(label, got, True)
        expect(f'{label}, its form', {**got, 'passed': kept(got)}, False)
    expect('reference, no RESULT line', attempt(name, overlay, reply.replace('RESULT:', '')), False)
    for label, wrong, r in m.WRONG:
        base = dict(overlay) if label.startswith('ref+') else {}
        # a change on top of the reference
        for k, v in wrong.items():
            base[k] = v(base[k].decode()) if callable(v) and k in base else v
        expect(label, attempt(name, base, r or reply), False)
    print(f'{sum(results)} of {len(results)} as expected')
    return not all(results)


def main(folder, names):
    """Each task in a process of its own, as the scorer keeps its folder and sandbox in globals."""
    names = names or sorted(p.name for p in folder.iterdir() if (p / 'check.py').exists())
    run = lambda n: subprocess.run([sys.executable, '-B', __file__, '--one', folder, n], capture_output=True, text=True, stdin=subprocess.DEVNULL)
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        done = list(pool.map(run, names))
    good = total = 0
    for n, r in zip(names, done):
        print(r.stdout.rstrip() or n, r.stderr.rstrip()[-1500:], sep='\n' if r.stderr else '')
        tail = r.stdout.strip().split('\n')[-1].split(' ')  # "7 of 7 as expected"
        if len(tail) == 5 and tail[0].isdigit():
            good, total = good + int(tail[0]), total + int(tail[2])
    broken = [n for n, r in zip(names, done) if 'as expected' not in r.stdout]
    print(f'{len(names)} tasks: {good} of {total} as expected' + (f'; could not run: {broken}' if broken else ''))
    return any(r.returncode for r in done)


if __name__ == '__main__':
    if sys.argv[1:2] == ['--one']:
        s.TASKS, s.PREFIX = pathlib.Path(sys.argv[2]), []
        sys.path.insert(0, sys.argv[2])  # for held.py and hard.py
        sys.exit(one(sys.argv[3]))
    if len(sys.argv) < 2:
        raise SystemExit(__doc__)
    sys.exit(main(pathlib.Path(sys.argv[1]).resolve(), sys.argv[2:]))
