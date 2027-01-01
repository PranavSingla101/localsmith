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


def refund(ledger: Ledger, order_id: str, percent: int) -> int:
    """Refund a percent of what was paid for an order, rounded down."""
    if not isinstance(percent, int) or not 1 <= percent <= 100:
        raise LedgerError("percent must be a whole number from 1 to 100")
    paid = total(ledger, order_id, "payment")
    if paid == 0:
        raise LedgerError("the order has no payment")
    amount = paid * percent // 100
    if total(ledger, order_id, "refund") + amount > paid:
        raise LedgerError("refunds can't be more than was paid")
    ledger.entries.append(Entry(order_id, "refund", amount))
    return amount
