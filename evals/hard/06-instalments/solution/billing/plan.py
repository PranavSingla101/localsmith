from .dates import add_months


def instalments(total, count, first, fee=0, smallest=1):
    """`total` cents in at most `count` monthly parts, as (date, cents) pairs, the fee in the first."""
    if count < 1 or smallest < 1 or fee < 0:
        raise ValueError("count and smallest must be 1 or more, and fee 0 or more")
    if total == 0:
        return [(first, fee)] if fee else []
    sign, amount = (1 if total > 0 else -1), abs(total)
    count = max(1, min(count, amount // smallest))
    each, more = divmod(amount, count)
    parts = [sign * (each + (i < more)) for i in range(count)]
    parts[0] += fee
    return [(add_months(first, i), cents) for i, cents in enumerate(parts)]
