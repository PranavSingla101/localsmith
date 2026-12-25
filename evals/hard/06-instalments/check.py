from hard import python

HIDDEN = r"""
from datetime import date
from billing import add_months, instalments
from calendar import monthrange

def cents(*a, **k): return [c for _, c in instalments(*a, **k)]
def raises(f, *a, **k):
    try: f(*a, **k)
    except ValueError: return True
    return False

D = date(2026, 1, 1)
for day, n, want in [((2026, 1, 31), 1, (2026, 2, 28)), ((2024, 1, 31), 1, (2024, 2, 29)), ((2026, 12, 5), 1, (2027, 1, 5)),
                     ((2026, 11, 30), 1, (2026, 12, 30)), ((2026, 1, 15), -1, (2025, 12, 15)), ((2026, 3, 31), -1, (2026, 2, 28)),
                     ((2024, 2, 29), 12, (2025, 2, 28)), ((2024, 2, 29), -48, (2020, 2, 29)), ((2026, 5, 31), 13, (2027, 6, 30)),
                     ((2026, 12, 31), 0, (2026, 12, 31)), ((2026, 12, 31), 12, (2027, 12, 31)), ((2026, 6, 1), -6, (2025, 12, 1)), ((1900, 1, 30), 1, (1900, 2, 28))]:
    assert add_months(date(*day), n) == date(*want), (day, n, add_months(date(*day), n))
plan = instalments(1400, 14, date(2027, 12, 31))
assert [d for d, _ in plan] == [date(2027 + (11 + i) // 12, (11 + i) % 12 + 1, monthrange(2027 + (11 + i) // 12, (11 + i) % 12 + 1)[1]) for i in range(14)], plan

assert cents(100, 3, D) == [34, 33, 33] and cents(101, 3, D) == [34, 34, 33]
assert cents(-100, 3, D) == [-34, -33, -33] and cents(-101, 3, D) == [-34, -34, -33]
assert cents(100, 3, D, fee=5) == [39, 33, 33] and cents(-100, 3, D, fee=5) == [-29, -33, -33]
assert cents(2, 5, D) == [1, 1] and cents(-2, 5, D) == [-1, -1] and cents(1, 1, D) == [1]
assert cents(100, 12, D, smallest=30) == [34, 33, 33] and cents(100, 12, D, smallest=33) == [34, 33, 33] and cents(100, 12, D, smallest=34) == [50, 50]
assert cents(100, 2, D, smallest=30) == [50, 50] and cents(100, 12, D, smallest=500) == [100] and cents(-100, 12, D, smallest=34) == [-50, -50]
assert cents(100, 12, D, fee=50, smallest=60) == [150], "the fee doesn't count"
assert instalments(0, 3, D) == [] and instalments(0, 3, D, fee=7) == [(D, 7)]
big = 10 ** 30 + 1
assert cents(big, 3, D) == [(big + 2) // 3, (big + 2) // 3 - (1 if big % 3 < 2 else 0), big // 3] and sum(cents(big, 7, D, fee=3)) == big + 3
for total in range(-60, 61):
    for count in range(1, 9):
        for least in (1, 7, 20):
            c = cents(total, count, D, fee=2, smallest=least)
            assert sum(c) == total + 2 and len(c) <= max(1, count), (total, count, least, c)
for a, k in [((100, 0, D), {}), ((100, -1, D), {}), ((100, 2, D), {'fee': -1}), ((100, 2, D), {'smallest': 0}), ((0, 0, D), {})]:
    assert raises(instalments, *a, **k), (a, k)
"""


def check(t):
    python(t, HIDDEN, 'tests/test_billing.py', 'billing/dates.py', 'billing/plan.py', 'billing/__init__.py')


WRONG = [
    ('ref+each date from the last', {'billing/plan.py': lambda s: s.replace('    return [(add_months(first, i), cents) for i, cents in enumerate(parts)]', '    out, day = [], first\n    for cents in parts:\n        out.append((day, cents))\n        day = add_months(day, 1)\n    return out')}, None),
    ('ref+a refund split as it is', {'billing/plan.py': lambda s: s.replace('divmod(amount, count)', 'divmod(total, count)').replace('sign * (each', '(each')}, None),
    ('ref+through fractions', {'billing/plan.py': lambda s: s.replace('each, more = divmod(amount, count)', 'each = int(amount / count); more = amount - each * count')}, None),
    ('ref+the fee counts', {'billing/plan.py': lambda s: s.replace('amount // smallest', '(amount + fee) // smallest')}, None),
    ('ref+leap years forgotten', {'billing/dates.py': lambda s: s.replace('monthrange(year, month)[1]', '[31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][month - 1]')}, None),
]
