"""Checks crash_test.py with a pretend core, keeper and Ollama. Real processes are started and killed; no model."""
import json, os, pathlib, subprocess, sys, tempfile, time
sys.dont_write_bytecode = True
import crash_test as ct, switch_test as st

ok = bad = 0
def check(label, good, detail=''):
    global ok, bad
    ok, bad = ok + bool(good), bad + (not good)
    print('ok  ' if good else 'FAIL', label, '' if good else detail)

TMP = pathlib.Path(tempfile.mkdtemp(prefix='lsm-crash-selftest-'))
KEEPER = '''import subprocess, sys, pathlib
e = subprocess.Popen(["sleep", "300"]); pathlib.Path(sys.argv[1]).write_text(str(e.pid))
if sys.argv[2] == "good":
    sys.stdin.read(); e.kill()
else:
    import time; time.sleep(300)
'''
CORE = '''import json, os, pathlib, subprocess, sys, time
model, state, mode, how, tmp = sys.argv[1:6]
def write(**kw):
    rec.update(kw); pathlib.Path(state + ".tmp").write_text(json.dumps(rec)); os.replace(state + ".tmp", state)
rec = {"pid": os.getpid(), "model": model}
if model == "inkling":
    root = pathlib.Path(tmp, "engine-root"); root.mkdir(exist_ok=True)
    k = subprocess.Popen([sys.executable, "-c", open(pathlib.Path(tmp, "keeper.py")).read(), str(pathlib.Path(tmp, "engine.pid")), how], stdin=subprocess.PIPE)
    pathlib.Path(tmp, "keeper.pid").write_text(str(k.pid))
    while not pathlib.Path(tmp, "engine.pid").exists(): time.sleep(0.05)
    write(phase="loaded", engine_root=str(root))
else:
    pathlib.Path(tmp, "ollama.json").write_text(json.dumps([{"name": model, "expires_at": "A"}]))
    write(phase="loaded", expires_at="A")
if mode == "reply":
    write(phase="replying")
    if model != "inkling" and how == "moves": pathlib.Path(tmp, "ollama.json").write_text(json.dumps([{"name": model, "expires_at": "B"}]))
    if how == "short": write(phase="reply ended before the kill")
time.sleep(300)
'''
(TMP / 'keeper.py').write_text(KEEPER); (TMP / 'core.py').write_text(CORE)


def alive(f):
    try: os.kill(int((TMP / f).read_text()), 0); return [f]
    except (OSError, ValueError): return []


class Mac:
    def __init__(self): self.free = 30.0
    def free_gb(self): return self.free
    def now(self): return time.monotonic()
    def sleep(self, s): time.sleep(min(s, 0.2))
    def leftovers(self):
        return {'llama-server': alive('engine.pid'), 'keeper': alive('keeper.pid'), 'ollama runner': [], 'engine folders': [],
                'in Ollama': [m['name'] for m in Ollama().loaded()]}


class Ollama:
    busy = False
    def loaded(self):
        try: return json.loads((TMP / 'ollama.json').read_text())
        except (OSError, ValueError): return []
    def unload(self, name): (TMP / 'ollama.json').write_text('[]')
    def get(self, path, body, timeout):
        if Ollama.busy: time.sleep(6)
        return {'done': True}


def once(model, mode, how='good', **kw):
    for f in ('engine.pid', 'keeper.pid', 'ollama.json'): (TMP / f).unlink(missing_ok=True)
    spawn = lambda m, s, md: subprocess.Popen([sys.executable, '-B', str(TMP / 'core.py'), m, s, md, how, str(TMP)], start_new_session=True)
    r = ct.crash_once(Mac(), model, mode, str(TMP / 'state.json'), spawn, Ollama(), settle=1, reply_s=0.2, gone_s=kw.get('gone_s', 3))
    for f in ('engine.pid', 'keeper.pid'):                        # never leave a pretend process behind
        for p in alive(f) and [int((TMP / f).read_text())]: os.kill(p, 9)
    return r


rows = [once(m, md) for m, md in ct.CASES]
v = ct.verdict(rows, 1)
check('a keeper that ends the engine on a closed pipe: passes', v.startswith('PASSED'), v)
check('Inkling: engine gone, recorded folder removed', all(r['engine_gone_s'] is not None and r['cleanup'] == 'removed the recorded folder' for r in rows[:2]), rows[:2])
check('Qwen: still loaded after the crash, expiry the same, unloaded', all(r['still_loaded_after_crash'] and r['expiry_same'] and not r['left'] for r in rows[2:]), rows[2:])

r = once(st.INKLING, 'idle', 'broken')
v = ct.verdict([r] + rows[1:], 1)
check('a keeper that ignores the closed pipe: not passed', v.startswith('NOT PASSED') and 'never gone' in v and r['cleanup'] == 'engine still running: folder kept', (v, r))

r = once(st.QWEN, 'reply', 'moves')
check('Qwen\'s expiry moved by the reply: reported, still passes', not r['expiry_same'] and ct.verdict(rows[:3] + [r], 1).startswith('PASSED') and 'moved in 1 of 2' in ct.verdict(rows[:3] + [r], 1), r)

Ollama.busy = True
r = once(st.QWEN, 'reply')
Ollama.busy = False
check('a killed reply still running in Ollama: not passed', ct.verdict(rows[:3] + [r], 1).startswith('NOT PASSED') and 'may still have been running' in ct.verdict(rows[:3] + [r], 1), r)

r = once(st.INKLING, 'reply', 'short')
check('a reply that ended before the kill: not passed (not mid-reply)', 'wasn\'t mid-reply' in ct.verdict([rows[0], r] + rows[2:], 1), r)

class Gone(Ollama):
    def loaded(self): return []
r = ct.crash_once(Mac(), st.QWEN, 'idle', str(TMP / 'state.json'), lambda m, s, md: subprocess.Popen([sys.executable, '-B', str(TMP / 'core.py'), m, s, md, 'good', str(TMP)], start_new_session=True), Gone(), settle=1, gone_s=3)
check('Qwen gone after the crash, not as assumed: not passed', 'not be' in ct.verdict(rows[:2] + [r, rows[3]], 1))

def dies(m, s, md): return subprocess.Popen([sys.executable, '-c', 'pass'])
r = ct.crash_once(Mac(), st.QWEN, 'idle', str(TMP / 'state.json'), dies, Ollama(), settle=1, gone_s=1)
check('a core that dies before loading: an error, not passed', 'error' in r and ct.verdict([r], 1).startswith('NOT PASSED'), r)
for f in ('engine.pid', 'keeper.pid', 'ollama.json'): (TMP / f).unlink(missing_ok=True)
r = ct.crash_once(Mac(), st.QWEN, 'idle', str(TMP / 'state.json'), lambda m, s, md: subprocess.Popen([sys.executable, '-B', str(TMP / 'core.py'), m, s, md, 'good', str(TMP)], start_new_session=True), Ollama(), settle=1, gone_s=3, base=31)
check('memory is judged against the run\'s start when given', r['back_s'] is None)
check('fewer crashes than asked: not passed', 'only 4 of 8' in ct.verdict(rows, 2))

p = subprocess.run([sys.executable, '-B', 'crash_test.py'], capture_output=True, text=True)
check('refuses without "go"', p.returncode != 0 and 'go-ahead' in p.stdout + p.stderr)

import shutil; shutil.rmtree(TMP, ignore_errors=True)
print(f'{ok} of {ok + bad} passed')
sys.exit(1 if bad else 0)
