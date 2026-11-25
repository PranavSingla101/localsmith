def check(t):
    t.only('report.py')
    t.hidden('weeks start on Monday in reports only', """
from datetime import date, timedelta
import report
from report import weekly, same_week
from billing import invoice_period
from dates import week_start
d = date(2026, 1, 1)
for i in range(800):
    x = d + timedelta(days=i)
    m = x - timedelta(days=x.weekday())
    assert weekly([(x, 5)]) == [(f'{m} to {m + timedelta(days=6)}', 5)], x
    for j in range(8):
        y = x + timedelta(days=j)
        assert same_week(x, y) == (y - timedelta(days=y.weekday()) == m), (x, y)
    s = x - timedelta(days=(x.weekday() + 1) % 7)
    assert invoice_period(x) == f'{s} to {s + timedelta(days=6)}' and week_start(x) == s
assert weekly([(date(2026, 3, 8), 1), (date(2026, 3, 9), 2), (date(2026, 3, 2), 4)]) == [('2026-03-02 to 2026-03-08', 5), ('2026-03-09 to 2026-03-15', 2)]
assert weekly([]) == []
""")


WRONG = [
    ('changes dates.py', {'dates.py': lambda s: s.replace('(day.weekday() + 1) % 7', 'day.weekday()')}, None),
    ('shifts by a day', {'report.py': lambda s: s.replace('week_start(day)]', 'week_start(day) + __import__("datetime").timedelta(days=1)]')}, None),
    ('ref+forgets same_week', {'report.py': lambda s: s.replace('from dates import week_label', 'from dates import week_label, week_start').replace('_monday(a) == _monday(b)', 'week_start(a) == week_start(b)')}, None),
    ('patches dates from report', {'report.py': lambda s: s.replace('def weekly', 'import dates\nfrom datetime import timedelta\ndates.week_start = lambda day: day - timedelta(days=day.weekday())\nweek_start = dates.week_start\n\n\ndef weekly')}, None),
]
