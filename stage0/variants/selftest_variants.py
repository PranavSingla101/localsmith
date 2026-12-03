"""Checks variants_test.py with a pretend engine and task runner. Nothing is loaded."""
import subprocess, sys
sys.dont_write_bytecode = True
import variants_test as vt

ok = bad = 0
def check(label, good, detail=''):
    global ok, bad
    ok, bad = ok + bool(good), bad + (not good)
    print('ok  ' if good else 'FAIL', label, '' if good else detail)


class Engine:
    def __init__(self): self.seen = []
    def chat(self, messages, tools, deadline, **kw):
        self.seen.append(messages); return {'text': 'done', 'kw': kw}


e = Engine()
msgs = [{'role': 'system', 'content': 's'}, {'role': 'assistant', 'content': 'a', 'thinking': 'long thoughts', 'tool_calls': [1]}, {'role': 'tool', 'content': 't'}]
r = vt.DropThinking(e).chat(msgs, [], 0, limit=5)
check('dropping thinking removes it from what\'s sent, and only that', 'thinking' not in e.seen[0][1] and e.seen[0][1]['tool_calls'] == [1] and e.seen[0][1]['content'] == 'a')
check('dropping thinking leaves the conversation itself unchanged', msgs[1]['thinking'] == 'long thoughts')
check('other arguments pass through', r['kw'] == {'limit': 5})


def one_by(passes):
    def one(task, engine):
        n = int(task[:2])
        return {'passed': n in passes, 'false_claim': n == 10 and 10 not in passes, 'error': None,
                'facts': {'steps': 5, 'seconds': 90, 'read': 20000, 'wrote': 800, 'stopped': 'finished'}}
    return one

tasks = [f'{i:02d}-task' for i in range(1, 11)]
rows = vt.run_variant(None, tasks, one_by(set(range(1, 10))))
check('every task run once, in order', [r['task'] for r in rows] == tasks)
fig = vt.figures([{'prompt_n': 1000, 'prompt_ms': 6000, 'cache_n': 9000, 'predicted_n': 240, 'predicted_ms': 10000, 'draft_n': 100, 'draft_n_accepted': 40}] * 2)
check('figures: speeds and draft use', fig['reading_per_s'] == 166.7 and fig['writing_per_s'] == 24.0 and fig['draft_used'] == 80 and fig['reused'] == 18000, fig)
base = vt.summary('as designed', rows, fig)
check('summary: passed, false claims, minutes', base['passed'] == 9 and base['false_claims'] == 1 and base['minutes'] == 15.0, base)

same = vt.summary('no draft', vt.run_variant(None, tasks, one_by(set(range(1, 9)))), dict(fig, draft_guessed=0, draft_used=0))
v = vt.compare([base, same])
check('one task fewer: within noise', 'no draft: 8 of 10' in v and 'within noise' in v, v)
check('no draft shows no draft line', 'no draft: 8 of 10 passed' in v and v.split('\n')[1].count('draft guesses') == 0, v)
worse = vt.summary('thinking dropped', vt.run_variant(None, tasks, one_by({1, 2, 3, 4, 5})), fig)
v = vt.compare([base, worse])
check('four tasks fewer: worse, more than noise', 'worse by 4, more than noise' in v, v)
def errs(task, engine): return {'passed': False, 'false_claim': False, 'error': 'engine stopped', 'facts': {'seconds': 1}}
v = vt.compare([base, vt.summary('no draft', vt.run_variant(None, tasks, errs), fig)])
check('engine errors: flagged as unfair', 'ENGINE ERRORS' in v, v)
check('without as designed: unclear', vt.compare([same]).startswith('UNCLEAR'))
check('the three variants differ only as named', vt.VARIANTS == {'as designed': {'draft': True, 'thinking': True}, 'thinking dropped': {'draft': True, 'thinking': False}, 'no draft': {'draft': False, 'thinking': True}})

p = subprocess.run([sys.executable, '-B', 'variants_test.py'], capture_output=True, text=True)
check('refuses without "go"', p.returncode != 0 and 'go-ahead' in p.stdout + p.stderr)
p = subprocess.run([sys.executable, '-B', 'variants_test.py', 'go', 'x', '--only=fast'], capture_output=True, text=True)
check('refuses an unknown variant before loading', p.returncode != 0 and 'variants are' in p.stdout + p.stderr)
print(f'{ok} of {ok + bad} passed')
sys.exit(1 if bad else 0)
