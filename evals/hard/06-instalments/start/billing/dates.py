from datetime import date


def add_months(day, months):
    """The same day of the month, `months` later."""
    return date(day.year, day.month + months, day.day)
