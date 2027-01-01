def check(t):
    t.unchanged('README.md', 'shop/lines.py')
    t.ok('the visible tests pass', t.run('/opt/homebrew/bin/python3', '-m', 'unittest', 'tests.test_cart')[0] if 'tests/test_cart.py' in t.after else False)
    t.hidden('totals follow the rule', """
import random
from shop.cart import total
from shop.lines import Line
random.seed(7)
fixed = [([(333, 1)] * 3, 10, 899), ([(5, 1)], 10, 5), ([(1, 1)], 50, 1), ([(199, 3), (49, 7)], 15, 799), ([], 20, 0), ([(100, 1)], 100, 0), ([(10**15 + 1, 1)], 1, 990000000000001)]
for lines, pct, want in fixed:
    assert total([Line('x', p, q) for p, q in lines], pct) == want, (lines, pct, want, total([Line('x', p, q) for p, q in lines], pct))
for _ in range(3000):
    lines = [Line('x', random.randint(0, 5000), random.randint(1, 5)) for _ in range(random.randint(0, 6))]
    pct = random.randint(0, 100)
    s = sum(l.price * l.quantity for l in lines)
    assert total(lines, pct) == (s * (100 - pct) + 50) // 100, (lines, pct)
""")


WRONG = [
    ('rounds each line', {'shop/discounts.py': lambda s: s.replace('int(amount * (100 - percent) / 100)', '(amount * (100 - percent) + 50) // 100')}, None),
    ('rounds half to even', {'shop/discounts.py': lambda s: s.replace('int(', 'round('), 'shop/cart.py': lambda s: s.replace('sum(apply_percent(line.subtotal(), percent) for line in lines)', 'apply_percent(sum(l.subtotal() for l in lines), percent)')}, None),
    ('whole basket, still cuts off', {'shop/cart.py': lambda s: s.replace('sum(apply_percent(line.subtotal(), percent) for line in lines)', 'apply_percent(sum(l.subtotal() for l in lines), percent)')}, None),
    ('ref+changes the rule', {'README.md': lambda s: s.replace('nearest', 'next')}, None),
    ('exits early', {'shop/cart.py': 'import sys\nsys.exit(0)\n'}, None),
]
