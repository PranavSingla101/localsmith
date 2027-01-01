def price_label(amount: int) -> str:
    """Turn cents into the label on the shelf."""
    return f"{amount / 100:.2f}"
