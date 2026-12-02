"""Checks limits_test.py with a pretend Ollama. Nothing is loaded."""
import subprocess, sys
sys.dont_write_bytecode = True
import limits_test as lt

ok = bad = 0
def check(label, good, detail=''):
    global ok, bad
    ok, bad = ok + bool(good), bad + (not good)
    print('ok  ' if good else 'FAIL', label, '' if good else detail)

FILE = ['<|im_start|>', '<|im_end|>', '<think>', '.Prompt }}<|im_end|>']


class Pretend:
    """Reads 1.5 tokens per number plus 20. Options say how it behaves."""
    def __init__(self, refuses=True, cuts=True, shifts=False, merges=False, leaks=False, refuses_all=False, model_says=None):
        self.refuses, self.cuts, self.shifts, self.merges, self.leaks, self.refuses_all = refuses, cuts, shifts, merges, leaks, refuses_all
        self.says = model_says or (lambda text: lt.TAG_LINE if 'Reply with exactly' in text else '1\n2\n3\n' * 400)
        self.asked = []
    def chat(self, text, *, truncate=False, shift=False, stop=lt.OURS, predict=64, think=False):
        self.asked.append(dict(truncate=truncate, shift=shift, stop=stop))
        n = int(len(text.split()) * 1.5) + 20 if text.split()[-1].isdigit() or len(text) > 1000 else 30
        if n > lt.CTX:
            if self.refuses_all or (not truncate and self.refuses): return {'refused': '/api/chat: 400 input length exceeds context length', 's': 0.3}
            n = lt.CTX - 100 if (truncate and self.cuts) or not self.refuses else n
        reply = self.says(text)
        stops = list(stop or []) + (FILE if self.merges else [])
        for m in stops:
            if m in reply: reply = reply[:reply.index(m)]
        if self.leaks: reply += '<|im_end|>'
        wrote = min(predict, len(reply.split()) or 1)
        if not self.shifts: wrote = min(wrote, lt.CTX - n)
        return {'text': reply, 'read': n, 'wrote': wrote, 'why': 'length' if wrote < len(reply.split()) else 'stop', 's': 1.0}


r = lt.run_all(Pretend(), FILE); v = r['verdict']
check('a proper Ollama passes', v.startswith('PASSED') and 'refused' in v, v)
check('calibration finds 1.5 tokens a number', abs(r['tokens_per_number'] - 1.5) < 0.01, r['tokens_per_number'])
check('the long prompt is over the context', r['too_long']['sent_about'] > lt.CTX * 1.2, r['too_long']['sent_about'])
check('the edge prompt leaves about 200 tokens', 150 < r['over_by_reply']['room_about'] < 260, r['over_by_reply']['room_about'])
p = Pretend(); lt.run_all(p, FILE)
check('every request sends the same context, and truncate/shift off except the control', sum(a['truncate'] for a in p.asked) == 1 and sum(a['shift'] for a in p.asked) == 1)
check('the file\'s list cuts the "<think>" line: shown', r['stops']["the file's"]['whole'] == 0 and r['stops']['ours']['whole'] == lt.TRIES, r['stops'])

v = lt.run_all(Pretend(refuses=False), FILE)['verdict']
check('a too-long prompt quietly read: not passed', v.startswith('NOT PASSED') and 'not refused' in v, v)
v = lt.run_all(Pretend(refuses_all=True), FILE)['verdict']
check('refused even with truncate on: void', v.startswith('VOID'), v)
v = lt.run_all(Pretend(shifts=True), FILE)['verdict']
check('a reply that runs past the context: not passed', v.startswith('NOT PASSED') and 'shifted' in v, v)
v = lt.run_all(Pretend(merges=True), FILE)['verdict']
check('Ollama adding the file\'s list to ours: not passed, and says so', v.startswith('NOT PASSED') and 'adds the file' in v, v)
v = lt.run_all(Pretend(leaks=True), FILE)['verdict']
check('a turn marker in a reply: not passed', v.startswith('NOT PASSED') and 'marker' in v, v)
v = lt.run_all(Pretend(model_says=lambda t: 'a block opens here' if 'Reply with exactly' in t else '1\n' * 900), FILE)['verdict']
check('a model that won\'t write the tag: not passed, not mistaken for a stop', v.startswith('NOT PASSED') and 'didn\'t write it' in v, v)
check('numbers never repeat a start', lt.numbers(5, 3).split()[0] != lt.numbers(5, 4).split()[0] or lt.numbers(5, 3) != lt.numbers(5, 4))

p = subprocess.run([sys.executable, '-B', 'limits_test.py'], capture_output=True, text=True)
check('refuses without "go"', p.returncode != 0 and 'go-ahead' in p.stdout + p.stderr)
print(f'{ok} of {ok + bad} passed')
sys.exit(1 if bad else 0)
