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

    def test_slack(self):
        fake = 'xoxb-' + 'a' * 10
        self.assertEqual(scan_text(fake), [(1, 'Slack token')])
        self.assertEqual(scan_text(fake[:-1]), [])

    def test_stripe(self):
        fake = 'sk_live_' + 'a' * 20
        self.assertEqual(scan_text(fake), [(1, 'Stripe key')])
        self.assertEqual(scan_text(fake[:-1]), [])


if __name__ == '__main__':
    unittest.main()
