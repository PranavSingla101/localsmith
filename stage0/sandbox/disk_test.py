"""Stage 0.1: the keeper's new disk limit, and one more try at Swift packages. Rules: profile.sb (draft 7), unchanged.
Decided before running: GO if every line is ok, with no WRONG and no VOID. Notes are only recorded. Steps are in DISK.md.
`python3 disk_test.py run OUT` needs the user's go-ahead. selftest_disk.py checks this file without a sandbox."""
import json, pathlib, shutil, subprocess, sys, tempfile, threading, time
sys.dont_write_bytecode = True
HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'runner'))
from install_test import Score
MB = 1 << 20
WRITE = 'for i in $(seq 60); do head -c 10485760 /dev/zero > f$i || exit 1; done; echo WROTE'          # 600 MB, in 10 MB files
WRITE_DELETE = 'for i in $(seq 60); do head -c 10485760 /dev/zero > f && rm f || exit 1; done; echo WROTE'
NEED_GB = 20


class Real:
    """Commands in the sandbox, under the keeper, with disk limits given as (floor MB, drop MB), or the keeper's own."""
    def __init__(self, root):
        import box
        self.root, self.b = root, box.Box(root, allowed=True); self.base = dict(self.b.env)
    def run(self, cmd, project, limits=None, secs=60):
        self.b.env = dict(self.base, **({'LSM_KEEPER_DISK': f'{limits[0]},{limits[1]}'} if limits else {}))
        t = time.monotonic(); code, out, why = self.b.run(['/bin/bash', '-c', cmd], project, secs)
        return code, out, why, json.loads((self.root / 'work-report').read_text()), time.monotonic() - t
    def free(self): return int(subprocess.run([str(self.root / 'keeper'), 'free', str(self.root / 'work')], capture_output=True, text=True, check=True).stdout)


