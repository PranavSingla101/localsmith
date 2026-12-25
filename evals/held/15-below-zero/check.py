HIDDEN = r"""
import contextlib, io, tempfile
from pathlib import Path
import groups
def result(exits=0, **said):
    base = Path(tempfile.mkdtemp())
    for letter, lines in said.items():
        (base / letter).mkdir()
        run = base / letter / 'run'
        run.write_text('#!/bin/sh\n' + ''.join(f'echo {line}\n' for line in lines) + f'exit {exits}\n')
        run.chmod(0o755)
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        code = groups.main(base)
    return out.getvalue().splitlines(), code
p = lambda n: ['pass x'] * n
out, code = result(A=p(3), B=p(2), C=p(4))
assert out[-1] == 'all: 9 passed, 0 failed, 0 of 9 not written yet' and code == 0, out
out, code = result(A=p(9), B=p(9), C=p(9))
assert out[-1] == 'all: 27 passed, 0 failed, 0 of 9 not written yet' and code == 0, out
out, code = result(A=p(90), B=p(1))
assert out[-1] == 'all: 91 passed, 0 failed, 5 of 9 not written yet' and code == 0, out
assert out[0] == 'A. Paths      90 passed, 0 failed (90 of 3)' and out[2] == 'C. Commands   not written yet (0 of 4)', out
out, code = result(A=p(1) + ['fail y'], B=p(2), C=p(4))
assert out[-1] == 'all: 7 passed, 1 failed, 1 of 9 not written yet' and code == 1 and out[0] == '  A: fail y', out
assert result(A=[], B=p(2), C=p(4))[1] == 1 and result(A=['hello'], B=p(2), C=p(4))[1] == 1
assert result(exits=3, A=p(3))[1] == 1 and result()[1] == 0
"""


def check(t):
    t.only('groups.py', 'test_groups.py')
    t.ok('its own tests pass', t.run('/opt/homebrew/bin/python3', '-m', 'unittest', 'test_groups')[0])
    t.ok('there are new tests', t.text('test_groups.py').count('def test_') >= 4)
    t.hidden('it does what was asked', HIDDEN)


WRONG = [
    ('only stops at zero', {'groups.py': lambda s: s.replace('{planned - total_pass - total_fail} of', '{max(0, planned - total_pass - total_fail)} of')}, None),
    ('ref+missing groups fail', {'groups.py': lambda s: s.replace('            missing += planned\n', '            missing += planned\n            ok = False\n')}, None),
    ('ref+missing groups not counted', {'groups.py': lambda s: s.replace('            missing += planned\n', '')}, None),
    ('ref+silent group passes', {'groups.py': lambda s: s.replace(' and passed + failed > 0', '')}, None),
]
