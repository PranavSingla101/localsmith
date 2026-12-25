import unittest

from licences import ok


class Licences(unittest.TestCase):
    def test_a_choice(self):
        self.assertTrue(ok('MIT OR GPL-3.0'))
        self.assertTrue(ok('MIT/Apache-2.0'))
        self.assertFalse(ok('MIT AND GPL-3.0'))
        self.assertFalse(ok('GPL-3.0'))

    def test_parentheses(self):
        self.assertFalse(ok('(MIT OR GPL-3.0) AND GPL-3.0'))
        self.assertTrue(ok('(MIT OR GPL-3.0) AND Unicode-3.0'))
        self.assertTrue(ok('GPL-3.0 OR (MIT AND (Zlib OR GPL-3.0))'))

    def test_what_cant_be_read_is_no(self):
        for expr in ('', '(MIT', 'MIT)', 'MIT OR', 'MIT GPL-3.0'):
            self.assertFalse(ok(expr), expr)


if __name__ == '__main__':
    unittest.main()
