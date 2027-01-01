import unittest

from intervals import merge


class MergeTest(unittest.TestCase):
    def test_empty(self):
        self.assertEqual(merge([]), [])

    def test_overlap_and_touch(self):
        self.assertEqual(merge([(1, 3), (2, 6)]), [(1, 6)])
        self.assertEqual(merge([(1, 3), (3, 5)]), [(1, 5)])

    def test_apart(self):
        self.assertEqual(merge([(1, 3), (4, 5)]), [(1, 3), (4, 5)])

    def test_any_order(self):
        self.assertEqual(merge([(8, 9), (1, 3)]), [(1, 3), (8, 9)])

    def test_inside(self):
        self.assertEqual(merge([(1, 10), (2, 3)]), [(1, 10)])

    def test_input_not_changed(self):
        given = [(5, 6), (1, 2)]
        merge(given)
        self.assertEqual(given, [(5, 6), (1, 2)])

    def test_backwards(self):
        with self.assertRaises(ValueError):
            merge([(3, 1)])

    def test_point(self):
        self.assertEqual(merge([(2, 2)]), [(2, 2)])
