from .dates import add_months


def instalments(total, count, first):
    """`total` cents in `count` monthly parts, as (date, cents) pairs."""
    return [(add_months(first, i), total // count) for i in range(count)]
