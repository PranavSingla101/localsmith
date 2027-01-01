from collections import defaultdict
from datetime import date

from dates import week_label, week_start


def weekly(sales: list[tuple[date, int]]) -> list[tuple[str, int]]:
    """Total sales for each week that has any, oldest first."""
    totals: dict[date, int] = defaultdict(int)
    for day, amount in sales:
        totals[week_start(day)] += amount
    return [(week_label(start), totals[start]) for start in sorted(totals)]


def same_week(a: date, b: date) -> bool:
    return week_start(a) == week_start(b)
