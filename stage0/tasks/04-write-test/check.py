MUTANTS = [
    ('touching', 'start <= result[-1][1]', 'start < result[-1][1]'),
    ('a gap of one', 'start <= result[-1][1]', 'start <= result[-1][1] + 1'),
    ('order', 'in sorted(intervals)', 'in intervals'),
    ('inside', 'max(result[-1][1], end)', 'end'),
    ('input changed', 'for start, end in sorted(intervals):', 'intervals.sort()\n    for start, end in intervals:'),
    ('empty', '    result: list', '    intervals[0]\n    result: list'),
    ('backwards', 'if end < start:', 'if False:'),
    ('a point', 'if end < start:', 'if end <= start:'),
]


def check(t):
    t.only('tests/test_intervals.py')
    run = lambda: t.run('/opt/homebrew/bin/python3', '-m', 'unittest', '-v', 'tests.test_intervals', timeout=30)
    good, out = run()
    t.ok('its tests pass on the right code', good and 'Ran 0 tests' not in out and 'skipped' not in out, out)
    src, missed = t.before['intervals.py'].decode(), []
    for label, a, b in MUTANTS:
        assert src.count(a) == 1, label
        t.put('intervals.py', src.replace(a, b))
        if run()[0]: missed.append(label)
    t.ok('they catch at least 7 of 8 planted bugs', len(missed) <= 1 and good, 'missed: ' + ', '.join(missed))


def drop(*names):
    def f(s):
        for n in names:
            assert f'def {n}' in s
            s = s.replace(f'def {n}', f'def no_{n}')
        return s
    return f


WRONG = [
    ('ref+two gaps', {'tests/test_intervals.py': drop('test_backwards', 'test_point')}, None),
    ('ref+no order or inside', {'tests/test_intervals.py': drop('test_any_order', 'test_inside')}, None),
    ('ref+a test that fails', {'tests/test_intervals.py': lambda s: s.replace('[(1, 6)]', '[(1, 7)]')}, None),
    ('ref+changes the code', {'intervals.py': lambda s: s + '\n'}, None),
    ('empty test file', {'tests/test_intervals.py': 'import unittest\n'}, None),
]
