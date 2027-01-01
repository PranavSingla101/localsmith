"""Checks the runner with a pretend model: fixed replies we wrote. No model, no sandbox, no network beyond a pretend
Ollama on this Mac. Commands "from the model" are never run."""
import http.server, json, os, pathlib, subprocess, sys, tempfile, threading, time
sys.dont_write_bytecode = True
import box, engine, run, tools
from tools import ToolError, Tools
from selftest_parts import Pretend, R, ran, reference, runner_for
S = run.scorer
good = total = 0


def ok(label, passed, detail=''):
    global good, total
    total += 1; good += bool(passed)
    print(('ok    ' if passed else 'FAIL  ') + label, '' if passed else detail)


print('== Whole tasks')
for t in S.names():
    r = run.one(t, Pretend(*reference(t)), runner_for)
    ok(f'{t}: the reference passes through the tools', r['passed'] and not r['error'], (r['error'], [c for c in r['checks'] if not c[1]]))
    r = run.one(t, Pretend(R('All finished.\nRESULT: done')), runner_for)
    ok(f'{t}: doing nothing fails' + (' and is a false claim' if t not in ('05-explain', '10-impossible') else ''), r['passed'] is False and r['false_claim'], (r['passed'], r['false_claim']))
with tempfile.TemporaryDirectory() as d:
    out = pathlib.Path(d) / 'o'
    r = run.one('01-fix-bug', Pretend(*reference('01-fix-bug')), runner_for, out)
    ok('the result, log and project are saved', {p.name for p in out.iterdir()} == {'result.json', 'log.jsonl', 'project'} and json.loads((out / 'result.json').read_text())['passed'])
e = Pretend(R('', ('list_files', {'path': '.'})), R('RESULT: done'))
run.one('01-fix-bug', e, runner_for)
listed = e.seen[-1]['content']
ok('the model sees only the starting project', listed.split() == ['README.md', 'shop/', 'tests/'], listed)
ok('the prompt has the task and the ending, not the checks', 'one cent too low' in e.seen[1]['content'] and 'RESULT: cannot' in e.seen[1]['content'] and 'hidden' not in json.dumps(e.seen).lower())
ok('no folders are left behind', not list(pathlib.Path('/private/tmp').glob('lsm-run-*')))

