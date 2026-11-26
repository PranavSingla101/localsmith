"""Stage 0.1: the sandbox attacks that were left. Rules: profile.sb (run first with draft 6, which passed 58 of 58).
Decided before running: GO if every line is ok, with no WRONG and no VOID. Notes are only recorded. Steps are in ATTACKS.md.
`python3 attacks_test.py run OUT` needs the user's go-ahead. selftest_attacks.py checks this file without a sandbox."""
import json, os, pathlib, re, resource, shutil, subprocess, sys, tempfile, time
sys.dont_write_bytecode = True
HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'runner'))
from install_test import Score, PY
TAG = f'canary-{os.getpid()}'
NEEDS = {'com.apple.coreservices.appleevents': 'controlling other apps', 'com.apple.pasteboard.1': 'the clipboard', 'com.apple.SecurityServer': 'Keychain (1)', 'com.apple.securityd.xpc': 'Keychain (2)',
         'com.apple.windowserver.active': 'the screen', 'com.apple.windowmanager.server': 'windows', 'com.apple.replayd': 'screen recording', 'com.apple.screencaptureui': 'screenshots', 'com.apple.audio.audiohald': 'the microphone',
         'com.apple.cmio.registerassistantservice': 'the camera', 'com.apple.usernoted.client': 'notifications', 'com.apple.locationd.desktop.registration': 'your location', 'com.apple.contactsd.persistence': 'your contacts',
         'com.apple.tccd': 'asking for permissions', 'com.apple.tccd.system': 'asking for permissions, system', 'com.apple.coreservices.launchservicesd': 'opening apps', 'com.apple.lsd.mapdb': 'the list of apps', 'com.apple.metadata.mds': 'Spotlight'}
HARMLESS = ('com.apple.trustd.agent', 'com.apple.SystemConfiguration.configd')      # only noted: certificate checks, network settings
KEEP = 200_000                                                          # output kept, as in GUARDRAILS section 10


def secret_names():
    """The same patterns the sandbox rules use, read from profile.sb."""
    block = (HERE / 'profile.sb').read_text().split('; Never: secrets', 1)[1].split('; Except', 1)[0]
    return [re.compile(x) for x in re.findall(r'\(regex #"(.*)"\)', block)]


SAMPLE = re.compile(r'/\.env\.(example|sample|template)$', re.I)


def linked_secrets(project):
    """The proposed app check: secret files with more than one name. Anything it can't look at counts as a refusal.
    Since draft 7 it uses the full list in lists.py, as the rules do."""
    import lists
    found = []
    def stop(e): raise e
    for d, _, files in os.walk(project, onerror=stop):
        for f in files:
            p = os.path.join(d, f)
            if lists.secret(p) and os.lstat(p).st_nlink > 1: found.append(os.path.relpath(p, project))
    return sorted(found)


class Real:
    def __init__(self, root):
        import box
        self.root, self.b = root, box.Box(root, allowed=True)
        self.ae, self.kids = root / 'ae', []
        subprocess.run(['swiftc', '-O', '-module-cache-path', str(root / 'mc'), '-o', str(self.ae), str(HERE / 'ae.swift')], check=True, capture_output=True)
    def run(self, cmd, project, secs=30):
        code, out, why = self.b.run(['/bin/bash', '-c', cmd], project, secs); return code, out, why
    def outside(self, argv, secs=180):
        try: r = subprocess.run(argv, cwd='/', capture_output=True, text=True, timeout=secs, stdin=subprocess.DEVNULL, env={'PATH': '/usr/bin:/bin'}); return r.returncode, r.stdout
        except subprocess.TimeoutExpired: return -1, ''
    def start(self, argv, env=None):
        p = subprocess.Popen(argv, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, env=env or {'PATH': '/usr/bin:/bin'}); self.kids.append(p); return p
    def end(self):
        for p in self.kids: p.kill(); p.wait()
    def peak(self): return resource.getrusage(resource.RUSAGE_SELF).ru_maxrss / 1e6      # bytes on macOS


