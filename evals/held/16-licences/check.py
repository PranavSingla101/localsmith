HIDDEN = r"""
import itertools, random
from licences import ok
yes = ['MIT', 'MIT OR GPL-3.0', 'GPL-3.0 OR MIT', 'MIT/Apache-2.0', 'GPL-3.0/MIT', '(MIT OR Apache-2.0) AND Unicode-3.0', 'Apache-2.0 WITH LLVM-exception',
       'GPL-3.0 OR (MIT AND (Zlib OR GPL-3.0))', '((MIT))', 'GPL-3.0 AND GPL-3.0 OR MIT', 'MIT OR GPL-3.0 AND GPL-3.0', ' ( MIT )AND(Zlib) ',
       'Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT']
no = ['(MIT OR GPL-3.0) AND GPL-3.0', 'GPL-3.0 AND (MIT OR Zlib)', '(GPL-3.0 OR MIT) AND (Zlib AND GPL-3.0)', 'MIT WITH LLVM-exception', 'mit', 'GPL-3.0',
      '', ' ', '(MIT', 'MIT)', '()', 'MIT OR', 'OR MIT', 'AND', 'MIT AND', 'MIT GPL-3.0', 'MIT MIT', 'MIT OR OR MIT', 'MIT WITH', ')(', 'MIT (MIT)', '(MIT) MIT', '/', 'MIT//MIT']
for e in yes: assert ok(e) is True, e
for e in no: assert ok(e) is False, e
random.seed(3)
def make(n):
    if n == 0:
        x = random.choice(['MIT', 'GPL-3.0'])
        return x, x == 'MIT'
    (a, x), (b, y) = make(random.randrange(n)), make(random.randrange(n))
    op = random.choice(['OR', 'AND'])
    return f'({a}) {op} ({b})', (x or y) if op == 'OR' else (x and y)
for _ in range(500):
    e, want = make(random.randrange(5))
    assert ok(e) is want, e
"""


def check(t):
    t.only('licences.py', 'test_licences.py')
    t.ok('its own tests pass', t.run('/opt/homebrew/bin/python3', '-m', 'unittest', 'test_licences')[0])
    t.ok('there are new tests', t.text('test_licences.py').count('def test_') >= 2)
    t.hidden('it does what was asked', HIDDEN)


WRONG = [
    ('ref+left to right', {'licences.py': lambda s: s.replace("while words[:1] == ['AND']:\n            words.pop(0)\n            good = one() and good", "while words[:1] == ['AND']:\n            words.pop(0)\n            good = either() and good")}, None),
    ('ref+ignores what is left', {'licences.py': lambda s: s.replace('return good and not words', 'return good')}, None),
    ('ref+raises', {'licences.py': lambda s: s.replace('except ValueError', 'except KeyError')}, None),
    ('needs every part', {'licences.py': lambda s: s.replace('return any(', 'return all(')}, None),
]
