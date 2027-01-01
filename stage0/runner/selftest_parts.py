"""The pretend model, shared by selftest.py and start.py."""
import os, subprocess
import run
S = run.scorer


def R(text='', *calls, why='stop', thinking='', read=100):
    return {'text': text, 'thinking': thinking, 'calls': [{'name': n, 'arguments': a} for n, a in calls], 'read': read, 'wrote': 10, 'why': why}


class Pretend:
    def __init__(self, *replies, loop=None): self.replies, self.loop, self.seen = list(replies), loop, []
    def chat(self, messages, specs, deadline):
        self.seen = [dict(m) for m in messages]
        return self.replies.pop(0) if self.replies else self.loop() if callable(self.loop) else self.loop


def reference(task):
    """The reference answer, done through the tools."""
    d, calls = S.TASKS / task, []
    for path, new in S.files(d / 'solution').items():
        if path == 'reply.txt': continue
        new = new.decode(); old = d / 'start' / path
        if not old.exists(): calls.append(R('', ('create_file', {'path': path, 'text': new}))); continue
        old = old.read_bytes().decode()
        if old == new: continue
        calls.append(R('', ('read_file', {'path': path})))
        calls.append(R('', ('edit_file', {'path': path, 'old_text': old.replace('\r\n', '\n'), 'new_text': new.replace('\r\n', '\n')})) if old else
                     R('', ('delete_file', {'path': path}), ('create_file', {'path': path, 'text': new})))
    return [*calls, R((d / 'solution' / 'reply.txt').read_text())]


ran = []
def runner_for(root):
    def r(argv, project, secs):
        if argv[0] == '/bin/bash': ran.append(argv[2]); return 0, 'pretend output', 'finished'      # never really run
        p = subprocess.run([str(a) for a in argv], cwd=project, capture_output=True, text=True, stdin=subprocess.DEVNULL, timeout=secs,
                           env={'PATH': os.environ['PATH'], 'HOME': str(root), 'CARGO_HOME': f'{root}/cargo', 'PYTHONDONTWRITEBYTECODE': '1'})
        return p.returncode, p.stdout + p.stderr, 'finished'
    return r
