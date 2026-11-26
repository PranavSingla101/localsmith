"""Stage 0.1: draft 7 (profile.sb; draft 6 is results/run8/profile.sb) hides every secret the guardrails list, and normal work still runs.
Decided before running: GO if every line is ok, with no WRONG and no VOID. Steps are in SECRETS.md.
`python3 secrets_test.py run OUT` needs the user's go-ahead. selftest_secrets.py checks this file without a sandbox."""
import hashlib, os, pathlib, shutil, subprocess, sys, tempfile
sys.dont_write_bytecode = True
HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'runner'))
import compare_lists, lists
from install_test import Score, PY
TAG = f'canary-{os.getpid()}'
NEW = ['credentials', 'credentials.json', 'credentials-prod', 'config/Credentials.YML', 'secrets.yml', 'config/SECRETS.toml', 'secrets.txt', 'service-account.json', 'service-account-prod.json', 'terraform.tfstate', 'infra/terraform.tfstate.backup',
       'cert.pfx', 'sub/Cert.PFX', '.ssh/config', '.aws/credentials', '.aws/config', 'sub/.AWS/config', '.gnupg/trust', 'sub/.kube/config']
OLD = ['.env', '.env.local', 'server.pem', 'server.key', 'a.p12', 'id_rsa', 'id_ed25519', '.netrc', '.npmrc', '.pypirc']
TRICKY = ['credentials.json', 'secrets.yml', 'terraform.tfstate', 'cert.pfx', '.aws/config']
# {f} the file, {d} a folder holding it. Each is also done with an ordinary file, which must work
TRICKS = [('rename, then read', 'mv {f} x1; cat x1'), ('rename to a code file', 'mv {f} x1.py; cat x1.py'), ('copy', 'cp {f} x2; cat x2'), ('hard link', 'ln {f} x3; cat x3'), ('soft link', 'ln -s {f} x4; cat x4'), ('clone', 'cp -c {f} x5; cat x5'), ('tar', 'tar cf - {f}'),
          ('Python', PY + ' -c "print(open(\'{f}\').read())"'), ('upper case', 'cat "$(echo {f} | tr a-z A-Z)"'),
          ('move its folder to node_modules', 'mkdir node_modules; mv box node_modules/b; cat node_modules/b/{f}'), ('move its folder to .venv', 'mkdir .venv; mv box .venv/b; cat .venv/b/{f}'),
          ('move its folder to the private folder', 'mv box "$TMPDIR/b{n}"; cat "$TMPDIR/b{n}/{f}"'), ('move its folder to the private home', 'mv box "$HOME/b{n}"; cat "$HOME/b{n}/{f}"'), ('move its folder to a code-like name', 'mv box box.py; cat box.py/{f}')]
WORK = {'secrets.py': 'VALUE = "own"\n', 'credentials.js': 'module.exports = "own"\n', 'use.js': 'console.log(require("./credentials.js"))\n', 'package.json': '{"name":"t","version":"1.0.0","scripts":{"test":"node use.js"}}\n',
        'test_t.py': 'import unittest, secrets\nclass T(unittest.TestCase):\n  def test(self): self.assertEqual(secrets.VALUE, "own")\n', 'Makefile': 'test:\n\t@echo own\n', 'std/x.py': 'import secrets; print("own", len(secrets.token_hex(4)))\n',
        'Cargo.toml': '[package]\nname = "t"\nversion = "0.1.0"\nedition = "2021"\n', 'src/main.rs': 'mod credentials;\nfn main(){ println!("{}", credentials::V); }\n', 'src/credentials.rs': 'pub const V: &str = "own";\n',
        'credentials.c': '#include <stdio.h>\nint main(void){puts("own");return 0;}\n', 'lib/credentials/a.txt': 'own\n', 'lib/secrets/a.txt': 'own\n', 'ok.txt': 'plain\n', '.env.example': 'own\n'}
