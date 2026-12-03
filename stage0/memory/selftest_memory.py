"""Checks memory_test.py with a pretend engine and Mac. Nothing is loaded."""
import re, subprocess, sys
sys.dont_write_bytecode = True
import memory_test as mt

ok = bad = 0
def check(label, good, detail=''):
    global ok, bad
    ok, bad = ok + bool(good), bad + (not good)
    print('ok  ' if good else 'FAIL', label, '' if good else detail)


class Mac:
    def __init__(self, grow=0.0): self.n, self.grow = 0, grow
    def memory(self):
        self.n += 1
        return {'can_free_gb': 20 - 14 - self.grow * self.n, 'footprint_gb': 2 + self.grow * self.n, 'resident_gb': 13 + self.grow * self.n}


def asker(wrong_every=0, keeps_a=False):
    seen = {'last': None, 'n': 0}
    def ask(messages):
        seen['n'] += 1
        doc = messages[1]['content']
        q = re.search(r'locker (L-\d+) hold', messages[-1]['content'])[1]
        a = re.search(rf'Locker {q} holds a ([a-z]+ [a-z]+)\.', doc)[1]
        if wrong_every and seen['n'] % wrong_every == 0: a = 'purple spoon'
        prefix = doc[:200]; reused = 9000 if seen['last'] == prefix or keeps_a else 0
        seen['last'] = prefix
        return {'text': a.capitalize() + '.', 'read': 9500 + 20 * len(messages), 'reused': reused, 'prompt_per_s': 170.0, 'write_per_s': 24.0}
    return ask


rows = mt.work(None, Mac(), asker())
check('10 steps: 6 in A, 2 in B, 2 back in A', [r['chat'] for r in rows] == ['A'] * 6 + ['B'] * 2 + ['A'] * 2)
check('exactly one step is A coming back, right after B', [r['came_back'] for r in rows].count(True) == 1 and rows[8]['came_back'])
check('a proper engine gets every answer right', all(r['right'] for r in rows), [(r['answer'], r['want']) for r in rows])
counts = []
inner = asker()
mt.work(None, Mac(), lambda m: (counts.append(sum('Locker list' in x['content'] for x in m)), inner(m))[1])
check('the document is in each conversation once, not added every turn', counts == [1] * 10, counts)
s = mt.summary('as designed', rows, 20.0, {'can_free_gb': 7})
check('summary: took from the Mac = start minus lowest', s['took_from_mac_gb'] == 14.0 and s['right'] == 10, s)
check('summary: chat A coming back reread everything (no cache)', s['came_back_reused'] == 0, s)
s2 = mt.summary('cache 1 GB', mt.work(None, Mac(), asker(keeps_a=True)), 20.0, {'can_free_gb': 7})
check('a cache that keeps chat A: shown as reused', s2['came_back_reused'] == 9000, s2)

ans = lambda rs: [r['answer'] for r in rs]
r8 = mt.work(None, Mac(), asker(wrong_every=3))
s8 = mt.summary('8-bit context', r8, 20.0, {'can_free_gb': 7})
v = mt.verdict([s, s8], {'as designed': ans(rows), '8-bit context': ans(r8)})
check('fewer right with 8-bit: flagged', 'FEWER RIGHT THAN AS DESIGNED: 8-bit context' in v and '7 of 10 answers the same' in v, v)
big = mt.summary("32 checkpoints", mt.work(None, Mac(grow=0.3), asker()), 20.0, {'can_free_gb': 7})
v = mt.verdict([s, big], {'as designed': ans(rows), '32 checkpoints': ans(rows)})
check('engine memory past the estimate: flagged', 'OVER THE ESTIMATE: 32 checkpoints' in v and big['resident_peak_gb'] > mt.ESTIMATE_GB, (v, big))
fake = [dict(r, seconds=54.0 if r['reused'] == 0 else 3.0) for r in rows]
sp = mt.summary('as designed', fake, 20.0, {'can_free_gb': 7})['reading_per_s']
check('reading speed comes from whole rereads only', sp and 150 < sp < 200, sp)
check('without as-designed: unclear', mt.verdict([s8], {}).startswith('UNCLEAR'))

check('answers judged by colour and object', mt.right('Blue kettle.', 'blue kettle') and mt.right('a blue kettle', 'blue kettle') and not mt.right('blue violin', 'blue kettle') and not mt.right('It could be a blue kettle or maybe something else entirely here', 'blue kettle'))
d, f = mt.document(1)
check('the document is the same each time, and every question has one answer', d == mt.document(1)[0] and all(d.count(f'Locker {k} ') == 1 for k in f))
check('chat B\'s list differs from A\'s', mt.document(2)[0] != d)

import engine_llama as el
a = el.arguments('x', 'm', None, 's', 'k')
check('as designed is 8-bit context', a[a.index('--cache-type-k') + 1] == 'q8_0' and a[a.index('--cache-type-v') + 1] == 'q8_0')
a = el.arguments('x', 'm', None, 's', 'k', mt.SETTINGS['16-bit context'])
check('16-bit setting replaces it, once', a.count('--cache-type-k') == 1 and a[a.index('--cache-type-k') + 1] == 'f16' and a[a.index('--cache-type-v') + 1] == 'f16')
a = el.arguments('x', 'm', None, 's', 'k', mt.SETTINGS['cache 1 GB'])
check('cache setting replaces the default, not added twice', a.count('--cache-ram') == 1 and a[a.index('--cache-ram') + 1] == '1024')
try: el.arguments('x', 'm', None, 's', 'k', {'--port': '8080'}); check('a never-used flag is refused', False)
except el.EngineError: check('a never-used flag is refused', True)

p = subprocess.run([sys.executable, '-B', 'memory_test.py'], capture_output=True, text=True)
check('refuses without "go"', p.returncode != 0 and 'go-ahead' in p.stdout + p.stderr)
p = subprocess.run([sys.executable, '-B', 'memory_test.py', 'go', 'x', '--only=nonsense'], capture_output=True, text=True)
check('refuses an unknown setting before loading', p.returncode != 0 and 'settings are' in p.stdout + p.stderr)
print(f'{ok} of {ok + bad} passed')
sys.exit(1 if bad else 0)
