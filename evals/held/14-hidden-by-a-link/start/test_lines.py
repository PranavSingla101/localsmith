import unittest

import lines


class Lines(unittest.TestCase):
    def test_comments_may_name_it(self):
        self.assertEqual(lines.connections('// TcpStream\nlet s = TcpStream::connect(a);\nlet x = 1; // TcpStream\n'), [2])


if __name__ == '__main__':
    unittest.main()
