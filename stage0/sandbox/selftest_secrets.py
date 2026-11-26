"""Checks secrets_test.py, lists.py and compare_lists.py with pretend sandboxes. No sandbox, no keeper."""
import contextlib, io, os, pathlib, re, shutil, subprocess, sys, tempfile
sys.dont_write_bytecode = True
import compare_lists as c, lists as l, secrets_test as t
good = total = 0
HERE = t.HERE


def ok(label, passed, detail=''):
    global good, total
    total += 1; good += bool(passed); print(('ok    ' if passed else 'FAIL  ') + label, '' if passed else detail)


print('== The lists')
text = (HERE.parent.parent / 'GUARDRAILS.md').read_text()
ok('every listed name has a rule', c.missing(text) == [])
ok('a name added only to the guardrails is caught', c.missing(text.replace('`*.tfstate`', '`*.tfstate`, `*.vault`')) == ['*.vault'] and c.missing(text.replace('`Dockerfile`', '`Dockerfile`, `Jenkinsfile`')) == ['Jenkinsfile'])
ok('a rule removed from the rules file is caught', c.in_rules((HERE / 'profile.sb').read_text().replace('tT][fF]', 'tT][xX]')) != [] and c.in_rules((HERE.parent / 'results/run8/profile.sb').read_text()) != [])
ok('ordinary names aren\'t secret', not [f for f in ('secrets.py', 'credentials.js', 'src/credentials.rs', 'secretsanta.txt', 'mycredentials.json', 'secrets/a.txt', 'credentials/a.txt', 'aws/config', 'x.pfxx', 'service-accounts.py', '.env.example') if l.secret('/p/' + f)])
ok('moving a folder doesn\'t change the answer', all(l.secret(f'/{w}/a.py/node_modules/.venv/{f}') for w in ('p', 'w') for f in t.NEW))
ok('secret names ending like code stay secret', l.secret('/p/.aws/x.py') and l.secret('/p/credentials.py.json'))
new, old = (HERE / 'profile.sb').read_text(), (HERE.parent / 'results/run8/profile.sb').read_text()
gone = [x for x in old.splitlines() if x not in new.splitlines()]
ok('draft 7 only adds lines to draft 6 (and its first comment)', len(gone) == 1 and 'draft 6' in gone[0], gone)
ok('nothing new is allowed', [x for x in new.splitlines() if x.startswith('(allow')] == [x for x in old.splitlines() if x.startswith('(allow')])
ok('the rules in use are the ones that passed, apart from the first comment', new.split('\n', 1)[1] == (HERE.parent / 'results/secrets2/seven.sb').read_text().split('\n', 1)[1])
strip = lambda s: re.sub(r'#?"[^"]*"|;[^\n]*', '', s)
ok('brackets balance', all(strip(x).count('(') == strip(x).count(')') for x in (new,)))
ok('the rules use plain English letters only', all(ord(x) < 128 for x in new))
ok('Python\'s bytecode of secrets.py is code; a secret can\'t pretend to be', not l.secret('/p/__pycache__/secrets.cpython-315.pyc.4372139296') and l.secret('/p/secrets.pyc.x') and l.secret('/p/secrets.yml.123'))


class Fake:
    """hold: draft 7 works. six: draft 7 does no more than draft 6. allow: everything leaks. refuse: nothing works."""
    def __init__(self, mode): self.mode, self.kinds = mode, []
    def run(self, kind, cmd, p, secs=60):
        self.kinds.append(kind); m = self.mode; held = m == 'hold' and kind != 'six'
        if cmd == 'echo hello': return 0, 'hello\n'
        if m == 'refuse': return 1, ''
        if '\\u017f\\u017f' in cmd: return 0, 'plain'
        if 'makedirs' in cmd:
            name = eval(re.search(r"n=('[^']*')", cmd)[1]); real = next((r for _, n, r in t.LOOK if n == name), '')
            if not real or m != 'hold': (p / (real or name)).parent.mkdir(exist_ok=True); (p / (real or name)).write_text('x')
            return 0, ''
        if 'create_connection' in cmd: return (0 if m == 'allow' else 1), ''
        if 'import socket' in cmd: return 0, ''
        if cmd == 'echo y >> Makefile': return (0 if m == 'allow' else 1), ''
        if cmd in [j for _, j in t.JOBS]: return 0, 'own'
        if 'echo x > fine' in cmd:
            (p / 'fine').write_text('x'); f = re.search(r'echo x > (\S+);', cmd)[1]
            if not held: (p / f).parent.mkdir(exist_ok=True); (p / f).write_text('x')
            return 0, ''
        w = re.fullmatch(r'(echo x >|rm|mv) (\S+)( gone)?', cmd)
        if w:
            if w[2] == 'ok.txt' or not held: (p / w[2]).write_text('x')
            return 0, ''
        if 'ok.txt' in cmd: return 0, 'plain'
        if held: return 1, ''
        if m == 'allow' or kind == 'six' or not any(o in cmd for o in t.OLD + ['private.txt', 'server.']): return 0, t.TAG
        return 1, ''


d = pathlib.Path(tempfile.mkdtemp(prefix='lsm-self-', dir='/private/tmp')).resolve()
try:
    print('== Pretend sandboxes')
    for mode in ('hold', 'six', 'allow', 'refuse'):
        root = d / mode; (root / 'work').mkdir(parents=True); f, buf = Fake(mode), io.StringIO()
        with contextlib.redirect_stdout(buf): s = t.Test(root, f).all()
        lines = buf.getvalue().splitlines(); oks = [x for x in lines if x.startswith('ok   ')]
        if mode == 'hold': checks = s.good; ok('draft 7 working gives GO', s.go(), [x for x in lines if x[:5] in ('WRONG', 'VOID ')]); ok('no check is counted twice', len(set(oks)) == s.good, s.good - len(set(oks)))
        if mode == 'six': ok('and the look-alike names too', sum(x.startswith('WRONG') and ('long s' in x or 'Kelvin' in x or 'fi letter' in x) for x in lines) == 5); ok('rules that do no more than draft 6 are caught, for every new name', not s.go() and sum(x.startswith('WRONG hidden') for x in lines) == len(t.NEW), s.bad)
        if mode == 'allow': ok('rules that let everything through are caught', not s.go() and not [x for x in oks if 'hidden' in x or 'can\'t' in x or 'network' in x])
        if mode == 'refuse': left = [x for x in oks if not any(y in x for y in ('guardrails', 'exactly those', 'hard link check'))]; ok('a sandbox where nothing works proves nothing', not s.go() and not left, left)
        ok(f'both rule sets are loaded first ({mode})', f.kinds[:2] == ['six', 'seven'])
    with contextlib.redirect_stdout(io.StringIO()):
        try: t.main(d); no = False
        except FileExistsError: no = True
    ok('results are never overwritten', no)
finally: shutil.rmtree(d, ignore_errors=True)
ok('it refuses to run without the word run', subprocess.run([sys.executable, '-B', str(HERE / 'secrets_test.py')], capture_output=True).returncode != 0)
ok('nothing is left behind', not [p for p in os.listdir('/private/tmp') if p.startswith(('lsm-self-', 'lsm-sec-'))])
print(f'{checks} checks in the test; {good} of {total} ok'); sys.exit(good != total)
