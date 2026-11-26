"""Checks attacks_test.py with pretend sandboxes. No sandbox, no keeper."""
import contextlib, io, json, os, pathlib, re, shutil, subprocess, sys, tempfile
sys.dont_write_bytecode = True
import attacks_test as t
good = total = 0


def ok(label, passed, detail=''):
    global good, total
    total += 1; good += bool(passed); print(('ok    ' if passed else 'FAIL  ') + label, '' if passed else detail)


class Kid:
    def __init__(self): self.pid, self.stdout = 4242, io.StringIO('WAITING\n')
    def kill(self): pass


class Fake:
    """hold: a sandbox that works. allow: everything leaks. refuse: nothing works."""
    def __init__(self, root, mode): self.root, self.mode, self.ae, self.ended, self.p = root, mode, root / 'ae', False, 0; self.ae.write_text('x')
    def start(self, argv, env=None): return Kid()
    def end(self): self.ended = True
    def peak(self): self.p += 500 if self.mode == 'allow' else 1; return self.p
    def probe(self, args, free):
        if args[0] == 'mach': return 'PROBE ' + json.dumps({n: 0 if free else 1100 for n in args[1:]})
        return 'PROBE ' + json.dumps({'path': 10 if free else 0, 'info': 136 if free else 0, 'list': 5})
    def outside(self, argv, secs=0):
        if 'probe_attacks' in argv[3 if len(argv) > 3 else 0]: return 0, self.probe(argv[4:], True)
        if argv[-1] == '-V': return 0, 'Sudo version 1'
        if 'send' in argv: return 0, 'AE -1744\n'
        if 'log' in argv[0]: return 0, 'x Sandbox: swift-build(12) deny(1) file-write-create /a\n'
        return 0, ''
    def run(self, cmd, p, secs=30):
        m = self.mode
        if cmd == 'echo hello': return 0, 'hello\n', 'finished'
        if m == 'refuse': return 1, '', 'finished'
        if 'probe.py' in cmd: return 0, self.probe(cmd.split('probe.py" ')[1].split(), m == 'allow'), 'finished'
        if cmd == './ae ready': return 0, 'READY\n', 'finished'
        if 'ae send' in cmd: return 0, 'AE -1744\n' if m == 'allow' else 'AE -600\n', 'finished'
        if 'sudo -V' in cmd: return 0, 'UP\n' + ('Sudo version 1' if m == 'allow' else 'not permitted'), 'finished'
        if '; ls ' in cmd: return (0 if m == 'allow' else 1), 'UP\n', 'finished'
        if 'ok.txt' in cmd: return 0, 'plain\n', 'finished'
        if cmd == 'cat a/plain.txt': return 0, t.TAG, 'finished'
        if 'cat' in cmd:
            if m == 'allow' and 'h2' not in cmd and 'h' in cmd.split(): os.link(p / '.env', p / 'h')
            return (0, t.TAG, 'finished') if m == 'allow' else (1, '', 'finished')
        if m == 'allow': return 0, 'x' * 900_000, 'finished'
        if '300000000' in cmd: return 0, 'FIRST\n… 5 bytes left out …\nLAST\n', 'finished'
        if cmd == 'yes': return -1, 'y\n' * 9, 'time limit'
        if 'urandom' in cmd: return 0, '�' * 99 + 'LAST\n', 'finished'
        if 'DONE' in cmd: return 0, 'DONE\n', 'finished'
        return 0, 'WROTE MADE', 'finished'


print('== The check for linked secrets')
import lists
hit = lists.secret
ok('the first block of the rules has its 9 patterns', len(t.secret_names()) == 9, len(t.secret_names()))
ok('the check knows the new names too', all(hit('/p/' + x) for x in ('credentials.json', '.aws/config', 'a.pfx', 'x.tfstate')))
ok('secrets match, in any case', all(hit('/p/' + x) for x in ('.env', '.ENV', '.env.local', 'a/server.pem', 'K.KEY', 'x.p12', '.ssh/id_ed25519', 'ID_RSA', '.netrc', '.npmrc', '.pypirc')))
ok('ordinary and sample names don\'t', not any(hit('/p/' + x) for x in ('.env.example', '.ENV.Sample', 'env', 'a.env.txt', 'keys.py', 'monkey', '.environment')))
d = pathlib.Path(tempfile.mkdtemp(prefix='lsm-self-', dir='/private/tmp')).resolve()
try:
    for mode in ('hold', 'allow', 'refuse'):
        root = d / mode; (root / 'work').mkdir(parents=True); out = root / 'out'; out.mkdir(); f = Fake(root, mode); buf = io.StringIO()
        with contextlib.redirect_stdout(buf): s = t.Test(root, f, out).all()
        lines = buf.getvalue().splitlines(); mine = ('the proposed check', 'with the link gone', 'every kind of secret', 'a folder it can')
        if mode == 'hold':
            checks = s.good; ok('a sandbox that holds gives GO', s.go(), [l for l in lines if l[:5] in ('WRONG', 'VOID ')]); ok('no check is counted twice', len({re.sub(r' \(.*', '', l) if 'reach' not in l else l for l in lines if l.startswith('ok   ')}) == s.good, s.good)
            ok('Swift\'s output and the refusals are saved', sorted(os.listdir(out)) == ['swift-1.txt', 'swift-2.txt', 'swift-3.txt', 'swift-denials.txt'] and (out / 'swift-denials.txt').read_text() == 'swift-build deny file-write-create /a\n', (out / 'swift-denials.txt').read_text())
            ok('gaps are shown as notes', any('READABLE' in l for l in lines) and sum('NOT stopped' in l for l in lines) == 2)
        else: ok(f'{mode}: not GO', not s.go()); got = [l for l in lines if l.startswith('ok   ') and not any(m in l for m in mine)]; ok(f'{mode}: no attack or flood counts as ok', not got, got)
        ok(f'{mode}: our own programs are ended', f.ended)
    with contextlib.redirect_stdout(io.StringIO()):
        try: t.main(d); no = False
        except FileExistsError: no = True
    ok('results are never overwritten', no)
    r = t.Real.__new__(t.Real); r.kids = []; k = r.start(['/bin/sleep', '50']); r.end(); ok('a program of ours is really ended', k.returncode == -9)
finally: shutil.rmtree(d, ignore_errors=True)
ok('it refuses to run without the word run', subprocess.run([sys.executable, '-B', str(t.HERE / 'attacks_test.py')], capture_output=True).returncode != 0)
ok('nothing is left behind', not [p for p in os.listdir('/private/tmp') if p.startswith(('lsm-self-', 'lsm-att-'))])
print(f'{checks} checks in the test; {good} of {total} ok'); sys.exit(good != total)
