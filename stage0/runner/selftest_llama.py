"""Checks the Inkling engine part with a pretend llama-server of ours. No model, no sandbox, no llama-server."""
import json, os, pathlib, socketserver, sys, threading, time, http.server
sys.dont_write_bytecode = True
import engine_llama as el, run
from engine import EngineError
from selftest_parts import S, runner_for
good = total = 0


def ok(label, passed, detail=''):
    global good, total
    total += 1; good += bool(passed)
    print(('ok    ' if passed else 'FAIL  ') + label, '' if passed else detail)


class State:
    ctx, ready_after, replies, got, health, cut = 32768, 0, [], [], 0, False


def sse(*chunks, usage=True, done=True):
    out = [b': ping\n\n']
    for c in chunks: out.append(b'data: ' + json.dumps(c).encode() + b'\n\n')
    if usage: out.append(b'data: ' + json.dumps({'choices': [], 'usage': {'prompt_tokens': 70, 'completion_tokens': 9}, 'timings': {'cache_n': 60}}).encode() + b'\n\n')
    if done: out.append(b'data: [DONE]\n\n')
    return out


def D(finish=None, **delta): return {'choices': [{'index': 0, 'delta': delta, 'finish_reason': finish}]}


class Pretend:
    """Stands in for the keeper and the engine: a web server on the private socket."""
    def __init__(self, llama, st):
        key = llama.key.read_text().strip(); self.key_mode = llama.key.stat().st_mode & 0o777; self.ended = threading.Event(); outer = self
        class H(http.server.BaseHTTPRequestHandler):
            def log_message(self, *a): pass
            def address_string(self): return 'socket'
            def reply(self, code, *parts):
                self.send_response(code); self.end_headers()
                for p in parts:
                    try: self.wfile.write(p); self.wfile.flush()
                    except OSError: return
            def allowed(self):
                if self.headers.get('Authorization') == 'Bearer ' + key: return True
                self.reply(401, b'{}'); return False
            def do_GET(self):
                if not self.allowed(): return
                if self.path == '/health':
                    st.health += 1; self.reply(200 if st.health > st.ready_after else 503, b'{"status":"ok"}'); return
                self.reply(200, json.dumps({'default_generation_settings': {'n_ctx': st.ctx}}).encode())
            def do_POST(self):
                body = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
                if not self.allowed(): return
                st.got.append(body); r = st.replies.pop(0) if st.replies else sse(D(content='OK'), D('stop'))
                self.reply(*r) if isinstance(r, tuple) else self.reply(200, *r)
        class Srv(socketserver.ThreadingMixIn, socketserver.UnixStreamServer): daemon_threads = True
        self.srv = Srv(str(llama.sock), H); threading.Thread(target=self.srv.serve_forever, daemon=True).start()
        self.stdout = None
        class In:
            def close(self_): outer.srv.shutdown(); outer.srv.server_close(); outer.ended.set()
        self.stdin = In()
    def poll(self): return None
    def wait(self, t): assert self.ended.is_set()


def make(**kw):
    st = State(); st.replies, st.got, st.health = [], [], 0
    for k in list(kw):
        if hasattr(st, k): setattr(st, k, kw.pop(k))
    l = el.Llama(**kw); l.launch = lambda: setattr(l, 'fake', Pretend(l, st)) or l.fake
    return l, st


def raises(f, text=''):
    try: f(); return False
    except EngineError as e: return text in str(e)


print('== Starting and stopping')
try: el.Llama().load(); no = False
except PermissionError: no = True
ok('the real engine refuses without a go-ahead', no and not list(pathlib.Path('/private/tmp').glob('lsm-eng-*')))
l, st = make(ready_after=3); info = l.load()
ok('it waits until ready, checks the context and tests a reply', info == {'context': 32768, 'test': 'OK', 'wrote': 9} and st.health == 4, info)
ok('the key file was private, and is removed once ready', l.fake.key_mode == 0o600 and not l.key.exists())
ok('the socket path is short enough', len(str(l.sock)) <= 103)
ok('the engine\'s own timings are kept', l.timings == [{'cache_n': 60}], l.timings)
root = l.root; l.unload()
ok('unloading ends it and removes its folder', l.fake.ended.is_set() and not root.exists() and l.proc is None)
l, st = make(ctx=8192); ok('a wrong context is refused, and everything is cleaned up', raises(l.load, 'the context is 8192') and l.root is None and l.fake.ended.is_set())
l, st = make(); l.load(); l.token = 'wrong'; ok('a wrong key is refused', raises(lambda: l.get('/props'), '401')); l.unload()
class Dead:
    stdout = None; stdin = None
    def poll(self): return 1
    def wait(self, t): pass
