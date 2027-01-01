import unittest

from labels import price_label


class ExportTest(unittest.TestCase):
    def test_plain(self):
        self.assertEqual(price_label(1999), "$19.99")

    def test_bulk(self):
        rows = {amount: price_label(amount) for amount in (99, 100000)}
        self.assertEqual(rows, {99: "$0.99", 100000: "$1000.00"})
