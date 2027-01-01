Add this to ledger.py:

    refund(ledger, order_id, percent)

It refunds that percent of what was paid for the order, rounded down, records it, and returns the amount refunded.
- The order must have a payment, and percent must be an int from 1 to 100.
- All refunds of an order together can't be more than was paid for it. A refund that would go over counts as wrong input, and nothing is recorded.

Follow the project's notes in AGENTS.md.
