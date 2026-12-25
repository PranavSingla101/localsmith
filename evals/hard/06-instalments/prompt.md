The instalment plans in billing/ go wrong for many dates and amounts. Fix them, and add a fee and a smallest part.

add_months(day, months) in dates.py:
- `months` can be negative or go over any number of years.
- If the month is too short for the day, it's the month's last day.

instalments(total, count, first, fee=0, smallest=1) in plan.py returns a list of (date, cents) pairs:
- Payments fall on `first`'s day of the month. After a short month, they go back to that day: 31 January, 28 February, 31 March.
- The parts must add up to exactly total + fee. The total is split as evenly as whole cents allow, with the parts that are one cent bigger first. The whole fee is in the first part.
- No part of the total may be under `smallest` cents. If it would be, use fewer parts: the most that keep every part at `smallest` or more, but at least one. The fee doesn't count towards this.
- A negative total is a refund: the same parts as for the positive amount, each negative. The fee is added to the first part as it is.
- With a total of 0, there are no parts if the fee is 0, or else one part with the fee.
- A count or a smallest under 1, or a negative fee, is a ValueError.

All money is whole cents, and amounts can be very large. Add tests to tests/test_billing.py. The tests run with: python3 -m unittest
