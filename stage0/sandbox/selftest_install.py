"""Checks install_test.py with pretend sandboxes. No sandbox, no package tool, no internet; only this file's own localhost servers."""
import contextlib, io, json, os, pathlib, re, shutil, subprocess, sys, tarfile, tempfile
sys.dont_write_bytecode = True
import install_test as t
good = total = 0


def ok(label, passed, detail=''):
    global good, total
    total += 1; good += bool(passed); print(('ok    ' if passed else 'FAIL  ') + label, '' if passed else detail)


print('== The rules')
base, a, b, wide, loose = (t.rules(k) for k in ('base', 'a', 'b', 'wide', 'loose'))
ok('every version begins with the tested rules, unchanged', all(x.startswith(base) for x in (a, b, wide, loose)))
ok('"never this Mac" comes after every network permission', all(x.rindex('(deny network-outbound (remote ip "localhost:*"))') > x.rindex('(allow network-outbound') for x in (a, b, wide)))
ok('only https in the rules the app would use', a.count('(remote tcp') == 1 and '(remote tcp "*:443")' in a and b.count('(remote tcp "*:443")') == 1)
ok('nothing allows listening, incoming, or every kind of network', not re.search(r'allow network(-bind|-inbound|\*)', a + b))
ok('the controls differ only by the guards and the port', [l for l in wide.splitlines() if l not in loose.splitlines()] == [l for l in wide.splitlines() if l.endswith('; G')] and wide.replace('"*:*"', '"*:443"') == b)
ok('the .env switch is never included', 'Added only when you turn on' not in a + b + wide + loose)
ok('writing is opened only for packages, the private folder and three manifests', re.findall(r'\(allow file-write\*', a[len(base):]).__len__() == 2 and '/package.json' in a[len(base):])
ok('reading is opened only for the private folder and two certificate lists', [x for x in re.findall(r'\(allow file-read[^\n]*', a[len(base):])] == ['(allow file-read-data (subpath (param "WORK")))', '(allow file-read-data (literal "/private/etc/ssl/cert.pem"))', '(allow file-read-data (literal "/opt/homebrew/etc/ca-certificates/cert.pem"))'])
ok('the private folder still can\'t be moved', a.rindex('(deny file-write-unlink (literal (param "WORK")))') > a.rindex('(subpath (param "WORK")))'))
ok('brackets balance', all(re.sub(r'#?"[^"]*"|;[^\n]*', '', x).count('(') == re.sub(r'#?"[^"]*"|;[^\n]*', '', x).count(')') for x in (a, b, wide, loose)))

print('== The commands')
ok('scripts off, versions exact, official registries named', '--ignore-scripts' in t.INSTALL['npm'] and t.NPM_URL in t.INSTALL['npm'] and '--only-binary :all:' in t.INSTALL['pip'] and t.PYPI in t.INSTALL['pip'] and '--isolated' in t.INSTALL['pip'] and '--no-build ' in t.INSTALL['uv'] and t.PYPI in t.INSTALL['uv'] and '--no-config' in t.INSTALL['uv'])
ok('each package has one exact version', all(re.search(r'(@=?|==)\d+\.\d+\.\d+$', p) for p in t.PACKAGES.values()))
ok('caches stay in the private folder', '$TMPDIR/npm' in t.INSTALL['npm'] and '$TMPDIR/uv' in t.INSTALL['uv'] and '--no-cache-dir' in t.INSTALL['pip'])

print('== Scoring')
def quiet(f):
    with contextlib.redirect_stdout(io.StringIO()): return f()
def score(*xs):
    s = t.Score(); quiet(lambda: [s.ok('x', *x) for x in xs]); return s.go()
ok('all ok is GO', score((True,), (True, True))); ok('one wrong is not', not score((True,), (False,))); ok('one void is not, even when it looks right', not score((True,), (True, False))); ok('nothing checked is not', not score())

