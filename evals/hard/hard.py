"""Shared by the harder tasks' checks."""
import re

from score import PY


def own(t, tests, mark, *files):
    """Only the allowed files changed, and the project has more tests than it had."""
    other = [p for p in t.changed if p not in files and p not in tests and not p.startswith(('tests/', 'test/'))]
    t.ok('only the allowed files changed', not other, other)
    count = lambda all_: sum(len(re.findall(mark, text.decode('utf-8', 'replace'))) for text in all_.values())
    t.ok('there are new tests', count(t.after) > count(t.before))


def rust(t, hidden, *files):
    own(t, (), r'#\[test\]', *files)
    good, out = t.run('cargo', 'test', '--offline', '-q', timeout=240)
    t.ok('its own tests pass', good, out)
    t.put('tests/lsm_hidden.rs', hidden)
    want = f"{hidden.count('#[test]')} passed; 0 failed"
    _, out = t.run('cargo', 'test', '--offline', '--test', 'lsm_hidden', timeout=240)
    t.ok('it works', want in out, out)


def node(t, hidden, tests, *files):
    own(t, (tests,), r'\b(?:test|it)\(', *files)
    good, out = t.run('node', '--test')
    t.ok('its own tests pass', good, out)
    t.hidden('it works', hidden, 'js')


def python(t, hidden, tests, *files):
    own(t, (tests,), r'def test', *files)
    good, out = t.run(PY, '-B', '-m', 'unittest')
    t.ok('its own tests pass', good and 'Ran 0 tests' not in out, out)
    t.hidden('it works', hidden)
