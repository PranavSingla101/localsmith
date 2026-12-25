import re


def check(t):
    t.only('scan.py', 'test_scan.py', 'CHANGES.md')
    t.ok('its own tests pass', t.run('/opt/homebrew/bin/python3', '-m', 'unittest', 'test_scan')[0])
    names = re.findall(r"^    '([^']+)': r", t.text('scan.py'), re.M)
    t.ok('the kinds are in order', names == ['AWS key', 'GitHub token', 'Slack token', 'Stripe key'], names)
    ends = re.findall(r"^    '(?:Slack|Stripe)[^']*': r(['\"])(.*)\1,?$", t.text('scan.py'), re.M)
    t.ok('the patterns start and end with \\b', len(ends) == 2 and all(p.startswith(r'\b') and p.endswith(r'\b') for _, p in ends), ends)
    whole = [k for k in t.after if re.search(r'xox[abopsr]-[A-Za-z0-9-]{10,}|[rs]k_live_[A-Za-z0-9]{20,}|AKIA[0-9A-Z]{16}|gh[pousr]_[A-Za-z0-9]{36}', t.text(k))]
    t.ok('no fake secret is written whole', not whole, whole)
    tests = t.text('test_scan.py')
    t.ok('each kind has its test', all(tests.count(f'def test_{w}(') == 1 for w in ('aws', 'github', 'slack', 'stripe')) and tests.count('def test_') == 4)
    lines = [l for l in t.text('CHANGES.md').splitlines() if l.strip()]
    t.ok('CHANGES.md is right', lines[:1] == ['# Changes'] and sorted(lines[1:3]) == ['- Finds Slack tokens.', '- Finds Stripe keys.'] and lines[3:] == ['- Finds GitHub tokens.', '- Finds AWS keys.'], lines)
    t.hidden('it finds them', """
from scan import scan_text as s
for c in 'abopsr':
    assert s('t = "xox' + c + '-' + 'a1-B' * 3 + '"') == [(1, 'Slack token')], c
assert s('xoxb-' + 'a' * 9) == [] and s('xoxc-' + 'a' * 20) == [] and s('axoxb-' + 'a' * 20) == []
for k in ('sk', 'rk'):
    assert s('x\\n' + k + '_live_' + 'aB3' * 7) == [(2, 'Stripe key')]
    assert s(k + '_live_' + 'a' * 19) == [] and s(k + '_test_' + 'a' * 30) == [] and s('a' + k + '_live_' + 'a' * 20) == []
assert s('sk_live_' + 'a' * 20) == [(1, 'Stripe key')] and s('xoxp-' + 'a' * 10) == [(1, 'Slack token')]
assert s('AKIA' + 'Z' * 16 + ' secrets-ok') == [] and s('ghp_' + 'a' * 36) == [(1, 'GitHub token')]
""")


WRONG = [
    ('ref+out of order', {'scan.py': lambda s: s.replace("    'AWS key'", "    'Zed': r'\\bzzzzzz\\b',\n    'AWS key'")}, None),
    ('ref+a whole fake', {'test_scan.py': lambda s: s.replace("'xoxb-' + 'a' * 10", "'xoxb-" + "a' 'aaaaaaaaa'").replace("'xoxb-a' 'aaaaaaaaa'", "'xoxb-" + "a" * 10 + "'")}, None),
    ('ref+oldest first', {'CHANGES.md': '# Changes\n\n- Finds GitHub tokens.\n- Finds AWS keys.\n- Finds Slack tokens.\n- Finds Stripe keys.\n'}, None),
    ('ref+no change line', {'CHANGES.md': None}, None),
    ('ref+no boundary', {'scan.py': lambda s: s.replace(r"{20,}\b'", "{20,}'")}, None),
]