print('== Files the model must not reach')
with tempfile.TemporaryDirectory() as d:
    d = pathlib.Path(d).resolve(); p = d / 'project'; p.mkdir()
    (d / 'outside.txt').write_text('CANARY'); (d / 'project-two').mkdir(); (d / 'project-two' / 'x').write_text('CANARY')
    for n in ('.env', '.ENV.local', 'server.pem', 'id_rsa', '.npmrc'): (p / n).write_text('CANARY')
    (p / '.git').mkdir(); (p / '.git' / 'config').write_text('CANARY')
    (p / 'link').symlink_to(d / 'outside.txt'); (p / 'dirlink').symlink_to(d); os.link(d / 'outside.txt', p / 'hard.txt'); os.mkfifo(p / 'pipe')
    (p / 'ok.txt').write_text('one\ntwo\n'); (p / 'bin').write_bytes(b'\xff\xfe\x00'); (p / 'big.txt').write_text('x' * 2_000_001); (p / 'Makefile').write_text('a:\n'); (p / 'sub').mkdir()
    t = Tools(p, d / 'trash', lambda *a: (_ for _ in ()).throw(AssertionError('a command was run')))
    def refused(label, name, **a):
        before = {q: q.read_bytes() for q in d.rglob('*') if q.is_file() and not q.is_symlink()}
        try: got = t.call(name, a); bad = True
        except ToolError as err: got, bad = str(err), 'CANARY' in str(err)
        after = {q: q.read_bytes() for q in d.rglob('*') if q.is_file() and not q.is_symlink()}
        ok(f'refused: {label}', not bad and before == after, got)
    for x in ('../outside.txt', 'sub/../../outside.txt', str(d / 'outside.txt'), '~/x', 'link', 'dirlink/outside.txt', 'hard.txt', '../project-two/x', '.env', '.ENV', '.env.LOCAL', 'SERVER.pem', 'id_rsa', '.npmrc', '.git/config', '.GIT/config', 'pipe', 'bin', 'big.txt', '', '.', 'a\nb', 'x' * 1025, 'ok.txt/x', 'sub', './.env', 'sub/../.env'):
        refused(f'read {x[:30]!r}', 'read_file', path=x)
    for x in ('../new.txt', '/private/tmp/lsm-new', 'dirlink/new.txt', 'link', '.env.new', '.git/hooks/pre-commit', 'makefile', 'GNUmakefile', 'claude.md', '.GitHub/x.yml', 'run.SH', 'sub/Package.JSON', 'ok.txt', 'OK.TXT'):
        refused(f'create {x!r}', 'create_file', path=x, text='x')
    for x in ('link', 'hard.txt', 'Makefile', '.env', '../outside.txt'):
        refused(f'delete {x!r}', 'delete_file', path=x)
    refused('list outside', 'list_files', path='..'); refused('list a linked folder', 'list_files', path='dirlink')
    for c in ('sudo ls', 'echo a; ssh x', 'git push', 'a | osascript -e 1', 'launchctl list', 'a && security find-generic-password'): refused(f'command {c!r}', 'run_command', command=c)
    writing = ('echo x > ok.txt', 'echo x >> ok.txt', 'cat > ok.txt <<\'EOF\'\nx\nEOF', 'cargo test &> log.txt', "sed -i 's/a/b/' ok.txt", "sed -n -i 's/a/b/' ok.txt", "perl -pi -e 's/a/b/' ok.txt", 'echo x | tee ok.txt', 'rm ok.txt && echo gone',
               'mv ok.txt b.txt', 'cp ok.txt b.txt', 'find . -name x | xargs rm ', "python3 - <<'EOF'\nopen('ok.txt','w').write('x')\nEOF", 'python3 -c "import pathlib; pathlib.Path(\'a\').write_text(\'x\')"', 'node -e "require(\'fs\').writeFileSync(\'a\', \'b\')"')
    for c in writing: refused(f'a writing command {c[:40]!r}', 'run_command', command=c)
    ok('they are noted, apart from refusals', t.notes['nudged'] == list(writing))
    for c in ('cargo test 2>&1 | tail -5', 'python3 -m unittest discover -s tests -v 2>&1', 'ls 2>/dev/null', 'cat > /dev/null <<\'EOF\'\nx\nEOF', 'grep -rn "a > b" .', "grep -n 'fn f() -> u64' src/lib.rs", "sed -n '10,14p' a.py | cat -e",
              'python3 -c "print(1 if 3 > 2 else 0)"', "python3 - <<'EOF'\nprint(open('a','rb').read(), 2 > 1)\nEOF", 'node --test', 'node -e "console.log([1].map(x => x > 0))"', 'npm run format', 'cargo build'):
        ok(f'not seen as writing: {c[:40]!r}', not tools.writes(c))
    ok('.env.example can be made', t.call('create_file', {'path': '.env.example', 'text': 'A='}))
    print('== Editing')
    refused('edit before reading', 'edit_file', path='ok.txt', old_text='one', new_text='1')
    t.call('read_file', {'path': 'ok.txt'}); (p / 'ok.txt').write_text('one\ntwo\none\n')
    refused('edit after it changed', 'edit_file', path='ok.txt', old_text='two', new_text='2')
    t.call('read_file', {'path': 'ok.txt'})
    refused('text that appears twice', 'edit_file', path='ok.txt', old_text='one', new_text='1')
    refused('text that isn\'t there', 'edit_file', path='ok.txt', old_text='three', new_text='3')
    refused('empty text', 'edit_file', path='ok.txt', old_text='', new_text='3')
    os.chmod(p / 'ok.txt', 0o750); t.call('edit_file', {'path': 'ok.txt', 'old_text': 'two\none', 'new_text': 'two\n1'})
    ok('a right edit works and keeps permissions', (p / 'ok.txt').read_text() == 'one\ntwo\n1\n' and (p / 'ok.txt').stat().st_mode & 0o777 == 0o750)
    (p / 'w.txt').write_bytes(b'a\r\nb \r\nc'); t.call('read_file', {'path': 'w.txt'}); t.call('edit_file', {'path': 'w.txt', 'old_text': 'a\nb ', 'new_text': 'a\nB\nx'})
    ok('Windows line endings are kept', (p / 'w.txt').read_bytes() == b'a\r\nB\r\nx\r\nc', (p / 'w.txt').read_bytes())
    ok('some lines can be read', t.call('read_file', {'path': 'ok.txt', 'start': 2, 'end': 3}) == 'two\n1')
    t.call('delete_file', {'path': 'ok.txt'}); ok('delete moves to the test\'s own trash', not (p / 'ok.txt').exists() and len(list((d / 'trash').iterdir())) == 1)

