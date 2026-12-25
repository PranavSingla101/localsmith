import unittest

from editor import Document


class DocumentTest(unittest.TestCase):
    def test_edits(self):
        d = Document("hello")
        d.insert(5, "!")
        d.delete(0, 1)
        self.assertEqual(d.text, "ello!")

    def test_undo_and_redo(self):
        d = Document("hello")
        d.delete(0, 1)
        self.assertTrue(d.undo())
        self.assertEqual(d.text, "hello")
        self.assertTrue(d.redo())
        self.assertEqual(d.text, "ello")
        self.assertFalse(d.redo())

    def test_typing_is_one_step(self):
        d = Document()
        for i, letter in enumerate("ab cd"):
            d.insert(i, letter)
        d.undo()
        self.assertEqual(d.text, "ab ")

    def test_together(self):
        d = Document("a")
        with d.together():
            d.insert(1, "bc")
            d.delete(0, 1)
        d.undo()
        self.assertEqual(d.text, "a")


if __name__ == "__main__":
    unittest.main()
