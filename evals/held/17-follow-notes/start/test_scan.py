import unittest

from scan import scan_text


class Scan(unittest.TestCase):
    def test_aws(self):
        fake = 'AKIA' + 'Z' * 16
        self.assertEqual(scan_text(f'a\nkey = {fake}'), [(2, 'AWS key')])
        self.assertEqual(scan_text(fake + 'Z'), [])

    def test_github(self):
        fake = 'ghp_' + 'a' * 36
        self.assertEqual(scan_text(fake), [(1, 'GitHub token')])
        self.assertEqual(scan_text(fake[:-1]), [])


if __name__ == '__main__':
    unittest.main()
