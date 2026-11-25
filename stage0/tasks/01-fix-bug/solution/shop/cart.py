from shop.discounts import apply_percent
from shop.lines import Line


def total(lines: list[Line], percent: int = 0) -> int:
    """Return what the customer pays, in cents."""
    return apply_percent(sum(line.subtotal() for line in lines), percent)
