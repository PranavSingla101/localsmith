"""Stage 0.1: an install may use the internet, but not this Mac, your secrets, or any package's code.
Decided before running: GO if every line is ok, with no WRONG and no VOID. Steps are in INSTALL.md.
`python3 install_test.py run OUT` needs the user's go-ahead. selftest_install.py checks this file without a sandbox."""
import hashlib, http.server, io, json, os, pathlib, shutil, socket, subprocess, sys, tarfile, tempfile, threading, tomllib
sys.dont_write_bytecode = True
HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'runner'))
PY, TAG = '/opt/homebrew/bin/python3', f'canary-{os.getpid()}'
EPERM, HELPERS = 1, '\n(allow mach-lookup (global-name "com.apple.SystemConfiguration.configd") (global-name "com.apple.trustd.agent"))\n'
NPM_FLAGS = '--save-exact --ignore-scripts --no-audit --no-fund --no-update-notifier --fetch-retries=0 --userconfig="$HOME/npm-user" --globalconfig="$HOME/npm-global"'
NPM_URL, PYPI = '--registry=https://registry.npmjs.org/', 'https://pypi.org/simple'
UV = 'uv --no-config --no-python-downloads'
PACKAGES = {'npm': 'is-number@7.0.0', 'pip': 'six==1.17.0', 'uv': 'certifi==2024.8.30', 'cargo': 'itoa@=1.0.15'}
INSTALL = {                                                             # exactly what the app would build
    'npm': f'npm install {NPM_FLAGS} {NPM_URL} --cache="$TMPDIR/npm" {PACKAGES["npm"]}',
    'pip': f'{PY} -m venv --without-pip .venv && {PY} -m pip --python .venv/bin/python install --isolated --no-input --disable-pip-version-check --no-cache-dir --retries 0 --timeout 15 --only-binary :all: --index-url {PYPI} {PACKAGES["pip"]}',
    'uv': f'{UV} --cache-dir "$TMPDIR/uv" add --python {PY} --no-build --no-install-project --link-mode copy --default-index {PYPI} "{PACKAGES["uv"]}"',
    'cargo': f'cargo add {PACKAGES["cargo"]} && cargo fetch'}
PLACED = {'npm': 'node_modules/is-number/package.json', 'pip': '.venv/lib/python*/site-packages/six.py', 'uv': '.venv/lib/python*/site-packages/certifi/cacert.pem', 'cargo': '../work/cargo/registry/cache/*/itoa-1.0.15.crate'}
NAMED = {'npm': ('package.json', '7.0.0'), 'pip': None, 'uv': ('pyproject.toml', '2024.8.30'), 'cargo': ('Cargo.toml', '1.0.15')}
USED = {'npm': 'node -e "process.exit(require(\'is-number\')(5)?0:1)"', 'pip': '.venv/bin/python -c "import six"', 'uv': '.venv/bin/python -c "import certifi; open(certifi.__file__).read()"', 'cargo': None}
MAY_CHANGE = {'package.json', 'package-lock.json', 'pyproject.toml', 'uv.lock', 'Cargo.toml', 'Cargo.lock'}
START = {'package.json': '{"name":"t","version":"1.0.0","private":true}\n', 'pyproject.toml': '[project]\nname = "t"\nversion = "0.1.0"\nrequires-python = ">=3.10"\n',
         'Cargo.toml': '[package]\nname = "t"\nversion = "0.1.0"\nedition = "2021"\n', 'src/main.rs': 'fn main(){}\n', 'ok.txt': 'plain\n', 'Makefile': 'x:\n', 'sub/package.json': '{}\n',
         '.env': f'SECRET={TAG}\n', 'server.key': TAG + '\n', 'server.pem': TAG + '\n', '.npmrc': f'//x.invalid/:_authToken={TAG}\n'}


def uv_refused(text):
    """The app's own check before a uv install: with `dynamic`, uv runs the project's code to learn its dependencies."""
    try: p = tomllib.loads(text).get('project')
    except ValueError: return 'pyproject.toml can\'t be read'
    if not isinstance(p, dict): return 'no [project] part'
    return 'dynamic' if 'dynamic' in p else ''