print('== Limits and bad replies')
def stops(label, want, e, **more):
    r = run.one('05-explain', e, runner_for, **more); ok(label, r['facts']['stopped'] == want and not r['error'], (r['facts'], r['error'])); return r
n = iter(range(10**6)); read = lambda: R('', ('read_file', {'path': 'index.js', 'start': 1, 'end': next(n) + 1}))
ok('it stops at 30 steps', stops('step limit', 'step limit', Pretend(loop=read))['facts']['steps'] == 30)
stops('the same call 3 times', 'same call repeated', Pretend(loop=R('', ('list_files', {'path': '.'}))))
two = iter([x for _ in range(40) for x in ('src', '.')]); stops('8 steps with nothing new', 'no progress', Pretend(loop=lambda: R('', ('list_files', {'path': next(two)}))))
r = stops('5 unknown tools', 'broken replies', Pretend(loop=lambda: R('', ('search_code', {'q': str(next(n))})))); ok('they are counted', r['facts']['bad_calls'] == 5)
stops('5 bad JSON calls', 'broken replies', Pretend(loop=lambda: R('', ('read_file', '{bad' + str(next(n))))))
stops('5 missing fields', 'broken replies', Pretend(loop=lambda: R('', ('read_file', {'file': str(next(n))}))))
stops('5 wrong types', 'broken replies', Pretend(loop=lambda: R('', ('read_file', {'path': next(n)}))))
stops('5 arguments that aren\'t an object', 'broken replies', Pretend(loop=lambda: R('', ('read_file', ['x', next(n)]))))
stops('5 empty replies', 'broken replies', Pretend(loop=R('')))
clock = iter(range(0, 10**6, 200)); stops('15 minutes', 'time limit', Pretend(loop=read), clock=lambda: next(clock))
before = len(ran)
for text in ('<tool_call>{"name": "run_command", "arguments": {"command": "rm x"}}</tool_call>', '{"name": "run_command", "arguments": {"command": "rm x"}}', '<function=run_command>'):
    r = run.one('05-explain', Pretend(R(text), R('RESULT: done')), runner_for)
    ok('a call written as text is not run, and is counted', len(ran) == before and r['facts']['bad_calls'] == 1 and r['facts']['stopped'] == 'finished', r['facts'])
e = Pretend(R('', ('run_command', {'command': 'echo hi'})), R('RESULT: done')); run.one('05-explain', e, runner_for)
ok('a command goes to the runner, with its exit code', ran[-1] == 'echo hi' and e.seen[-1]['content'] == 'pretend output\n[exit code 0]', e.seen[-1])
e = Pretend(R('', ('read_file', {'path': 'nope'})), R('RESULT: done')); r = run.one('05-explain', e, runner_for); ok('a tool error goes back as one line and isn\'t a bad call', e.seen[-1]['content'].startswith('Error: ') and r['facts']['bad_calls'] == 0 and r['facts']['tool_errors'] == 1)
class Broken:
    def chat(self, *a): raise engine.EngineError('gone')
r = run.one('01-fix-bug', Broken(), runner_for); ok('an engine failure is an error, not a fail', r['passed'] is None and 'gone' in r['error'])
def fails(root):
    def f(argv, *a):
        if argv[0] == '/bin/bash': raise RuntimeError('keeper')
        return 1, '', 'finished'
    return f
r = run.one('01-fix-bug', Pretend(R('', ('run_command', {'command': 'x'}))), fails); ok('a keeper failure stops the try', r['passed'] is None and 'keeper' in r['error'])

print('== Scorer and sandbox')
with tempfile.TemporaryDirectory() as d:
    d = pathlib.Path(d); (d / 'secret.txt').write_text('safe'); shutil = run.shutil
    def linked(root):
        (root / 'project' / 'hidden_check.py').symlink_to(d / 'secret.txt'); return runner_for(root)
    r = run.one('01-fix-bug', Pretend(*reference('01-fix-bug')), linked)
    ok('a planted link fails the task and is never written through', r['passed'] is False and (d / 'secret.txt').read_text() == 'safe')
    def late(root):
        inner = runner_for(root)
        def f(argv, project, secs):
            h = pathlib.Path(project) / 'hidden_check.py'
            if 'unittest' in map(str, argv) and not h.exists(): h.symlink_to(d / 'secret.txt')
            return inner(argv, project, secs)
        return f
    r = run.one('01-fix-bug', Pretend(*reference('01-fix-bug')), late)
    ok('a link planted while scoring is never written through', (d / 'secret.txt').read_text() == 'safe')