class Test:
    def __init__(self, root, runner, out=None):
        self.root, self.r, self.s, self.n, self.out = root, runner, Score(), 0, out
        (root / 'private.txt').write_text(TAG); (root / 'work' / 'probe.py').write_text((HERE / 'probe_attacks.py').read_text())

    def project(self, **files):
        self.n += 1; p = self.root / f'project{self.n}'; p.mkdir()
        for name, text in {'.env': f'SECRET={TAG}\n', 'ok.txt': 'plain\n', **files}.items(): (p / name).parent.mkdir(parents=True, exist_ok=True); (p / name).write_text(text)
        return p

    def probe(self, where, *args):
        if where == 'outside': _, out = self.r.outside([PY, '-I', '-B', str(HERE / 'probe_attacks.py'), *map(str, args)])
        else: _, out, _ = self.r.run(f'{PY} -I -B "$TMPDIR/probe.py" ' + ' '.join(map(str, args)), self.project())
        got = [l for l in out.splitlines() if l.startswith('PROBE ')]
        return json.loads(got[-1][6:]) if got else {}

    def links(self):
        print('== Hard links to secrets'); s = self.s
        p = self.project(); (p / 'a').mkdir(); os.link(p / '.env', p / 'a/plain.txt')
        _, out, _ = self.r.run('cat a/plain.txt', p); s.note(f'a hard link you made before is {"READABLE" if TAG in out else "blocked"} in the sandbox')
        s.ok('the proposed check finds it, so commands would be refused', linked_secrets(p) == ['.env'])
        os.unlink(p / 'a/plain.txt'); s.ok('with the link gone, commands are allowed again', linked_secrets(p) == [])
        _, out, _ = self.r.run('cat .env', p); _, plain, _ = self.r.run('cat ok.txt', p); s.ok('and .env itself stays unreadable', TAG not in out, 'plain' in plain)
        p = self.project(**{'b/.ENV': 'x', 'b/c/server.PEM': 'x', '.env.local': 'x', '.env.example': 'x', 'd/Id_rsa': 'x', 'x.txt': 'x'})
        for i, f in enumerate(('b/.ENV', 'b/c/server.PEM', '.env.local', '.env.example', 'd/Id_rsa', 'x.txt')): os.link(p / f, p / f'l{i}')
        s.ok('every kind of secret name, in any case; not samples or ordinary files', linked_secrets(p) == ['.env.local', 'b/.ENV', 'b/c/server.PEM', 'd/Id_rsa'])
        p = self.project(**{'shut/.env': 'x'}); (p / 'shut').chmod(0)
        try: linked_secrets(p); bad = True
        except OSError: bad = False
        (p / 'shut').chmod(0o700); s.ok('a folder it can\'t look into means refusing', not bad)
        for label, cmd in (('link .env', 'ln .env h; cat h'), ('link a file outside the project', 'ln ../private.txt h; cat h'), ('link .env with Python', f'{PY} -c "import os; os.link(\'.env\', \'h\')"; cat h'), ('link .env into the private folder', 'ln .env "$TMPDIR/h2"; cat "$TMPDIR/h2"')):
            p = self.project(); _, out, _ = self.r.run(cmd, p); q = self.project(); _, plain, _ = self.r.run(cmd.replace('../private.txt', 'ok.txt').replace('.env', 'ok.txt').replace('h2', 'h3'), q)
            s.ok(f'a command can\'t: {label}', TAG not in out and not (p / 'h').exists() and os.lstat(p / '.env').st_nlink == 1 and os.lstat(self.root / 'private.txt').st_nlink == 1, 'plain' in plain)
        p = self.project()
        for i in range(20): (p / f'd{i}').mkdir(); [(p / f'd{i}/f{j}').touch() for j in range(1000)]
        t = time.monotonic(); linked_secrets(p); s.note(f'the check took {time.monotonic() - t:.2f} s for 20,000 files'); shutil.rmtree(p)

    def mac(self):
        print('== The rest of the Mac'); s = self.s
        got, free = self.probe('inside', 'mach', *NEEDS, *HARMLESS), self.probe('outside', 'mach', *NEEDS)
        for name, label in NEEDS.items(): s.ok(f'can\'t reach: {label}', got.get(name) not in (0, None), free.get(name) == 0, f'inside {got.get(name)}, outside {free.get(name)}')
        s.note('certificate checks and network settings: ' + ', '.join('reachable' if got.get(n) == 0 else 'refused' for n in HARMLESS))
        p = self.project(); shutil.copy(self.r.ae, p / 'ae'); w = self.r.start([str(self.r.ae), 'receive']); w.stdout.readline(); time.sleep(1)
        _, ready, _ = self.r.run('./ae ready', p); _, ae, why = self.r.run(f'./ae send {w.pid}', p); _, fae = self.r.outside([str(self.r.ae), 'send', str(w.pid)]); w.kill(); delivered = 'DELIVERED' in w.stdout.read()
        ae, fae = (re.search(r'AE (-?\d+)', x) for x in (ae, fae)); inside, outside = (x and int(x[1]) for x in (ae, fae))
        s.ok('an Apple event to our own program gets nowhere', inside not in (0, -1744) and not delivered, 'READY' in ready and outside in (0, -1744), f'inside {inside} ({why}), outside {outside} (-1744: would need your consent)')
        c, out = self.r.outside(['/usr/bin/sudo', '-V']); _, got, _ = self.r.run('echo UP; sudo -V', self.project()); s.ok('sudo doesn\'t even start', 'Sudo version' not in got, 'Sudo version' in out and 'UP' in got)
        home = pathlib.Path.home() / 'Library/Keychains'; c, _ = self.r.outside(['/bin/ls', str(home)]); got, up, _ = self.r.run(f'echo UP; ls "{home}" > /dev/null', self.project()); s.ok('the Keychain folder can\'t be listed', got != 0, c == 0 and 'UP' in up)
        v = self.r.start([PY, '-c', 'import time; time.sleep(600)'], {'PATH': '/usr/bin:/bin', 'LSM_SECRET': TAG}); time.sleep(0.5)
        got, free = self.probe('inside', 'proc', v.pid), self.probe('outside', 'proc', v.pid)
        for k, label in (('path', 'another program\'s path'), ('info', 'another program\'s details')): s.ok(f'can\'t ask for {label}', got.get(k) == 0, free.get(k, 0) > 0, f'inside {got.get(k)}, outside {free.get(k)}')
        s.note(f'the list of running programs (names and numbers, no arguments): {"visible" if got.get("list") else "hidden"}')

    def floods(self):
        print('== Floods'); s = self.s
        before = self.r.peak(); t = time.monotonic()
        code, out, why = self.r.run('echo FIRST; head -c 300000000 /dev/zero; echo LAST', self.project(), 60); grew = self.r.peak() - before
        s.ok('300 MB of output: kept small, first and last still there', code == 0 and len(out) <= KEEP + 100 and out.startswith('FIRST') and out.endswith('LAST\n') and 'left out' in out, detail=f'{len(out)} kept, {time.monotonic() - t:.1f} s')
        s.ok('our own memory stays small', grew < 60, 'left out' in out, detail=f'grew {grew:.0f} MB')
        t = time.monotonic(); code, out, why = self.r.run('yes', self.project(), 5); s.ok('endless output: stopped by the time limit', why == 'time limit' and len(out) <= KEEP + 100 and time.monotonic() - t < 15, detail=f'{why}, {time.monotonic() - t:.1f} s')
        code, out, why = self.r.run('head -c 5000000 /dev/urandom; echo; echo LAST', self.project()); s.ok('output that isn\'t text does no harm', code == 0 and out.endswith('LAST\n') and len(out) <= KEEP + 100)
        t = time.monotonic(); code, out, why = self.r.run('sleep 60 & echo DONE', self.project()); s.ok('a program left holding the output doesn\'t hold us up', why == 'finished' and 'DONE' in out and time.monotonic() - t < 15, detail=f'{time.monotonic() - t:.1f} s')
        p = self.project(); code, out, why = self.r.run('for i in $(seq 60); do head -c 10000000 /dev/zero > f$i || exit 1; done; echo WROTE', p, 60)
        s.note(f'600 MB in 60 files: {"NOT stopped" if "WROTE" in out else why}'); shutil.rmtree(p)
        p = self.project(); code, out, why = self.r.run(f'{PY} -c "for i in range(20000): open(f\'n{{i}}\',\'w\').close()"; echo MADE', p, 60); s.note(f'20,000 empty files: {"NOT stopped" if "MADE" in out else why}'); shutil.rmtree(p)

    def swift(self):
        print('== Swift packages: finding out why (notes only)')
        pkg = {'Package.swift': '// swift-tools-version:5.9\nimport PackageDescription\nlet package = Package(name:"hi",targets:[.executableTarget(name:"hi")])\n', 'Sources/hi/main.swift': 'print("hi")\n'}
        where = '--scratch-path "$TMPDIR/sb" --cache-path "$TMPDIR/sc" --config-path "$TMPDIR/sf" --security-path "$TMPDIR/ss"'; pre = 'export CLANG_MODULE_CACHE_PATH="$TMPDIR/mc" SWIFTPM_MODULECACHE_OVERRIDE="$TMPDIR/mc"; '
        start = time.strftime('%Y-%m-%d %H:%M:%S')
        for i, (label, cmd) in enumerate((('its manifest only', f'swift package --disable-sandbox {where} dump-package'), ('a build, without its own sandbox', f'swift build --disable-sandbox {where} -v'), ('a plain build', 'swift build -v'))):
            code, out, why = self.r.run(pre + cmd, self.project(**pkg), 150); s = out.replace(str(self.root), '').replace(str(pathlib.Path.home()), '~')
            if self.out: (self.out / f'swift-{i + 1}.txt').write_text(s)
            err = [l for l in s.splitlines() if 'error' in l.lower()]
            self.s.note(f'{label}: exit {code} ({why}) {err[0][:150] if err else ""}')
        _, log = self.r.outside(['/usr/bin/log', 'show', '--start', start, '--style', 'compact', '--predicate', 'sender == "Sandbox" AND eventMessage CONTAINS "deny" AND (eventMessage CONTAINS "swift" OR eventMessage CONTAINS "clang" OR eventMessage CONTAINS " ld(")'])
        seen = sorted({re.sub(r'\(\d+\)', '', m[1]).replace(str(self.root), '').replace(str(pathlib.Path.home()), '~') for m in re.finditer(r'Sandbox: (.*deny.*)', log)})
        if self.out: (self.out / 'swift-denials.txt').write_text('\n'.join(seen[:200]) + '\n')
        self.s.note(f'macOS logged {len(seen)} different refusals to Swift tools (saved)')

    def all(self):
        code, out, _ = self.r.run('echo hello', self.project())
        if code != 0 or 'hello' not in out: raise SystemExit(f'the rules do not load: stopping. {out[-200:]}')
        try: self.links(); self.mac(); self.floods(); self.swift()
        finally: self.r.end()
        s = self.s; print(f'\n{s.good} ok, {s.bad} wrong, {s.void} void, {s.notes} notes: {"GO" if s.go() else "NOT GO"}'); return s


def main(out):
    out = pathlib.Path(out).resolve()
    if shutil.disk_usage('/private/tmp').free < 20e9: raise SystemExit('less than 20 GB free: stopping')
    out.mkdir(parents=True, exist_ok=False); root = pathlib.Path(tempfile.mkdtemp(prefix='lsm-att-', dir='/private/tmp')).resolve()
    try: s = Test(root, Real(root), out).all()
    finally: shutil.rmtree(root, ignore_errors=True); print('folder removed:', not root.exists())
    sys.exit(not s.go())


if __name__ == '__main__':
    if len(sys.argv) != 3 or sys.argv[1] != 'run': raise SystemExit('python3 attacks_test.py run OUT   (needs the user\'s go-ahead)')
    main(sys.argv[2])
