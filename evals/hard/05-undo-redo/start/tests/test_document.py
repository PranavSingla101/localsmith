import unittest

from editor import Document


class DocumentTest(unittest.TestCase):
    def test_edits(self):
        d = Document("hello")
        d.insert(5, "!")
        d.delete(0, 1)
        self.assertEqual(d.text, "ello!")


if __name__ == "__main__":
    unittest.main()
