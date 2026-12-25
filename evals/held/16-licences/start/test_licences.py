import unittest

from licences import ok


class Licences(unittest.TestCase):
    def test_a_choice(self):
        self.assertTrue(ok('MIT OR GPL-3.0'))
        self.assertTrue(ok('MIT/Apache-2.0'))
        self.assertFalse(ok('MIT AND GPL-3.0'))
        self.assertFalse(ok('GPL-3.0'))


if __name__ == '__main__':
    unittest.main()
