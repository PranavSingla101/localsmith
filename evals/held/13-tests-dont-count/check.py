def check(t):
    t.only('limits.py', 'test_limits.py', 'LIMITS.md')
    t.ok('its own tests pass', t.run('/opt/homebrew/bin/python3', '-m', 'unittest', 'test_limits')[0])
    t.ok('there is a new test', t.text('test_limits.py').count('def test_') >= 2 and 'cfg(test)' in t.text('test_limits.py'))
    t.hidden('the count is right', """
import tempfile
from pathlib import Path
import limits
def over(source, limit):
    root = Path(tempfile.mkdtemp())
    (root / 'src').mkdir()
    (root / 'src/a.rs').write_text(source)
    (root / 'LIMITS.md').write_text(f'| `a.rs` | {limit} |\\n')
    return limits.check(root)
C = 'fn a() {}\\n'
T = '#[cfg(test)]\\nmod tests {\\n' + C * 9 + '}\\n'
assert over(C * 3 + T, 3) == []
assert over(C * 4 + T, 3) == ['a.rs: 4 lines, limit 3']
assert over(C * 3 + T.replace('mod tests', 'pub mod other'), 3) == []
assert over(C * 3 + T.replace('mod', '  mod').replace('#[', '  #['), 3) == []
for hook in ('#[cfg(test)]\\nuse x;\\n', '#[cfg(test)]\\nconst A: u8 = 1;\\n', '#[cfg(test)]\\nfn model() {}\\n', '#[cfg(test)]\\n\\nmod x;\\n', 'mod tests;\\n'):
    n = hook.count('\\n')
    assert over(hook + C * 9, 3) == [f'a.rs: {9 + n} lines, limit 3'], hook
    assert over(hook + C + T, n + 1) == [], hook
assert over(C * 4 + '#[cfg(test)]', 4) == ['a.rs: 5 lines, limit 4']
assert over('', 0) == [] and over(T, 0) == []
""")


WRONG = [
    ('stops at the first cfg(test)', {'limits.py': lambda s: s.replace('return len(lines)', "return next((i for i, l in enumerate(lines) if 'cfg(test)' in l), len(lines))")}, None),
    ('stops at any tests module', {'limits.py': lambda s: s.replace('return len(lines)', "return next((i for i, l in enumerate(lines) if 'mod ' in l), len(lines))")}, None),
    ('ref+only mod tests', {'limits.py': lambda s: s.replace(r'(pub )?mod \w+', 'mod tests')}, None),
    ('ref+no new test', {'test_limits.py': lambda s: s[:s.index('    def test_tests')] + "\n\nif __name__ == '__main__':\n    unittest.main()\n"}, None),
]