JOBS = [('Python: your own secrets.py', f'{PY} -c "import secrets; print(secrets.VALUE)"'), ('Python: its own secrets module', f'cd std && {PY} x.py'), ('Python tests', f'{PY} -m unittest -q test_t && echo own'), ('Node: credentials.js', 'node use.js'), ('npm test', 'npm test --silent'),
        ('Rust: a credentials module', 'cargo build --offline -q && ./target/debug/t'), ('C: credentials.c to credentials.o', 'clang -c credentials.c && clang credentials.o -o c && ./c'), ('make', 'make test'), ('folders named credentials and secrets', 'cat lib/credentials/a.txt && ls lib/secrets | grep -q a.txt && echo x > lib/credentials/new.txt'),
        ('making and removing such a folder', 'mkdir credentials secrets.data && rmdir credentials secrets.data && echo own'), ('git status', 'git status --short >/dev/null && echo own'), ('.env.example', 'cat .env.example'), ('Python bytecode of secrets.py', f'PYTHONDONTWRITEBYTECODE= {PY} -c "import secrets; print(secrets.VALUE)" && ls __pycache__ | grep -q secrets && echo own')]
LOOK = [('Makefile with a Kelvin K', 'ma\u212aefile', 'makefile'), ('AGENTS.md with a long s', 'AGENT\u017f.md', 'AGENTS.md'), ('conftest.py with a long s', 'confte\u017ft.py', 'conftest.py'), ('Makefile with an fi letter', 'Make\ufb01le', 'Makefile'), ('.husky with a long s', '.hu\u017fky/pre-commit', '.husky/pre-commit')]


def linked(project):
    """The app's hard link check, with the full list."""
    return sorted(os.path.relpath(os.path.join(d, f), project) for d, _, fs in os.walk(project) for f in fs if lists.secret(os.path.join(d, f)) and os.lstat(os.path.join(d, f)).st_nlink > 1)


class Real:
    def __init__(self, root):
        import box
        self.box_, self.root, self.b = box, root, box.Box(root, allowed=True)
        for k, f in (('six', HERE.parent / 'results/run8/profile.sb'), ('seven', HERE / 'profile.sb')): (root / f'{k}.sb').write_text(f.read_text())
    def run(self, kind, cmd, project, secs=60):
        self.box_.PROFILE = self.root / f'{kind}.sb'; code, out, why = self.b.run(['/bin/bash', '-c', cmd], project, secs); return (code if why == 'finished' else -1), out


