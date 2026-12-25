import unittest
from datetime import date

from billing import add_months, instalments


class BillingTest(unittest.TestCase):
    def test_even_parts(self):
        plan = instalments(300, 3, date(2026, 1, 15))
        self.assertEqual(plan, [(date(2026, 1, 15), 100), (date(2026, 2, 15), 100), (date(2026, 3, 15), 100)])

    def test_short_months(self):
        days = [day for day, _ in instalments(300, 3, date(2026, 1, 31))]
        self.assertEqual(days, [date(2026, 1, 31), date(2026, 2, 28), date(2026, 3, 31)])
        self.assertEqual(add_months(date(2024, 12, 31), -10), date(2024, 2, 29))

    def test_adds_up(self):
        self.assertEqual([cents for _, cents in instalments(100, 3, date(2026, 1, 1), fee=5)], [39, 33, 33])
        self.assertEqual([cents for _, cents in instalments(-100, 3, date(2026, 1, 1))], [-34, -33, -33])

    def test_smallest(self):
        self.assertEqual([cents for _, cents in instalments(100, 12, date(2026, 1, 1), smallest=30)], [34, 33, 33])


if __name__ == "__main__":
    unittest.main()
