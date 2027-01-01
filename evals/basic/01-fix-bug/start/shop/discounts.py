def apply_percent(amount: int, percent: int) -> int:
    """Return the amount after a whole-number percent discount."""
    return int(amount * (100 - percent) / 100)
