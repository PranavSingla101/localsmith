import unittest

from labels import price_label


class ShelfTest(unittest.TestCase):
    def test_small(self):
        self.assertEqual(price_label(250), "$2.50")

    def test_large(self):
        self.assertEqual(price_label(100000), "$1,000.00")

    def test_zero(self):
        self.assertEqual(price_label(0), "free")