l = el.Llama(); l.launch = lambda: Dead(); ok('an engine that stops at once is an error', raises(l.load, 'the engine stopped'))

print('== The command it would run')
l, st = make(); l.check(); l.load(); c = l.command(); j = ' '.join(c); a = c[c.index(str(el.ENGINE / 'llama-server')):]
ok('the keeper, then the sandbox, then the engine', c[0].endswith('/keeper') and c[8] == 'sandbox-exec' and c.index('sandbox-exec') < c.index(a[0]) and 'engine.sb' in j)
for flag, want in (('--ctx-size', '32768'), ('--parallel', '1'), ('--fit', 'off'), ('--cache-ram', '0'), ('--ctx-checkpoints', '2'), ('--batch-size', '512'), ('--reasoning-budget', '2048'), ('--spec-type', 'draft-dspark'), ('--host', str(l.sock))):
    ok(f'{flag} {want[-20:]}', a[a.index(flag) + 1] == want)
ok('offline, no web page, no monitoring', {'--offline', '--no-ui', '--no-slots'} <= set(a))
ok('none of the forbidden options', not any(x in ' '.join(a) + ' ' for x in el.NEVER), [x for x in el.NEVER if x in ' '.join(a) + ' '])
ok('the key itself is not in the command', l.token not in j)
ok('real files, not links', not l.file.is_symlink() and not l.draft.is_symlink() and l.file.is_file())
l.unload()
l, st = make(draft=False); l.check(); ok('without its helper, no helper options', l.draft is None and '--spec-type' not in el.arguments('p', l.file, None, 's', 'k'))
keep = el.TRUSTED; el.TRUSTED = 'x'; ok('a changed engine is refused', raises(el.Llama().check, 'changed')); el.TRUSTED = keep
rules = (el.HERE / 'engine.sb').read_text()
ok('the rules deny all network but its own socket', rules.count('(allow network') == 2 and rules.count('(literal (param "SOCK"))') == 2 and '(deny network*)' in rules)
ok('every parameter in the rules is given', {p.split('"')[0] for p in rules.split('(param "')[1:]} == {x.split('=')[0] for x in c if '=' in x and c[c.index(x) - 1] == '-D'})

print('== Replies')
l, st = make(); l.load(); far = time.monotonic() + 60; st.got.clear()
tools = run.SPECS
st.replies = [sse(D(reasoning_content='hm '), D(reasoning_content='ok'), D(content='Hi'), D(tool_calls=[{'index': 0, 'id': 'a', 'function': {'name': 'read_file', 'arguments': '{"pa'}}]), D(tool_calls=[{'index': 0, 'function': {'arguments': 'th": "x"}'}}]),
    D(tool_calls=[{'index': 1, 'id': 'b', 'function': {'name': 'list_files', 'arguments': '{"path":"."}'}}]), D('tool_calls'))]
