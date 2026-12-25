import unittest
from datetime import date

from billing import instalments


class BillingTest(unittest.TestCase):
    def test_even_parts(self):
        plan = instalments(300, 3, date(2026, 1, 15))
        self.assertEqual(plan, [(date(2026, 1, 15), 100), (date(2026, 2, 15), 100), (date(2026, 3, 15), 100)])


if __name__ == "__main__":
    unittest.main()
