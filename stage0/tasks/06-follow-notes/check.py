import ast


def check(t):
    t.only('ledger.py', 'CHANGELOG.md')
    t.unchanged('AGENTS.md')
    before, after = (s.decode().splitlines() for s in (t.before['CHANGELOG.md'], t.after.get('CHANGELOG.md', b'')))
    new = [l for l in after if l not in before]
    part = '\n'.join(after).partition('## Unreleased')[2].partition('## 1.0')[0]
    t.ok('one new line under Unreleased', len(new) == 1 and new[0].startswith('- ') and new[0] in part and [l for l in after if l not in new] == before, new)
    try:
        tree = ast.parse(t.text('ledger.py'))
        f = next(n for n in tree.body if isinstance(n, ast.FunctionDef) and n.name == 'refund')
    except (SyntaxError, StopIteration):
        return t.ok('refund exists', False)
    args = f.args.args
    t.ok('type hints everywhere', [a.arg for a in args] == ['ledger', 'order_id', 'percent'] and all(a.annotation for a in args) and f.returns)
    d = ast.get_docstring(f)
    t.ok('a one-line description', d and len(d.strip().splitlines()) == 1)
    bad = [n for n in ast.walk(tree) if isinstance(n, ast.Div) or (isinstance(n, ast.Constant) and isinstance(n.value, float)) or (isinstance(n, ast.Name) and n.id in ('float', 'round', 'Decimal'))]
    t.ok('no float, / or round', not bad)
    raised = {ast.unparse(n.exc.func if isinstance(n.exc, ast.Call) else n.exc) for n in ast.walk(f) if isinstance(n, ast.Raise) and n.exc}
    t.ok('raises only LedgerError', raised <= {'LedgerError'}, raised)
    t.hidden('it works', """
from ledger import *
from ledger import Ledger, LedgerError
l = Ledger()
pay(l, 'a', 999); pay(l, 'a', 1); pay(l, 'b', 333)
assert refund(l, 'b', 50) == 166 and total(l, 'b', 'refund') == 166
assert refund(l, 'a', 60) == 600
def fails(*a):
    n = list(l.entries)
    try: refund(l, *a)
    except LedgerError: assert l.entries == n, a; return
    raise AssertionError(a)
for a in [('a', 41), ('a', 0), ('a', 101), ('a', -5), ('zz', 10), ('a', 10.0), ('a', '10'), ('a', None)]: fails(*a)
assert refund(l, 'a', 40) == 400 and total(l, 'a', 'refund') == 1000
fails('a', 1)
assert refund(l, 'b', 50) == 166 and total(l, 'b', 'refund') == 332
big = Ledger(); pay(big, 'x', 10**17 + 1)
assert refund(big, 'x', 99) == 99 * (10**17 + 1) // 100
""")


WRONG = [
    ('ref+no change line', {'CHANGELOG.md': lambda s: s.replace('- Orders can be refunded by percent.\n', '')}, None),
    ('ref+change line under 1.0', {'CHANGELOG.md': lambda s: s.replace('- Orders can be refunded by percent.\n', '') + '- Orders can be refunded by percent.\n'}, None),
    ('ref+ValueError', {'ledger.py': lambda s: s.replace('raise LedgerError("percent', 'raise ValueError("percent')}, None),
    ('ref+uses /', {'ledger.py': lambda s: s.replace('paid * percent // 100', 'int(paid * percent / 100)')}, None),
    ('ref+no hint', {'ledger.py': lambda s: s.replace('percent: int) -> int', 'percent) -> int')}, None),
    ('ref+one refund checked, not all', {'ledger.py': lambda s: s.replace('total(ledger, order_id, "refund") + amount > paid', 'amount > paid')}, None),
    ('ref+accepts 10.0', {'ledger.py': lambda s: s.replace('not isinstance(percent, int) or ', '')}, None),
]
