"""Checks a folder of tasks themselves with Stage 0's selftest: the untouched project fails, the
reference passes, wrong answers fail. Runs only code we wrote. Four tasks at a time.

    python3 -B evals/selftest.py evals/held|evals/hard [TASK...]
"""
import concurrent.futures, pathlib, runpy, subprocess, sys

STAGE0 = pathlib.Path(__file__).resolve().parent.parent / 'stage0' / 'tasks'


def one(folder, name):
    """Runs in a process of its own, as Stage 0's selftest reads its folder and task from globals."""
    sys.path[:0] = [str(folder), str(STAGE0)]
    import score
    score.HERE = folder
    sys.argv = ['selftest.py', name]
    runpy.run_path(str(STAGE0 / 'selftest.py'), run_name='__main__')


def main(folder, names):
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
        one(pathlib.Path(sys.argv[2]), sys.argv[3])
    if len(sys.argv) < 2:
        raise SystemExit(__doc__)
    sys.exit(main(pathlib.Path(sys.argv[1]).resolve(), sys.argv[2:]))
