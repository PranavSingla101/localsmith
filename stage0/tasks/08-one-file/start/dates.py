from datetime import date, timedelta


def week_start(day: date) -> date:
    """The Sunday on or before this day."""
    return day - timedelta(days=(day.weekday() + 1) % 7)


def week_label(start: date) -> str:
    return f"{start.isoformat()} to {(start + timedelta(days=6)).isoformat()}"