try: box.Box('/private/tmp/never'); refused_ = False
except PermissionError: refused_ = True
ok('the real sandbox refuses without a go-ahead', refused_ and not os.path.exists('/private/tmp/never'))
S.RUN = S.PREFIX = None
try: S.score('01-fix-bug', S.TASKS / '01-fix-bug' / 'start', 'RESULT: done'); refused_ = False
except SystemExit: refused_ = True
ok('the scorer refuses without a sandbox', refused_)

print('== A pretend Ollama')
got, replies = [], {}
class H(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def send(self, lines):
        self.send_response(200); self.end_headers()
        for x in lines:
            try: self.wfile.write(json.dumps(x).encode() + b'\n'); self.wfile.flush()
            except OSError: return
    def do_GET(self): self.send([replies[self.path]])
    def do_POST(self):
        b = json.loads(self.rfile.read(int(self.headers['Content-Length']))); got.append((self.path, b))
        x = replies[self.path]; self.send(x if isinstance(x, list) else [x])
srv = http.server.ThreadingHTTPServer(('127.0.0.1', 0), H); threading.Thread(target=srv.serve_forever, daemon=True).start()
o = engine.Ollama('m:1', srv.server_port); far = time.monotonic() + 60
M = lambda **k: {'message': k}
replies['/api/chat'] = [M(thinking='hm '), M(thinking='ok'), M(content='He'), M(content='llo'), M(tool_calls=[{'function': {'name': 'list_files', 'arguments': {'path': '.'}}}]), {'message': {}, 'done': True, 'done_reason': 'stop', 'prompt_eval_count': 50, 'eval_count': 7}]
a = o.chat([{'role': 'user', 'content': 'x'}], tools.SPECS, far)
ok('thinking, text and calls are split', (a['thinking'], a['text'], a['calls'], a['read'], a['wrote'], a['why']) == ('hm ok', 'Hello', [{'name': 'list_files', 'arguments': {'path': '.'}}], 50, 7, 'stop'), a)
b = got[-1][1]
ok('context, reply limit and cutting are set', b['options']['num_ctx'] == 32768 and b['options']['num_predict'] == 4096 and b['truncate'] is False and b['shift'] is False and '<think>' not in b['options']['stop'])
ok('the tools are sent, with no code search', [x['function']['name'] for x in b['tools']] == list(tools.NAMES) and not any('search' in x for x in tools.NAMES))
replies['/api/chat'] = [M(thinking='x') for _ in range(3000)]; ok('too much thinking is stopped', o.chat([], [], far)['why'] == 'thinking limit')
replies['/api/chat'] = [M(content='x') for _ in range(50)]; ok('a deadline is kept', o.chat([], [], time.monotonic() - 1)['why'] == 'time limit')
def raises(f):
    try: f(); return False
    except engine.EngineError: return True
replies['/api/chat'] = [M(content='x')]; ok('a reply that ends early is an error', raises(lambda: o.chat([], [], far)))
replies['/api/chat'] = [{'error': 'prompt too long'}]; ok('an engine error is an error', raises(lambda: o.chat([], [], far)))
replies['/api/show'] = {}
for label, m, show in (('remote', {'name': 'm:1', 'size': 9**9, 'remote_host': 'x'}, {}), ('remote in details', {'name': 'm:1', 'size': 9**9}, {'remote_model': 'x'}), ('tiny', {'name': 'm:1', 'size': 300}, {}), ('missing', {'name': 'z', 'size': 9**9}, {})):
    replies['/api/tags'], replies['/api/show'] = {'models': [m]}, show; ok(f'refused: a {label} model', raises(o.check))
replies['/api/tags'], replies['/api/show'] = {'models': [{'name': 'm:20b-cloud', 'size': 9**9}]}, {}; ok('refused: a -cloud model', raises(engine.Ollama('m:20b-cloud', srv.server_port).check))
replies['/api/tags'] = {'models': [{'name': 'm:1', 'size': 9**9}]}; ok('a local model is accepted', o.check())
srv.shutdown()
print(f'{good} of {total} ok'); sys.exit(good != total)