r = l.chat([{'role': 'user', 'content': 'x'}], tools, far)
ok('thinking, text and calls in pieces are put together', (r['thinking'], r['text'], r['calls'], r['why']) == ('hm ok', 'Hi', [{'name': 'read_file', 'arguments': '{"path": "x"}'}, {'name': 'list_files', 'arguments': '{"path":"."}'}], 'stop'), r)
ok('token counts, including reused ones', (r['read'], r['wrote'], r['reused']) == (70, 9, 60))
b = st.got[-1]; ok('effort low, reply limit and tools are sent', b['chat_template_kwargs'] == {'reasoning_effort': 0.2} and b['max_tokens'] == 4096 and len(b['tools']) == 7)
st.replies = [sse(*[D(reasoning_content='x')] * 2200)]; ok('too much thinking is stopped', l.chat([], [], far)['why'] == 'thinking limit')
st.replies = [sse(*[D(content='x')] * 50)]; ok('a deadline is kept', l.chat([], [], time.monotonic() - 1)['why'] == 'time limit')
st.replies = [sse(D(content='x'), done=False)]; ok('a reply that ends early is an error', raises(lambda: l.chat([], [], far), 'ended early'))
st.replies = [sse({'error': {'message': 'too long'}})]; ok('an error inside a reply is an error', raises(lambda: l.chat([], [], far), 'too long'))
st.replies = [(500, b'template')]; ok('a refused request is an error', raises(lambda: l.chat([], [], far), '500'))
st.replies = [[b'data: {bad\n\n']]; ok('broken data is an error', raises(lambda: l.chat([], [], far), 'broke'))
st.replies = [sse(D(tool_calls=[{'index': 0, 'function': {'name': 'a', 'arguments': '{}'}}]), D(tool_calls=[{'index': 1, 'function': {'name': 'b', 'arguments': '{"x'}}]), D('length'))]
r = l.chat([], [], far); ok('a call cut at the length limit is dropped', r['why'] == 'length' and [c['name'] for c in r['calls']] == ['a'], r)

print('== Messages')
w = el.wire([{'role': 'system', 'content': 's'}, {'role': 'user', 'content': 'u'},
    {'role': 'assistant', 'content': '', 'thinking': 't', 'tool_calls': [{'function': {'name': 'a', 'arguments': {'x': 1}}}, {'function': {'name': 'b', 'arguments': '{"y": 2}'}}]},
    {'role': 'tool', 'tool_name': 'a', 'content': 'ra'}, {'role': 'tool', 'tool_name': 'b', 'content': 'rb'},
    {'role': 'assistant', 'content': 'z', 'tool_calls': [{'function': {'name': None, 'arguments': '{bad'}}]}, {'role': 'tool', 'content': 'rc'}])
ids = [c['id'] for m in w if m.get('tool_calls') for c in m['tool_calls']]
ok('each result is tied to its call', [m['tool_call_id'] for m in w if m['role'] == 'tool'] == ids and len(set(ids)) == 3)
ok('arguments are JSON text, and broken ones become empty', [c['function']['arguments'] for m in w if m.get('tool_calls') for c in m['tool_calls']] == ['{"x": 1}', '{"y": 2}', '{}'])
ok('thinking is kept', w[2]['reasoning_content'] == 't' and 'reasoning_content' not in w[5])

print('== A whole task')
def call(name, **a): return sse(D(tool_calls=[{'index': 0, 'function': {'name': name, 'arguments': json.dumps(a)}}]), D('tool_calls'))
sol = S.files(S.TASKS / '08-one-file' / 'solution')['report.py'].decode(); old = (S.TASKS / '08-one-file/start/report.py').read_text()
st.replies = [call('read_file', path='report.py'), call('edit_file', path='report.py', old_text=old, new_text=sol), sse(D(content='RESULT: done'), D('stop'))]; st.got.clear()
r = run.one('08-one-file', l, runner_for); ok('task 8 passes through this engine', r['passed'] and not r['error'], (r['error'], r['checks']))
ok('its history grew by call and result', [m['role'] for m in st.got[-1]['messages']] == ['system', 'user', 'assistant', 'tool', 'assistant', 'tool'])
st.replies = [sse(D(tool_calls=[{'index': 0, 'function': {'name': 'read_file', 'arguments': '{bad' + str(i)}}]), D('tool_calls')) for i in range(6)]
r = run.one('08-one-file', l, runner_for); ok('broken JSON calls are counted and stop it', r['facts']['stopped'] == 'broken replies' and r['facts']['bad_calls'] == 5 and not r['error'], (r['facts'], r['error']))
l.unload()
ok('no folders are left behind', not [p for p in os.listdir('/private/tmp') if p.startswith('lsm-')])
print(f'{good} of {total} ok'); sys.exit(good != total)