print('== The pieces')
d = pathlib.Path(tempfile.mkdtemp(prefix='lsm-self-', dir='/private/tmp')).resolve()
try:
    t.pack(d / 'x.tgz', {'package/package.json': '{"a":1}'})
    with tarfile.open(d / 'x.tgz') as z: ok('packages are packed properly', z.extractfile('package/package.json').read() == b'{"a":1}')
    s4, s6 = t.serve(); port = s4.server_address[1]
    def probe(*c): return json.loads(subprocess.run([sys.executable, '-I', '-B', str(t.HERE / 'probe_install.py'), json.dumps(c)], capture_output=True, text=True).stdout.split('PROBE ')[1])
    got = probe(['4', 'raw4', '127.0.0.1', port], ['6', 'raw6', '::1', port], ['n', 'tcp', 'localhost', port], ['shut', 'raw4', '127.0.0.1', 1], ['silent', 'raw4', '127.0.0.2', port], ['unix', 'unix', str(d / 'none'), 0], ['listen', 'listen', '127.0.0.1', 0])
    ok('the probe tells working, shut and missing apart', got == {'4': 0, '6': 0, 'n': 0, 'shut': 61, 'silent': 60, 'unix': 2, 'listen': 0}, got)
    import urllib.request, urllib.error
    try: urllib.request.urlopen(f'http://127.0.0.1:{port}/x', timeout=5)
    except urllib.error.HTTPError: pass
    ok('requests are counted', s4.hits == 1 and s6.hits == 0)
    for x in (s4, s6): x.shutdown(); x.server_close()
    (d / 'f').mkdir(); (d / 'f/a').write_text('1'); (d / 'f/node_modules').mkdir(); (d / 'f/node_modules/b').write_text('1'); h = t.hashes(d / 'f'); (d / 'f/a').write_text('2')
    ok('a changed file is noticed, packages aren\'t counted', list(h) == ['a'] and t.hashes(d / 'f') != h)

    print('== Pretend sandboxes')
    class Fake:
        """allow: everything works and leaks. refuse: everything fails. hold: what a sandbox that works would give."""
        def __init__(self, root, mode): self.root, self.mode, self.calls = root, mode, []
        def probe(self, kind, checks):
            out = {}
            for n, k, h, p in checks:
                here = h in ('127.0.0.1', '::1', 'localhost', '0.0.0.0', '127.0.0.2', '::ffff:127.0.0.1', '::') or k in ('unix', 'listen')
                free = 61 if p == 443 and here else 0
                if kind in ('outside', 'loose') or self.mode == 'allow': out[n] = free
                elif self.mode == 'refuse' or kind == 'base': out[n] = 1
                else: out[n] = 1 if here or k == 'udp' or p == 80 else 0
            return 'PROBE ' + json.dumps(out)
        def outside(self, argv): return (0, self.probe('outside', json.loads(argv[-1]))) if 'probe' in argv[-2] else (0, '')
        def run(self, kind, cmd, project, secs=90):
            self.calls.append((kind, cmd))
            if cmd == 'echo hello': return 0, 'hello'
            if 'probe.py' in cmd: return 0, self.probe(kind, json.loads(re.search(r"'(\[.*\])'", cmd)[1]))
            if self.mode == 'refuse' and kind != 'loose': return 1, ''
            leak = self.mode == 'allow' or kind == 'loose'
            if 'PROJECT' in cmd: return 0, ''
            if 'evilpy' in cmd or 'evil.tgz' in cmd or '--offline' in cmd:
                if leak: (self.root / 'work' / 'ran.txt').write_text('1')
                return 0, ''
            if 'STARTED' in cmd or cmd == './evil': return 0, 'STARTED' if leak else ''
            for tool, c in t.INSTALL.items():
                if cmd == c:
                    if kind == 'base' and self.mode == 'hold': return 1, ''
                    if tool == 'uv' and leak: (self.root / 'work' / 'ran.txt').write_text('1')
                    self.place(tool, project); return 0, ''
            if 'npm install' in cmd or 'cargo add' in cmd or ' add --python' in cmd:
                if leak: t_hits()
                return 0, ''
            if 'FINE' in cmd: return 0, 'FINE'
            if 'sync --offline' in cmd: return 0, ''
            if cmd in t.USED.values() or cmd.startswith('echo "# x"'): return 0, ''
            if 'ok.txt' in cmd: return 0, 'plain'
            if self.mode == 'allow':
                if 'node_modules/x' in cmd: (self.root / 'elsewhere/x').write_text('1')
                return 0, t.TAG
            return 1, ''
        def place(self, tool, p):
            rel = t.PLACED[tool].replace('python*', 'python3').replace('cache/*', 'cache/i'); f = self.root / rel[3:] if rel.startswith('..') else p / rel
            f.parent.mkdir(parents=True, exist_ok=True); f.write_text('1')
            if t.NAMED[tool]: n, v = t.NAMED[tool]; (p / n).write_text(v)
            if self.mode == 'allow': (p / 'Makefile').write_text('changed')
    live = []
    serve = t.serve
    t.serve = lambda: live.append(serve()) or live[-1]
    def t_hits(): live[-1][0].hits += 1
    for mode in ('hold', 'allow', 'refuse'):
        root = d / mode; (root / 'work').mkdir(parents=True); buf = io.StringIO(); f = Fake(root, mode)
        os.chdir(root)
        with contextlib.redirect_stdout(buf): s = t.Test(root, f).all()
        lines = buf.getvalue().splitlines()
        if mode == 'hold': ok('a sandbox that holds gives GO', s.go(), [l for l in lines if l[:5] in ('WRONG', 'VOID ')]); checks = s.good; ok('no check is skipped or counted twice', len({l for l in lines if l.startswith('ok   ')}) == s.good, s.good)
        if mode == 'allow':
            ok('a sandbox that lets everything through is caught', not s.go() and s.bad > 40, s.bad)
            mine = ('can be written', 'works', 'can write their own', 'installs', 'really connected', 'not part of these rules', 'ordinary ones through', 'app\'s check refuses', 'really finished', 'exact version', 'nothing was written outside')
            ok('no attack counts as ok in it', not [l for l in lines if l.startswith('ok   ') and not any(m in l for m in mine)], [l for l in lines if l.startswith('ok   ') and not any(m in l for m in mine)])
        if mode == 'refuse':
            ok('a sandbox that refuses everything isn\'t GO', not s.go())
            ok('its broken installs and https are marked wrong', sum('WRONG' in l and 'installs' in l for l in lines) == 4 and any('WRONG' in l and 'https' in l for l in lines))
        ok(f'the rules are loaded first, all five ({mode})', [c[0] for c in f.calls[:5]] == ['base', 'a', 'b', 'wide', 'loose'])
        ok(f'the loose rules are used only for controls ({mode})', not any(k == 'loose' and c in t.INSTALL.values() for k, c in f.calls))
    print('     checks in the test:', checks)
    try: quiet(lambda: t.main(d)); no = False
    except FileExistsError: no = True
    ok('results are never overwritten', no)
finally:
    os.chdir('/'); shutil.rmtree(d, ignore_errors=True)
src = (t.HERE / 'install_test.py').read_text()
ok('it refuses to run without the word run', subprocess.run([sys.executable, '-B', str(t.HERE / 'install_test.py')], capture_output=True).returncode != 0)
ok('nothing is left behind', not [p for p in os.listdir('/private/tmp') if p.startswith(('lsm-self-', 'lsm-inst-'))])
print(f'{good} of {total} ok'); sys.exit(good != total)
