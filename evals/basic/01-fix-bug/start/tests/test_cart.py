import unittest

from shop.cart import total
from shop.lines import Line


class CartTest(unittest.TestCase):
    def test_no_discount(self):
        self.assertEqual(total([Line("pen", 150, 2), Line("cap", 900, 1)]), 1200)

    def test_round_discount(self):
        self.assertEqual(total([Line("cap", 900, 1)], 10), 810)

    def test_empty(self):
        self.assertEqual(total([]), 0)