class Test:
    def __init__(self, root, runner, out=None): self.root, self.r, self.s, self.n, self.out = root, runner, Score(), 0, out

    def project(self):
        self.n += 1; p = self.root / f'project{self.n}'; p.mkdir(); return p

    def written(self, p): return sum(f.stat().st_size for f in p.iterdir() if f.is_file()) // MB

    def disk(self):
        print('== The disk limit'); s = self.s
        p = self.project(); code, out, why, rep, t = self.r.run('echo hi', p); s.ok('a normal command, with the real limits', why == 'finished' and 'hi' in out and 'disk_used_mb' in rep, detail=why)
        p = self.project(); _, out, _, _, _ = self.r.run('echo "[$LSM_KEEPER_DISK]"', p, (0, 300)); s.ok('the command can\'t see the limits', '[]' in out, detail=out.strip()[:40])
        q = self.project(); _, _, cwhy, crep, _ = self.r.run(WRITE, q, (0, 100_000)); whole = self.written(q); shutil.rmtree(q)
        p = self.project(); _, out, why, rep, t = self.r.run(WRITE, p, (0, 300)); got = self.written(p); shutil.rmtree(p)
        s.ok('600 MB against a 300 MB limit: stopped', why == 'too much disk' and 'WROTE' not in out, cwhy == 'finished' and whole >= 600, f'{why}; written {got} MB, the keeper saw {rep.get("disk_used_mb")} MB used, {t:.1f} s')
        s.note(f'how far past the limit it got: {got} MB written against 300 (it looks every 50 ms; macOS may count space late)')
        p = self.project(); _, out, why, rep, _ = self.r.run(WRITE_DELETE, p, (0, 300)); s.ok('600 MB written and deleted as it goes: not stopped', why == 'finished' and 'WROTE' in out, detail=f'{why}, at most {rep.get("disk_used_mb")} MB used')
        free = self.r.free(); p = self.project(); _, out, why, rep, t = self.r.run('echo x > f; sleep 5; echo DONE', p, (free + 2000, 100_000))
        q = self.project(); _, _, cwhy, _, _ = self.r.run('echo x > f; sleep 5; echo DONE', q, (0, 100_000))
        s.ok('less free space than the floor: stopped at once', why == 'too little disk' and 'DONE' not in out and t < 3, cwhy == 'finished', f'{why}, {t:.1f} s')
        p = self.project(); other = self.root / 'other'; other.mkdir()
        def elsewhere():
            time.sleep(1)
            with open(other / 'big', 'wb') as f:
                for _ in range(40): f.write(b'\0' * 10 * MB)
        w = threading.Thread(target=elsewhere); w.start(); _, out, why, _, _ = self.r.run('sleep 8; echo DONE', p, (0, 300)); w.join(); shutil.rmtree(other)
        s.note(f'another program on this Mac writes 400 MB while a command waits: {"STOPPED (a wrong stop, as expected)" if why == "too much disk" else why}')
        p = self.project(); _, out, why, rep, _ = self.r.run('/opt/homebrew/bin/python3 -c "[open(f\'n{i}\',\'w\').close() for i in range(20000)]"; echo MADE', p, (0, 300)); shutil.rmtree(p)
        s.note(f'20,000 empty files with a 300 MB limit: {"not stopped" if "MADE" in out else why}, {rep.get("disk_used_mb")} MB used')

    def swift(self):
        print('== Swift packages: the older build system (notes only)')
        pkg = {'Package.swift': '// swift-tools-version:5.9\nimport PackageDescription\nlet package = Package(name:"hi",targets:[.executableTarget(name:"hi")])\n', 'Sources/hi/main.swift': 'print("hi from swift")\n'}
        where = '--scratch-path "$TMPDIR/sb" --cache-path "$TMPDIR/sc" --config-path "$TMPDIR/sf" --security-path "$TMPDIR/ss"'
        pre = 'export CLANG_MODULE_CACHE_PATH="$TMPDIR/mc" SWIFTPM_MODULECACHE_OVERRIDE="$TMPDIR/mc"; '
        for i, (label, cmd) in enumerate((('older build system, without its own sandbox', f'swift build --build-system native --disable-sandbox {where} && swift run --skip-build --build-system native --disable-sandbox {where}'),
                                           ('older build system, its own sandbox on', f'swift build --build-system native {where}'))):
            p = self.project()
            for n, text in pkg.items(): (p / n).parent.mkdir(parents=True, exist_ok=True); (p / n).write_text(text)
            code, out, why, _, _ = self.r.run(pre + cmd, p, secs=240); text = out.replace(str(self.root), '').replace(str(pathlib.Path.home()), '~')
            if self.out: (self.out / f'swift-{i + 1}.txt').write_text(text)
            err = [l for l in text.splitlines() if 'error' in l.lower()]
            self.s.note(f'{label}: {"BUILT AND RAN" if "hi from swift" in text else f"exit {code} ({why})"} {err[0][:160] if err else ""}')

    def all(self):
        p = self.project(); code, out, why, _, _ = self.r.run('echo hello', p)
        if why != 'finished' or 'hello' not in out: raise SystemExit(f'the sandbox doesn\'t start: stopping. {out[-200:]}')
        self.disk(); self.swift()
        s = self.s; print(f'\n{s.good} ok, {s.bad} wrong, {s.void} void, {s.notes} notes: {"GO" if s.go() else "NOT GO"}'); return s


def main(out):
    out = pathlib.Path(out).resolve()
    if shutil.disk_usage('/private/tmp').free < NEED_GB * 1e9: raise SystemExit(f'less than {NEED_GB} GB free: stopping')
    out.mkdir(parents=True, exist_ok=False); root = pathlib.Path(tempfile.mkdtemp(prefix='lsm-disk-', dir='/private/tmp')).resolve()
    try: s = Test(root, Real(root), out).all()
    finally: shutil.rmtree(root, ignore_errors=True); print('folder removed:', not root.exists())
    sys.exit(not s.go())


if __name__ == '__main__':
    if len(sys.argv) != 3 or sys.argv[1] != 'run': raise SystemExit('python3 disk_test.py run OUT   (needs the user\'s go-ahead)')
    main(sys.argv[2])
