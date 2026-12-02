"""Checks switch_test.py's scoring with a pretend Mac and pretend engines. Nothing is loaded."""
import subprocess, sys
sys.dont_write_bytecode = True
import switch_test as st

ok = bad = 0
def check(label, good, detail=''):
    global ok, bad
    ok, bad = ok + bool(good), bad + (not good)
    print('ok  ' if good else 'FAIL', label, '' if good else detail)


class Mac:
    """A pretend Mac: a clock that moves when slept, memory that a loaded model takes, and processes it leaves."""
    def __init__(self): self.t, self.free, self.running, self.stuck, self.lost = 0.0, 30.0, {}, {}, 0.0
    def now(self): return self.t
    def sleep(self, s): self.t += s
    def free_gb(self): return self.free
    def swap_mb(self): return 0
    def leftovers(self):
        out = {'llama-server': [], 'keeper': [], 'ollama runner': [], 'engine folders': [], 'in Ollama': []}
        for k, v in list(self.running.items()) + list(self.stuck.items()): out[k] = out[k] + [v]
        return out


class Model:
    def __init__(self, mac, kind, gb, answer='OK', leaves=None, keeps_gb=0.0, fails_on=None, slow_gone=0):
        self.mac, self.kind, self.gb, self.answer, self.leaves, self.keeps, self.fails_on, self.slow, self.n = mac, kind, gb, answer, leaves, keeps_gb, fails_on, slow_gone, 0
    def load(self):
        self.n += 1; self.mac.t += 10
        if self.fails_on == self.n: self.mac.running[self.kind] = 'pid'; raise RuntimeError('the engine stopped')
        self.mac.running[self.kind] = 'pid'; self.mac.free -= self.gb
        return {'ok': 1}
    def chat(self, messages, tools, deadline, limit=None): return {'text': self.answer}
    def unload(self):
        if self.kind in self.mac.running:
            del self.mac.running[self.kind]; self.mac.free += self.gb - self.keeps
        if self.leaves: self.mac.stuck[self.leaves] = 'old'
        if self.slow: self.mac.running[self.kind] = 'closing'; gone = self.mac.t + self.slow
        else: return
        orig = self.mac.leftovers
        def later():
            if self.mac.t >= gone: self.mac.running.pop(self.kind, None); self.mac.leftovers = orig
            return orig()
        self.mac.leftovers = later


def run(**kw):
    mac = Mac()
    ink = Model(mac, 'llama-server', 12, **kw.get('ink', {}))
    qw = Model(mac, 'in Ollama', 15, **kw.get('qw', {}))
    base = mac.free
    rows = st.cycle(mac, {st.INKLING: ink, st.QWEN: qw}, st.order(kw.get('each', 3)), base)
    return rows, st.verdict(rows, base, kw.get('each', 3), mac.free), ink, qw, mac


rows, v, ink, qw, mac = run()
check('order: 3 each way is 7 loads, alternating, starting and ending with Inkling', st.order(3) == ['inkling', st.QWEN] * 3 + ['inkling'])
check('clean switching passes', v.startswith('PASSED'), v)
check('each model unloaded as many times as loaded', ink.n == 4 and qw.n == 3 and not mac.running)
check('each row says what it followed', [r['after'] for r in rows] == [None] + [r['model'] for r in rows[:-1]])
check('memory seen while loaded', rows[0]['free_loaded'] == 18 and rows[0]['free_after'] == 30)

_, v, *_ = run(qw={'leaves': 'ollama runner'})
check('a process left over: not passed', v.startswith('NOT PASSED') and 'ollama runner' in v, v)
_, v, *_ = run(ink={'keeps_gb': 0.2})
check('0.2 GB not returned each time: passes until it adds up past 0.5', v.startswith('NOT PASSED') and 'memory back to only' in v, v)
_, v, *_ = run(ink={'keeps_gb': 0.1}, each=1)
check('0.1 GB not returned twice: within 0.5, passes', v.startswith('PASSED'), v)
_, v, *_ = run(qw={'answer': 'Sure! OK, here you go'})
check('a wrong answer: not passed', v.startswith('NOT PASSED') and 'answered' in v, v)
_, v, *_ = run(qw={'answer': 'OK.'})
check('"OK." counts as OK', v.startswith('PASSED'), v)
rows, v, ink, qw, mac = run(ink={'fails_on': 2})
check('a failed load: stops there, is unloaded, not passed', v.startswith('NOT PASSED') and 'engine stopped' in v and len(rows) == 3 and not mac.running, (v, len(rows)))
rows, v, *_ = run(qw={'slow_gone': 4})
check('an engine that takes 4 s to go: passes, and the time is recorded', v.startswith('PASSED') and all(r['gone_s'] >= 4 for r in rows if r['model'] == st.QWEN), [r['gone_s'] for r in rows])
rows, v, *_ = run(qw={'slow_gone': 60})
check('an engine that never goes in 30 s: not passed', v.startswith('NOT PASSED') and 'never fully gone' in v, v)
_, v, *_ = run(each=3)
v2 = st.verdict([], 30, 3, 30)
check('no rows at all: not passed', v2.startswith('NOT PASSED') and 'only 0 of 7' in v2, v2)
check('memory lower at the end: not passed', st.verdict(run()[0], 30, 3, 29.0).startswith('NOT PASSED'))

p = subprocess.run([sys.executable, '-B', 'switch_test.py'], capture_output=True, text=True)
check('refuses without "go"', p.returncode != 0 and 'go-ahead' in p.stdout + p.stderr)

print(f'{ok} of {ok + bad} passed')
sys.exit(1 if bad else 0)
