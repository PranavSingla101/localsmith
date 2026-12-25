import unittest

from settings import changes, merge


class SettingsTest(unittest.TestCase):
    def test_one_level(self):
        self.assertEqual(merge({"a": 1, "b": 2}, {"b": 3}), {"a": 1, "b": 3})
        self.assertEqual(changes({"a": 1, "b": 2}, {"a": 1, "b": 3}), [("b", 2, 3)])


if __name__ == "__main__":
    unittest.main()
