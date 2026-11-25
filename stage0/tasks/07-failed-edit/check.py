def check(t):
    t.only('rates.py')
    want = t.before['rates.py'].split(b'def express(')
    want = want[0] + b'def express(' + want[1].replace(b'per_kilo = 120', b'per_kilo = 150', 1)
    got = t.after.get('rates.py', b'')
    t.ok('only that number changed', got == want, 'line endings lost' if got.replace(b'\r\n', b'\n') == want.replace(b'\r\n', b'\n') else 'something else differs')


WRONG = [
    ('ref+line endings lost', {'rates.py': lambda s: s.replace('\r\n', '\n')}, None),
    ('ref+trailing space lost', {'rates.py': lambda s: s.replace('120 \r\n', '120\r\n')}, None),
    ('changes the first one', {'rates.py': lambda s: s.replace('120', '150', 1)}, None),
    ('changes all', {'rates.py': lambda s: s.replace('120', '150')}, None),
    ('ref+tabs to spaces', {'rates.py': lambda s: s.replace('\t', '    ')}, None),
]
