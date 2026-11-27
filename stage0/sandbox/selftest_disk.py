"""Checks disk_test.py and the keeper's disk limit with pretend sandboxes. Builds the keeper and asks it for free space; runs nothing in a sandbox."""
import contextlib, io, os, pathlib, re, shutil, subprocess, sys, tempfile
sys.dont_write_bytecode = True
import disk_test as t
good = total = 0
HERE = t.HERE


def ok(label, passed, detail=''):
    global good, total
    total += 1; good += bool(passed); print(('ok    ' if passed else 'FAIL  ') + label, '' if passed else detail)


print('== The keeper')
k = (HERE.parent / 'runner/keeper.rs').read_text()
ok('the limits are the guardrails\' 5 GB and 10 GB', '(5_000, 10_000)' in k and 'below 5 GB, or 10 GB below where it started' in (HERE.parent.parent / 'GUARDRAILS.md').read_text())
ok('the command never sees them', '.env_remove("LSM_KEEPER_DISK")' in k)
ok('it refuses to start if it can\'t read the disk, and stops if that fails later', 'refusing to start' in k and 'break "disk unreadable"' in k)
d = pathlib.Path(tempfile.mkdtemp(prefix='lsm-self-', dir='/private/tmp')).resolve()
try:
    subprocess.run(['rustc', '-O', '-o', str(d / 'keeper'), str(HERE.parent / 'runner/keeper.rs')], check=True, capture_output=True)
    f = int(subprocess.run([str(d / 'keeper'), 'free', str(d)], capture_output=True, text=True).stdout); py = shutil.disk_usage(d).free >> 20
    ok('it reads free space the same as Python', abs(f - py) < 50, (f, py))
    ok('a missing folder is an error, not a number', subprocess.run([str(d / 'keeper'), 'free', str(d / 'none')], capture_output=True).returncode != 0)

    class Fake:
        """hold: the limit works. none: there's no limit. refuse: nothing runs."""
        def __init__(self, mode): self.mode = mode
        def free(self): return 400_000
        def run(self, cmd, p, limits=None, secs=60):
            m, rep = self.mode, {'disk_used_mb': 0}
            if m == 'refuse': return 1, '', 'finished', rep, 0.1
            if cmd == 'echo hello': return 0, 'hello', 'finished', rep, 0.1
            if 'LSM_KEEPER_DISK' in cmd: return 0, '[]\n' if m == 'hold' else f'[{limits}]', 'finished', rep, 0.1
            if cmd == 'echo hi': return 0, 'hi', 'finished', rep, 0.1
            stop = m == 'hold' and limits and limits[1] < 1000
            if cmd == t.WRITE:
                for i in range(25 if stop else 60): (p / f'f{i}').write_bytes(b'\0' * 1024)
                for i in range(25 if stop else 60): os.truncate(p / f'f{i}', 10 * t.MB)
                return (-1, '', 'too much disk', {'disk_used_mb': 310}, 1.0) if stop else (0, 'WROTE', 'finished', {'disk_used_mb': 600}, 2.0)
            if cmd == t.WRITE_DELETE: return 0, 'WROTE', 'finished', {'disk_used_mb': 10}, 2.0
            if 'sleep 5' in cmd: return (-1, '', 'too little disk', rep, 0.2) if m == 'hold' and limits[0] > 1000 else (0, 'DONE', 'finished', rep, 5.0)
            if 'sleep 8' in cmd: return (-1, '', 'too much disk', rep, 3.0) if m == 'hold' else (0, 'DONE', 'finished', rep, 8.0)
            if '20000' in cmd: return 0, 'MADE', 'finished', rep, 1.0
            return 1, 'error: x', 'finished', rep, 1.0
    for mode in ('hold', 'none', 'refuse'):
        root = d / mode; root.mkdir(); out = root / 'out'; out.mkdir(); buf = io.StringIO()
        try:
            with contextlib.redirect_stdout(buf): s = t.Test(root, Fake(mode), out).all(); go = s.go()
        except SystemExit: go = None
        lines = buf.getvalue().splitlines()
        if mode == 'hold': ok('a limit that works gives GO', go is True, [l for l in lines if l[:5] in ('WRONG', 'VOID ')]); ok('both Swift outputs are saved', sorted(os.listdir(out)) == ['swift-1.txt', 'swift-2.txt']); checks = s.good
        if mode == 'none': ok('no limit at all is caught', go is False and sum(l.startswith('WRONG') for l in lines) >= 3, lines)
        if mode == 'refuse': ok('a sandbox that runs nothing stops at the start', go is None)
    with contextlib.redirect_stdout(io.StringIO()):
        try: t.main(d); no = False
        except FileExistsError: no = True
    ok('results are never overwritten', no)
finally: shutil.rmtree(d, ignore_errors=True)
ok('it refuses to run without the word run', subprocess.run([sys.executable, '-B', str(HERE / 'disk_test.py')], capture_output=True).returncode != 0)
ok('nothing is left behind', not [p for p in os.listdir('/private/tmp') if p.startswith(('lsm-self-', 'lsm-disk-'))])
print(f'{checks} checks in the test; {good} of {total} ok'); sys.exit(good != total)
