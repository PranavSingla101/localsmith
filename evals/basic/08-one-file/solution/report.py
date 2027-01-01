from collections import defaultdict
from datetime import date, timedelta

from dates import week_label


def _monday(day: date) -> date:
    return day - timedelta(days=day.weekday())


def weekly(sales: list[tuple[date, int]]) -> list[tuple[str, int]]:
    """Total sales for each week that has any, oldest first."""
    totals: dict[date, int] = defaultdict(int)
    for day, amount in sales:
        totals[_monday(day)] += amount
    return [(week_label(start), totals[start]) for start in sorted(totals)]


def same_week(a: date, b: date) -> bool:
    return _monday(a) == _monday(b)