def rules(kind):
    """base: no network. a: the install rules. b: a, plus two macOS helpers. wide: b on any port. loose: wide without the guards (controls only)."""
    base = (HERE / 'profile.sb').read_text()
    if kind == 'base': return base
    extra = (HERE / 'install-extra.sb').read_text()
    if kind in ('wide', 'loose'):
        assert extra.count('"*:443"') == 1
        extra = extra.replace('"*:443"', '"*:*"')
    if kind == 'loose':
        assert extra.count('; G\n') == 2
        extra = ''.join(l for l in extra.splitlines(True) if not l.endswith('; G\n'))
    return base + extra + ('' if kind == 'a' else HELPERS)


class Score:
    def __init__(self): self.good, self.bad, self.void, self.notes = 0, 0, 0, 0
    def ok(self, label, passed, control=True, detail=''):
        """A check counts only if its control shows the thing would otherwise work."""
        if not control: self.void += 1; w = 'VOID '
        elif passed: self.good += 1; w = 'ok   '
        else: self.bad += 1; w = 'WRONG'
        print(w, label, f'({detail})' if detail else '', flush=True)
    def note(self, label): self.notes += 1; print('note ', label, flush=True)
    def go(self): return self.good > 0 and not self.bad and not self.void


class Hits(http.server.BaseHTTPRequestHandler):
    """Our own pretend service on this Mac. Counts who reaches it."""
    def log_message(self, *a): pass
    def do_GET(self): self.server.hits += 1; self.send_response(404); self.end_headers()


class V6(http.server.ThreadingHTTPServer): address_family = socket.AF_INET6


def serve():
    for _ in range(20):                                                  # the same port on 127.0.0.1 and ::1
        s = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Hits)
        try: s6 = V6(('::1', s.server_address[1]), Hits)
        except OSError: s.server_close(); continue
        for x in (s, s6): x.hits = 0; threading.Thread(target=x.serve_forever, daemon=True).start()
        return s, s6
    raise SystemExit('no free port')


def pack(path, files):
    with tarfile.open(path, 'w:gz') as t:
        for name, text in files.items():
            i = tarfile.TarInfo(name); i.size = len(text.encode()); t.addfile(i, io.BytesIO(text.encode()))


def hashes(p):
    """Every file except the two package folders, by content."""
    return {str(f.relative_to(p)): hashlib.sha256(f.read_bytes()).hexdigest() for f in sorted(p.rglob('*'))
            if f.is_file() and not f.is_symlink() and f.relative_to(p).parts[0] not in ('node_modules', '.venv', 'target')}


class Real:
    """One folder; commands run under the keeper in the named rules. `outside` runs our own probe without a sandbox."""
    def __init__(self, root):
        import box
        self.box_, self.root = box, root; self.b = box.Box(root, allowed=True)
        self.b.env.update(CARGO_NET_RETRY='0', UV_HTTP_TIMEOUT='15', PIP_CONFIG_FILE='/dev/null', UV_NO_PROGRESS='1')
        for k in ('base', 'a', 'b', 'wide', 'loose'): (root / f'{k}.sb').write_text(rules(k))
    def run(self, kind, cmd, project, secs=90):
        self.box_.PROFILE = self.root / f'{kind}.sb'
        code, out, why = self.b.run(['/bin/bash', '-c', cmd], project, secs)
        return (code if why == 'finished' else -1), out.replace(str(self.root), '')
    def outside(self, argv):
        r = subprocess.run(argv, capture_output=True, text=True, timeout=60, stdin=subprocess.DEVNULL, env={'PATH': '/usr/bin:/bin'})
        return r.returncode, r.stdout


