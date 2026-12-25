import unittest

from settings import MISSING, changes, merge


class SettingsTest(unittest.TestCase):
    def test_one_level(self):
        self.assertEqual(merge({"a": 1, "b": 2}, {"b": 3}), {"a": 1, "b": 3})
        self.assertEqual(changes({"a": 1, "b": 2}, {"a": 1, "b": 3}), [("b", 2, 3)])

    def test_groups(self):
        base = {"w": {"x": 1, "y": 2}}
        self.assertEqual(merge(base, {"w": {"x": None, "z": [3]}}), {"w": {"y": 2, "z": [3]}})
        self.assertEqual(base, {"w": {"x": 1, "y": 2}})

    def test_names_and_kinds(self):
        old, new = {"a": {"b.c": 1}, "d": None}, {"a": {"b.c": True}}
        self.assertEqual(changes(old, new), [('a."b.c"', 1, True), ("d", None, MISSING)])


if __name__ == "__main__":
    unittest.main()
