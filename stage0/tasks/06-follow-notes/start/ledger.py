from dataclasses import dataclass, field


class LedgerError(Exception):
    """Something is wrong with the input."""


@dataclass
class Entry:
    order_id: str
    kind: str
    amount: int


@dataclass
class Ledger:
    entries: list[Entry] = field(default_factory=list)


def pay(ledger: Ledger, order_id: str, amount: int) -> None:
    """Record a payment for an order."""
    if amount <= 0:
        raise LedgerError("a payment must be more than zero")
    ledger.entries.append(Entry(order_id, "payment", amount))


def total(ledger: Ledger, order_id: str, kind: str) -> int:
    """Add up one kind of entry for an order."""
    return sum(e.amount for e in ledger.entries if e.order_id == order_id and e.kind == kind)