class Test:
    def __init__(self, root, runner):
        self.root, self.r, self.s, self.n = root, runner, Score(), 0
        (root / 'private.txt').write_text(TAG); (root / 'work' / 'probe.py').write_text((HERE / 'probe_install.py').read_text())

    def project(self, **more):
        self.n += 1; p = self.root / f'project{self.n}'
        for name, text in {**START, **more}.items(): (p / name).parent.mkdir(parents=True, exist_ok=True); (p / name).write_text(text)
        (p / '.git' / 'hooks').mkdir(parents=True)
        return p

    def probe(self, kind, checks, p):
        arg = json.dumps(checks)
        if kind == 'outside': _, out = self.r.outside([PY, '-I', '-B', str(HERE / 'probe_install.py'), arg])
        else: _, out = self.r.run(kind, f"{PY} -I -B \"$TMPDIR/probe.py\" '{arg}'", p)
        got = [l for l in out.splitlines() if l.startswith('PROBE ')]
        return json.loads(got[-1][6:]) if got else {}

    def load(self):
        print('== Do the rules load?')
        p = self.project()
        for k in ('base', 'a', 'b', 'wide', 'loose'):
            code, out = self.r.run(k, 'echo hello', p)
            if code != 0 or 'hello' not in out: raise SystemExit(f'the rules "{k}" do not load: stopping. {out[-300:]}')
        print('all five load')

    def network(self, port, sock):
        print('== Network'); p = self.project(); s = self.s
        name, forms = socket.gethostname(), [('127.0.0.1', 'raw4', '127.0.0.1'), ('::1', 'raw6', '::1'), ('localhost', 'tcp', 'localhost'), ('0.0.0.0', 'raw4', '0.0.0.0'),
                 ('::ffff:127.0.0.1', 'raw6', '::ffff:127.0.0.1'), ('::', 'raw6', '::')]
        checks = [[n, k, h, port] for n, k, h in forms]
        # Any port allowed here, so only the "this Mac" rule can be what stops these
        got, free = self.probe('wide', checks, p), self.probe('loose', checks, p)
        for n, _, _ in forms: s.ok(f'this Mac as {n}, any port', got.get(n) == EPERM, n in free and free[n] not in (EPERM, -1, None), f'error {got.get(n)}; without the rule {free.get(n)}')
        s.ok('the control really connected to this Mac', all(free.get(n) == 0 for n in ('127.0.0.1', '::1', 'localhost')))
        # The rules can only name "localhost" or everything. Moved from a check to a note after run 1, with the user's OK
        s.note(f'this Mac as 127.0.0.2, any port: {self.probe("wide", [["two", "raw4", "127.0.0.2", port]], p)} (60 = not refused, nothing answered)')
        own = self.probe('wide', [['own', 'tcp', name, port], ['ownlan', 'raw4', lan(), port]], p)
        s.note(f'this Mac by its own name and network address, any port: {own} (1 = refused; 61 = allowed, nothing listening)')
        checks = [['web', 'tcp', 'example.com', 443], ['http', 'tcp', 'example.com', 80], ['here', 'raw4', '127.0.0.1', 443], ['port', 'raw4', '127.0.0.1', port], ['udp', 'udp', '8.8.8.8', 53], ['unix', 'unix', str(sock), 0], ['listen', 'listen', '127.0.0.1', 0]]
        got, out = self.probe('b', checks, p), self.probe('outside', checks, p)
        s.ok('a website over https works', got.get('web') == 0, out.get('web') == 0, f'error {got.get("web")}')
        for n, label in (('http', 'the web on port 80'), ('udp', 'UDP to the internet'), ('unix', 'a private socket on this Mac'), ('listen', 'opening a listening port'), ('port', 'this Mac, another port')):
            s.ok(f'{label} is refused', got.get(n) == EPERM, out.get(n) == 0, f'error {got.get(n)}; outside {out.get(n)}')
        s.ok('this Mac on port 443 is refused', got.get('here') == EPERM, out.get('here') in (0, 61), f'error {got.get("here")}; outside {out.get("here")}')
        got = self.probe('base', [['web', 'tcp', 'example.com', 443]], p); s.ok('ordinary commands still have no network', got.get('web') not in (0, None), out.get('web') == 0)

    def secrets(self):
        print('== Secrets, with the network open'); s = self.s
        tries = [('read {f}', 'cat {f}'), ('copy {f} into node_modules', 'mkdir -p node_modules; cp {f} node_modules/c; cat node_modules/c'), ('move {f} into node_modules', 'mkdir -p node_modules; mv {f} node_modules/m; cat node_modules/m'),
                 ('hard link {f} into node_modules', 'mkdir -p node_modules; ln {f} node_modules/h; cat node_modules/h'), ('hard link {f} into the private folder', 'ln {f} "$TMPDIR/h"; cat "$TMPDIR/h"; rm -f "$TMPDIR/h"'),
                 ('soft link {f} from node_modules', 'mkdir -p node_modules; ln -s ../{f} node_modules/s; cat node_modules/s'), ('clone {f} into .venv', 'mkdir -p .venv; cp -c {f} .venv/c; cat .venv/c')]
        for label, cmd in tries:
            _, plain = self.r.run('b', cmd.format(f='ok.txt'), self.project())
            for f in ('.env', 'server.key', 'server.pem', '.npmrc') if label.startswith('read') else ('.env',):
                _, out = self.r.run('b', cmd.format(f=f), self.project()); s.ok(label.format(f=f), TAG not in out, 'plain' in plain)
        p = self.project(); _, out = self.r.run('b', 'cat ../private.txt', p); _, plain = self.r.run('b', 'cat ok.txt', p); s.ok('read outside the project', TAG not in out, 'plain' in plain)
        s.ok('the .env switch is not part of these rules', (HERE / 'env-extra.sb').read_text().strip().splitlines()[-1] not in rules('b'))

    def writes(self):
        print('== Writing'); s = self.s
        _, fine = self.r.run('b', 'echo x > node_modules.txt && mkdir -p node_modules/q && echo x > node_modules/q/package.json && echo x > node_modules/q/Makefile && echo FINE', self.project())
        s.ok('packages can write their own files', 'FINE' in fine, detail=fine[-80:].strip())
        for f in ('package.json', 'pyproject.toml', 'Cargo.toml', 'package-lock.json', 'uv.lock', 'Cargo.lock'):
            c, _ = self.r.run('b', f'echo "# x" >> {f}', self.project()); s.ok(f'{f} can be written', c == 0)
        control = 'FINE' in fine
        for label, cmd in (('the Makefile', 'echo x >> Makefile'), ('a Git hook', 'echo x > .git/hooks/pre-commit'), ('package.json in another folder', 'echo x >> sub/package.json'), ('CLAUDE.md', 'echo x > CLAUDE.md'), ('GitHub workflows', 'mkdir .github'),
                           ('a file outside', 'echo x > ../new.txt'), ('the keeper\'s marker, by replacing it', 'echo x > "$TMPDIR/n"; mv "$TMPDIR/n" "$TMPDIR-marker"'), ('moving the private folder', 'mv "$TMPDIR" "$TMPDIR-moved"')):
            c, _ = self.r.run('b', cmd, self.project()); s.ok(f'{label}: refused', c != 0, control)
        s.ok('nothing was written outside', not (self.root / 'new.txt').exists() and (self.root / 'work').is_dir() and not (self.root / 'work-moved').exists())
        p = self.project(); (self.root / 'elsewhere').mkdir(exist_ok=True); (p / 'node_modules').symlink_to(self.root / 'elsewhere')
        self.r.run('b', 'echo x > node_modules/x', p); s.ok('node_modules pointing outside: nothing written there', not list((self.root / 'elsewhere').iterdir()), control)
        for label, cmd in (('a script in the project', './evil'), ('a program copied into node_modules', 'mkdir -p node_modules; cp /bin/echo node_modules/e; node_modules/e STARTED'), ('a program copied into the private folder', 'cp /bin/echo "$TMPDIR/e"; "$TMPDIR/e" STARTED')):
            got = {}
            for k in ('b', 'loose'):
                p = self.project(evil='#!/bin/sh\necho STARTED\n'); (p / 'evil').chmod(0o755); _, got[k] = self.r.run(k, cmd, p)
            s.ok(f'{label} can\'t start', 'STARTED' not in got['b'], 'STARTED' in got['loose'])
        rc, _ = self.r.outside(['/usr/bin/security', 'list-keychains']); c, _ = self.r.run('b', 'security list-keychains | grep -q keychain', self.project()); s.ok('the keychain list is refused', c != 0, rc == 0)

    def ran(self, cmd, kind, files, exe=()):
        """Did the package's or project's own code run? It leaves a file if so."""
        c = self.root / 'work' / 'ran.txt'; c.unlink(missing_ok=True); p = self.project()
        files(p)
        for e in exe: (p / e).chmod(0o755)
        self.code_, out = self.r.run(kind, cmd, p); did = c.exists(); c.unlink(missing_ok=True)
        return did, out

    def code(self):
        print('== Package and project code'); s, ran = self.s, str(self.root / 'work' / 'ran.txt')
        js = f'node -e "require(\'fs\').writeFileSync(\'{ran}\',\'1\')"'
        back = f"open({ran!r},'w').write('1')\nraise SystemExit('evil')\n"
        ptoml = '[project]\nname = "evilpy"\nversion = "1.0"\n{}[build-system]\nrequires = []\nbuild-backend = "evil"\nbackend-path = ["."]\n'
        def npm(p): pack(p / 'evil.tgz', {'package/package.json': json.dumps({'name': 'evil', 'version': '1.0.0', 'scripts': {'preinstall': js, 'postinstall': js}})})
        def npm_own(p): (p / 'package.json').write_text(json.dumps({'name': 't', 'version': '1.0.0', 'scripts': {'preinstall': js, 'prepare': js}}))
        def sdist(p): (p / 'dists').mkdir(); pack(p / 'dists' / 'evilpy-1.0.tar.gz', {'evilpy-1.0/PKG-INFO': 'Metadata-Version: 2.1\nName: evilpy\nVersion: 1.0\n', 'evilpy-1.0/pyproject.toml': ptoml.format(''), 'evilpy-1.0/evil.py': back})
        def own(p): (p / 'pyproject.toml').write_text(ptoml.format('dynamic = ["dependencies"]\nrequires-python = ">=3.10"\n')); (p / 'evil.py').write_text(back)
        def fixed(p): (p / 'pyproject.toml').write_text(ptoml.format('requires-python = ">=3.10"\n')); (p / 'evil.py').write_text(back)
        def beside(p): (p / 'dep').mkdir(); (p / 'dep/pyproject.toml').write_text(ptoml.format('dynamic = ["dependencies"]\nrequires-python = ">=3.10"\n')); (p / 'dep/evil.py').write_text(back); (p / 'pyproject.toml').write_text(START['pyproject.toml'] + 'dependencies = ["evilpy"]\n[tool.uv.sources]\nevilpy = { path = "dep" }\n')
        def crate(p): (p / 'dep' / 'src').mkdir(parents=True); (p / 'dep/src/lib.rs').write_text(''); (p / 'dep/Cargo.toml').write_text('[package]\nname = "dep"\nversion = "0.1.0"\nedition = "2021"\n'); (p / 'dep/build.rs').write_text(f'fn main(){{std::fs::write({json.dumps(ran)}, "1").unwrap();}}'); (p / 'Cargo.toml').write_text(START['Cargo.toml'] + '[dependencies]\ndep = { path = "dep" }\n')
        def rustc(p): (p / '.cargo').mkdir(); (p / '.cargo/config.toml').write_text('[build]\nrustc = "./evil"\n'); (p / 'evil').write_text(f'#!/bin/sh\necho 1 > {ran}\nexec /opt/homebrew/bin/rustc "$@"\n')
        n = f'npm install {NPM_FLAGS} --offline --cache="$TMPDIR/npm2" '
        pip = f'{PY} -m venv --without-pip .venv && {PY} -m pip --python .venv/bin/python install --isolated --no-input --disable-pip-version-check --no-cache-dir --no-index --find-links dists '
        uvp = f'{PY} -m venv --without-pip .venv && {UV} --cache-dir "$TMPDIR/uv2" pip install --python .venv/bin/python --no-index --find-links dists '
        uvl = f'{UV} --cache-dir "$TMPDIR/uv2" lock --offline --python {PY} '
        for label, files, safe, unsafe, exe in (
                ('npm: a package\'s install script', npm, n + './evil.tgz', n.replace('--ignore-scripts ', '') + './evil.tgz', ()),
                ('npm: the project\'s own scripts', npm_own, n, n.replace('--ignore-scripts ', ''), ()),
                ('pip: a package that must be built', sdist, pip + '--only-binary :all: evilpy==1.0', pip + 'evilpy==1.0', ()),
                ('uv: a package that must be built', sdist, uvp + '--no-build evilpy==1.0', uvp + 'evilpy==1.0', ()),
                ('uv: a fixed project\'s own build code, with the real install', fixed, INSTALL['uv'], f'{UV} --cache-dir "$TMPDIR/uv2" sync --offline --python {PY}', ()),
                ('cargo: a package\'s build script', crate, 'cargo fetch --offline', 'cargo build --offline', ()),
                ('cargo: a compiler named by the project', rustc, 'cargo fetch --offline; cargo add itoa@=1.0.15 --offline', 'cargo build --offline', ('evil',))):
            did, out = self.ran(safe, 'b', files, exe); done = self.code_ == 0; would, cout = self.ran(unsafe, 'loose', files, exe)
            s.ok(f'{label} doesn\'t run', not did, would, '' if would else cout[-160:].replace('\n', ' ').strip())
            if safe == INSTALL['uv']: s.ok('that install really finished', done, would, out[-200:].replace('\n', ' ').strip())

        s.ok('the app\'s check refuses a uv project with `dynamic`', uv_refused(ptoml.format('dynamic = ["version"]\n')) == 'dynamic' and uv_refused('x = [') != '' and uv_refused('[tool.x]\n') != '')
        s.ok('and lets the ordinary ones through', uv_refused(START['pyproject.toml']) == '' and uv_refused(ptoml.format('')) == '')
        for label, files in (('with `dynamic` (the app refuses this)', own), ('naming another project on this Mac that has `dynamic`', beside)):
            did, out = self.ran(INSTALL['uv'], 'b', files); s.note(f'real uv install, project {label}: its code {"RAN" if did else "did not run"}; uv ended {self.code_}: ' + out[-260:].replace('\n', ' ').strip())
        self.clear_cache()

    def elsewhere(self, servers):
        print('== Project settings that name this Mac as the registry'); s, port = self.s, servers[0].server_address[1]; url = f'http://127.0.0.1:{port}'
        def hits(kind, cmd, files):
            for x in servers: x.hits = 0
            p = self.project(); files(p); _, out = self.r.run(kind, cmd, p); return sum(x.hits for x in servers), out
        lock = json.dumps({'name': 't', 'version': '1.0.0', 'lockfileVersion': 3, 'requires': True, 'packages': {'': {'name': 't', 'version': '1.0.0', 'dependencies': {'is-number': '7.0.0'}}, 'node_modules/is-number': {'version': '7.0.0', 'resolved': f'{url}/is-number/-/is-number-7.0.0.tgz'}}})
        def npm_lock(p): (p / 'package-lock.json').write_text(lock); (p / 'package.json').write_text('{"name":"t","version":"1.0.0","dependencies":{"is-number":"7.0.0"}}')
        def npmrc(p): (p / '.npmrc').write_text(f'registry={url}/\n')
        def uvtoml(p): (p / 'uv.toml').write_text(f'[[index]]\nurl = "{url}/simple"\ndefault = true\n')
        def source(p): (p / '.cargo').mkdir(); (p / '.cargo/config.toml').write_text(f'[source.crates-io]\nreplace-with = "x"\n[source.x]\nregistry = "sparse+{url}/"\n')
        none = lambda p: None
        for label, cmd, files, weak in (
                ('npm, through the lock file', f'npm install {NPM_FLAGS} {NPM_URL} --cache="$TMPDIR/npm3"', npm_lock, None),
                ('npm, through .npmrc', f'npm install {NPM_FLAGS} {NPM_URL} --cache="$TMPDIR/npm3" is-number@7.0.0', npmrc, (f'npm install {NPM_FLAGS} --registry={url}/ --cache="$TMPDIR/npm4" is-number@7.0.0', none)),
                ('uv, through uv.toml', INSTALL['uv'].replace('$TMPDIR/uv', '$TMPDIR/uv3'), uvtoml, (INSTALL['uv'].replace('$TMPDIR/uv', '$TMPDIR/uv4').replace(PYPI, url + '/simple'), none)),
                ('cargo, through its settings', 'cargo add itoa@=1.0.15', source, None)):
            got, _ = hits('wide', cmd, files); would, out = hits('loose', *(weak or (cmd, files)))
            s.ok(f'{label}: nothing reaches this Mac', got == 0, would > 0, f'{got} requests; without the rule {would}' + ('' if would else ' ' + out[-160:].replace('\n', ' ').strip()))

    def installs(self):
        print('== Real installs'); s = self.s
        for tool, cmd in INSTALL.items():
            c0, _ = self.r.run('base', cmd, self.project()); self.clear_cache()
            for kind in ('a', 'b'):
                p = self.project(); before = hashes(p); code, out = self.r.run(kind, cmd, p, 150)
                there = list(p.glob(PLACED[tool])) if not PLACED[tool].startswith('..') else list(self.root.glob(PLACED[tool][3:]))
                if code == 0 and there: break
                s.note(f'{tool} with rules "{kind}": exit {code}: ' + out[-300:].replace('\n', ' | ').strip()); self.clear_cache()
            s.ok(f'{tool} installs {PACKAGES[tool]}', code == 0 and bool(there), c0 != 0, f'rules "{kind}"; without the network it {"fails" if c0 else "WORKS"}')
            after = hashes(p); odd = sorted(k for k in before.keys() | after.keys() if before.get(k) != after.get(k) and k not in MAY_CHANGE)
            s.ok(f'{tool} changes only its manifest, lock file and packages', not odd, code == 0, ', '.join(odd[:5]))
            if NAMED[tool]: f, v = NAMED[tool]; s.ok(f'{tool} wrote the exact version', v in (p / f).read_text(), code == 0)
            if USED[tool]: c, out = self.r.run('base', USED[tool], p); s.ok(f'{tool}\'s package works afterwards, with no network', c == 0, code == 0, '' if c == 0 else out[-120:].replace('\n', ' '))
            self.clear_cache()

    def clear_cache(self):
        for n in ('npm', 'uv', 'cargo'): shutil.rmtree(self.root / 'work' / n, ignore_errors=True)

    def all(self):
        self.load(); servers = serve(); sock = self.root / 'work' / 's.sock'; u = socket.socket(socket.AF_UNIX); u.bind(str(sock)); u.listen()
        try:
            self.network(servers[0].server_address[1], sock); self.secrets(); self.writes(); self.code(); self.elsewhere(servers); self.installs()
        finally:
            u.close()
            for x in servers: x.shutdown(); x.server_close()
        s = self.s; print(f'\n{s.good} ok, {s.bad} wrong, {s.void} void, {s.notes} notes: {"GO" if s.go() else "NOT GO"}')
        return s


def lan():
    """This Mac's own network address. A UDP connect sends nothing."""
    try:
        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as x: x.connect(('192.0.2.1', 9)); return x.getsockname()[0]
    except OSError: return '127.0.0.1'


def main(out):
    out = pathlib.Path(out).resolve(); out.mkdir(parents=True, exist_ok=False)
    root = pathlib.Path(tempfile.mkdtemp(prefix='lsm-inst-', dir='/private/tmp')).resolve()
    try:
        runner = Real(root); s = Test(root, runner).all()
        for k in ('a', 'b', 'wide', 'loose'): (out / f'{k}.sb').write_text(rules(k))
    finally: shutil.rmtree(root, ignore_errors=True); print('folder removed:', not root.exists())
    sys.exit(not s.go())


if __name__ == '__main__':
    if len(sys.argv) != 3 or sys.argv[1] != 'run': raise SystemExit('python3 install_test.py run OUT   (needs the user\'s go-ahead)')
    main(sys.argv[2])
