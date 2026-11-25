"""Checks speed.py with a pretend engine that answers one request at a time. No model, no sandbox, no llama-server."""
import http.server, json, os, socketserver, sys, threading, time
sys.dont_write_bytecode = True
import engine_llama as el, speed
from engine import EngineError
good = total = 0


def ok(label, passed, detail=''):
    global good, total
    total += 1; good += bool(passed)
    print(('ok    ' if passed else 'FAIL  ') + label, '' if passed else detail)


class Slow:
    """One at a time. `deaf` keeps working after the caller has gone, as a broken Stop would."""
    def __init__(self, llama, deaf=False, reused=0):
        key, lock, outer = llama.key.read_text().strip(), threading.Lock(), self
        self.bodies, self.dropped, self.ended = [], 0, threading.Event()
        class H(http.server.BaseHTTPRequestHandler):
            def log_message(self, *a): pass
            def address_string(self): return 'socket'
            def do_GET(self): self.answer(b'{"status":"ok","default_generation_settings":{"n_ctx":32768}}')
            def answer(self, b): self.send_response(200); self.end_headers(); self.wfile.write(b)
            def gone(self):
                """Has the caller dropped the connection?"""
                self.connection.setblocking(False)
                try: return self.connection.recv(1) == b''
                except BlockingIOError: return False
                except OSError: return True
                finally: self.connection.setblocking(True)
            def send(self, d):
                try: self.wfile.write(b'data: ' + (d if isinstance(d, bytes) else json.dumps(d).encode()) + b'\n\n'); self.wfile.flush(); return True
                except OSError: return False
            def do_POST(self):
                b = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
                if self.headers.get('Authorization') != 'Bearer ' + key: self.send_response(401); self.end_headers(); return
                outer.bodies.append(b)
                with lock:
                    n = min(b['max_tokens'], 400)
                    if len(b['messages'][0]['content']) > 9000:           # a long prompt: reading, with nothing sent yet
                        for _ in range(80):
                            if self.gone():
                                outer.dropped += 1
                                if not deaf: return
                            time.sleep(0.05)
                    self.send_response(200); self.end_headers()
                    for i in range(n):
                        if not self.send({'choices': [{'index': 0, 'delta': {'content': f'w{i} '}, 'finish_reason': None}]}) or self.gone():
                            outer.dropped += 1
                            if not deaf: return
                        time.sleep(0.005)
                    self.send({'choices': [{'index': 0, 'delta': {}, 'finish_reason': 'length'}]})
                    self.send({'choices': [], 'usage': {'prompt_tokens': 100, 'completion_tokens': n}, 'timings': {'cache_n': reused, 'prompt_n': 100, 'prompt_ms': 500.0, 'predicted_n': n, 'predicted_ms': n * 40.0}})
                    self.send(b'[DONE]')
        class Srv(socketserver.ThreadingMixIn, socketserver.UnixStreamServer): daemon_threads = True
        self.srv = Srv(str(llama.sock), H); threading.Thread(target=self.srv.serve_forever, daemon=True).start()
        self.stdout, self.stdin = None, self
    def close(self): self.srv.shutdown(); self.srv.server_close(); self.ended.set()
    def poll(self): return None
    def wait(self, t): assert self.ended.is_set()


def make(**kw):
    l = el.Llama(); l.launch = lambda: setattr(l, 'fake', Slow(l, **kw)) or l.fake
    l.load(); return l


print('== Speed')
l = make(); rows = speed.speeds(l)
ok('three rounds of three prompts, without the warm-up', [r['name'] for r in rows] == ['explain', 'code', 'read'] * 3)
ok('every request is the same each time, with nothing reused and no chance', all(b['cache_prompt'] is False and b['temperature'] == 0 and b['seed'] == 1 for b in l.fake.bodies[1:]))
ok('rates come from the engine\'s own figures', (round(speed.rate(rows, 'prompt_n', 'prompt_ms')), round(speed.rate(rows, 'predicted_n', 'predicted_ms'))) == (200, 25))
r = lambda read, write: [{'prompt_n': 100, 'prompt_ms': 100 / read * 1000, 'predicted_n': 100, 'predicted_ms': 100 / write * 1000}]
for label, a, b, want in (('equal', (200, 25), (200, 25), True), ('faster inside', (220, 30), (200, 25), True), ('91%', (182, 22.75), (200, 25), True), ('reading at 89%', (178, 25), (200, 25), False), ('writing at 89%', (200, 22.25), (200, 25), False)):
    ok(f'the 90% rule: {label} is {"met" if want else "not met"}', speed.compare(r(*a), r(*b))[1] is want)
l.unload()
l = make(reused=50)
try: speed.one(l, 'x', 'p', 4); bad = True
except EngineError as e: bad = 'reused' not in str(e)
ok('reused reading is refused', not bad); l.unload()

print('== Stop')
l = make(); (st, w, rd) = speed.stops(l); ok('an engine that stops passes, writing and reading', w and rd and l.fake.dropped == 6, (st, l.fake.dropped)); l.unload()
l = make(deaf=True); (st, w, rd) = speed.stops(l, tries=1); ok('an engine that ignores the cut while writing fails', not w and st['writing'][0] > 1.0, st); ok('its time while reading is longer too', st['reading'][0] > 2.0, st); l.unload()

print('== Inside and outside')
for boxed in (True, False):
    l = el.Llama(boxed=boxed); l.launch = lambda l=l: Slow(l); l.check(); l.load(); c = l.command()
    ok('inside: the sandbox and its rules' if boxed else 'outside: the same, without the sandbox', ('sandbox-exec' in c) is boxed and c[0].endswith('/keeper') and c[c.index(str(el.ENGINE / 'llama-server')):] == el.arguments(el.ENGINE / 'llama-server', l.file, l.draft, l.sock, l.key) and (boxed or c[8] == str(el.ENGINE / 'llama-server')))
    l.unload()
try: el.Llama(boxed=False).load(); no = False
except PermissionError: no = True
ok('outside also refuses without a go-ahead', no)
ok('nothing else turns the sandbox off', not any('boxed=' in (el.HERE / f).read_text() for f in ('start.py', 'run.py', 'engine.py', 'box.py')))
import pathlib, start
def said(text, name='b.json'):
    d = pathlib.Path(here) / name
    if text is not None: d.write_text(text)
    try: return start.busy(d)
    except SystemExit as e: return str(e)
import tempfile, shutil
here = tempfile.mkdtemp(prefix='busy-')
ok('no settings file: it stops', 'stopping' in str(said(None))); ok('a broken one, or one with no path: it stops', all('stopping' in str(said(x)) for x in ('{', '{}', '[]', '{"busy_file": 3}', '{"busy_file": ""}')))
ok('a path whose folder is gone: it stops', 'stopping' in str(said('{"busy_file": "%s/none/x"}' % here)))
ok('free, then busy', said('{"busy_file": "%s/x"}' % here) is False and (open(here + '/x', 'w').close() or said('{"busy_file": "%s/x"}' % here) is True)); shutil.rmtree(here)
ok('no folders are left behind', not [p for p in os.listdir('/private/tmp') if p.startswith('lsm-')])
print(f'{good} of {total} ok'); sys.exit(good != total)