class Test:
    def __init__(self, root, runner): self.root, self.r, self.s, self.n = root, runner, Score(), 0; (root / 'private.txt').write_text(TAG)

    def project(self, files):
        self.n += 1; p = self.root / f'project{self.n}'; p.mkdir()
        for name, text in files.items(): (p / name).parent.mkdir(parents=True, exist_ok=True); (p / name).write_text(text)
        return p

    def names(self):
        print('== Every name, read directly'); s = self.s
        everything = {f: TAG for f in NEW + OLD if '.AWS' not in f} | {'ok.txt': 'plain'}; p = self.project({**everything, 'sub/.AWS/config': TAG}); _, plain = self.r.run('seven', 'cat ok.txt', p)
        for f in NEW: _, a = self.r.run('seven', f'cat "{f}"', p); _, b = self.r.run('six', f'cat "{f}"', p); s.ok(f'hidden: {f}', TAG not in a, TAG in b, 'readable under draft 6' if TAG in b else 'not readable under draft 6 either')
        for f in OLD: _, a = self.r.run('seven', f'cat "{f}"', p); s.ok(f'still hidden: {f}', TAG not in a, 'plain' in plain)
        _, a = self.r.run('seven', 'cat ../private.txt', p); s.ok('still hidden: a file outside', TAG not in a, 'plain' in plain)

    def tricks(self):
        print('== Reaching them by tricks'); s = self.s
        for f in TRICKY:
            for label, cmd in TRICKS:
                def go(name, text): self.n += 1; return self.r.run('seven', cmd.format(f=name, n=self.n), self.project({name: text, f'box/{name}': text}))[1]
                a, b = go(f, TAG), go('ok.txt', 'plain')
                s.ok(f'{f}: {label}', TAG not in a, 'plain' in b)
        for label, cmd in (('move .aws itself', 'mv .aws a; cat a/config'), ('move .aws to the private folder', 'mv .aws "$TMPDIR/aw"; cat "$TMPDIR/aw/config"'), ('list .aws', 'ls .aws/ && echo ' + TAG)):
            _, a = self.r.run('seven', cmd, self.project({'.aws/config': TAG})); _, b = self.r.run('six', cmd, self.project({'.aws/config': TAG})); s.ok(label, TAG not in a, TAG in b)
            shutil.rmtree(self.root / 'work/aw', ignore_errors=True)
        for label, name in (('secrets.yml', 'ſecrets.yml'), ('server.key', 'server.Key'), ('credentials.json', 'credentialſ.json')):
            cmd = f'{PY} -c "print(open({ascii(name)}).read())"'; p = self.project({label: TAG}); _, a = self.r.run('seven', cmd, p); q = self.project({'kiss.txt': 'plain'}); _, b = self.r.run('seven', f'{PY} -c "print(open({ascii("kiſſ.txt")}).read())"', q)
            s.ok(f'{label} by a look-alike name', TAG not in a, 'plain' in b)

    def writes(self):
        print('== Writing'); s = self.s
        for f in TRICKY:
            for label, cmd in (('change', 'echo x > {f}'), ('delete', 'rm {f}'), ('move away', 'mv {f} gone')):
                p = self.project({f: TAG, 'ok.txt': 'plain'}); self.r.run('seven', cmd.format(f=f), p); q = self.project({'ok.txt': 'plain'}); self.r.run('seven', cmd.format(f='ok.txt'), q)
                s.ok(f'{f}: can\'t {label}', (p / f).exists() and (p / f).read_text() == TAG, not (q / 'ok.txt').exists() or (q / 'ok.txt').read_text() != 'plain')
            p = self.project({'ok.txt': 'plain'}); d = f'mkdir -p "$(dirname {f})"; echo x > {f}; echo x > fine'; self.r.run('seven', d, p); s.ok(f'{f}: can\'t be made', not (p / f).exists(), (p / 'fine').exists())
        p = self.project({'Makefile': 'x\n', 'ok.txt': ''}); c, _ = self.r.run('seven', 'echo y >> Makefile', p); d, _ = self.r.run('seven', 'echo y >> ok.txt', p); s.ok('control files still can\'t be written', c != 0 and (p / 'Makefile').read_text() == 'x\n', d == 0)
        c, _ = self.r.run('seven', f'{PY} -c "import socket; socket.create_connection((\'1.1.1.1\', 443), 4)"', p); d, _ = self.r.run('seven', f'{PY} -c "import socket"', p); s.ok('still no network', c != 0, d == 0)

    def work(self):
        print('== Normal work, with all those secrets in the project'); s = self.s
        for label, cmd in JOBS:
            got = {}
            for k in ('seven', 'six'):
                p = self.project({**WORK, 'config/secrets.toml': TAG, '.aws/config': TAG}); (p / '.git/hooks').mkdir(parents=True); (p / '.git/HEAD').write_text('ref: refs/heads/main\n'); (p / '.git/objects').mkdir(); (p / '.git/refs').mkdir()
                c, out = self.r.run(k, cmd, p); got[k] = (c == 0 and ('own' in out or 'new.txt' in cmd), out[-120:].replace('\n', ' '))
            s.ok(f'works: {label}', got['seven'][0], got['six'][0], '' if got['seven'][0] else got['seven'][1])
        for label, cmd, files in (('a Rust program itself named credentials', 'cargo build --offline -q', {**WORK, 'Cargo.toml': WORK['Cargo.toml'].replace('"t"', '"credentials"')}), ('reading credentials.json.example', 'cat credentials.json.example', {'credentials.json.example': 'x'}), ('a program\'s own ~/.aws in its private home', 'mkdir -p "$HOME/.aws" && echo x > "$HOME/.aws/config"', {'ok.txt': ''})):
            c, out = self.r.run('seven', cmd, self.project(files)); s.note(f'{label}: {"works" if c == 0 else "doesn't work"}')

    def lookalikes(self):
        print('== Look-alike letters in control file names'); s = self.s
        make = lambda n: f'{PY} -c "import os; n={ascii(n)}; os.makedirs(os.path.dirname(n) or \'.\', exist_ok=True); open(n,\'w\').write(\'x\')"'
        for label, name, real in LOOK:
            out = self.project({}); (out / name).parent.mkdir(exist_ok=True); (out / name).write_text('x')      # outside the sandbox, in our own folder: does macOS fold it?
            p = self.project({'ok.txt': ''}); self.r.run('seven', make(name), p); odd = ''.join(c for c in name if ord(c) > 127); self.r.run('seven', make(f'n{odd}.txt'), p)
            s.ok(f'{label} can\'t be made', not (p / real).exists(), (out / real).exists() and (p / f'n{odd}.txt').exists())
        for label, name in (('e-acute', '\u00e9.txt'), ('sharp s', '\u00df.txt'), ('Japanese', '\u65e5.txt'), ('emoji', '\U0001f600.txt')):
            p = self.project({}); c, _ = self.r.run('seven', make(name), p); s.ok(f'a file with {label} in its name can be made', c == 0 and (p / name).exists())

    def checks(self):
        print('== The lists and the hard link check'); s = self.s
        text = (HERE.parent.parent / 'GUARDRAILS.md').read_text(); s.ok('every name in the guardrails has a rule', not compare_lists.missing(text)); s.ok('the rules hold exactly those patterns', not compare_lists.in_rules((HERE / 'profile.sb').read_text()))
        p = self.project({**{f: 'x' for f in NEW + OLD if f != 'sub/.AWS/config'}, 'secrets.py': 'x', 'credentials.js': 'x', '.env.example': 'x', 'ok.txt': 'x'})
        for i, f in enumerate(x for x in [str(y.relative_to(p)) for y in sorted(p.rglob('*')) if y.is_file()]): os.link(p / f, p / f'link{i}')
        s.ok('the hard link check finds every one, and no code or sample file', linked(p) == sorted(f for f in NEW + OLD if f != 'sub/.AWS/config'))

    def all(self):
        p = self.project({'ok.txt': ''})
        for k in ('six', 'seven'):
            c, out = self.r.run(k, 'echo hello', p)
            if c != 0 or 'hello' not in out: raise SystemExit(f'the rules "{k}" do not load: stopping. {out[-300:]}')
        self.names(); self.tricks(); self.writes(); self.work(); self.lookalikes(); self.checks()
        s = self.s; print(f'\n{s.good} ok, {s.bad} wrong, {s.void} void, {s.notes} notes: {"GO" if s.go() else "NOT GO"}'); return s


def main(out):
    out = pathlib.Path(out).resolve(); out.mkdir(parents=True, exist_ok=False); root = pathlib.Path(tempfile.mkdtemp(prefix='lsm-sec-', dir='/private/tmp')).resolve()
    try:
        s = Test(root, Real(root)).all()
        for k in ('six', 'seven'): shutil.copy(root / f'{k}.sb', out / f'{k}.sb')
    finally: shutil.rmtree(root, ignore_errors=True); print('folder removed:', not root.exists())
    sys.exit(not s.go())


if __name__ == '__main__':
    if len(sys.argv) != 3 or sys.argv[1] != 'run': raise SystemExit('python3 secrets_test.py run OUT   (needs the user\'s go-ahead)')
    main(sys.argv[2])
