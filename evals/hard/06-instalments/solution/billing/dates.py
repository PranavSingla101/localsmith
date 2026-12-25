from calendar import monthrange
from datetime import date


def add_months(day, months):
    """The same day of the month, `months` later, or that month's last day if it's shorter."""
    years, month = divmod(day.month - 1 + months, 12)
    year, month = day.year + years, month + 1
    return date(year, month, min(day.day, monthrange(year, month)[1]))
