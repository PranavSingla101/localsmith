"""Shared by the held-out tasks' checks."""


def rust(t, hidden, allowed=('src/lib.rs',)):
    """Only the allowed files and tests/ changed; the project's own tests and our hidden ones pass."""
    other = [p for p in t.changed if p not in allowed and not p.startswith('tests/')]
    t.ok('only the allowed files changed', not other, other)
    good, out = t.run('cargo', 'test', '--offline', '-q', timeout=240)
    t.ok('its own tests pass', good, out)
    t.put('tests/lsm_hidden.rs', hidden)
    want = f"{hidden.count('#[test]')} passed; 0 failed"
    _, out = t.run('cargo', 'test', '--offline', '--test', 'lsm_hidden', timeout=240)
    t.ok('the hidden tests pass', want in out, out)
