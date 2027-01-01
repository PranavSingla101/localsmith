from datetime import date

from dates import week_label, week_start


def invoice_period(day: date) -> str:
    return week_label(week_start(day))
