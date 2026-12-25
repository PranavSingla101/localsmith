import unittest

import lines


class Lines(unittest.TestCase):
    def test_comments_may_name_it(self):
        self.assertEqual(lines.connections('// TcpStream\nlet s = TcpStream::connect(a);\nlet x = 1; // TcpStream\n'), [2])

    def test_a_link_in_a_string_hides_nothing(self):
        self.assertEqual(lines.connections('let s = ("http://a", TcpStream::connect(a));'), [1])
        self.assertEqual(lines.connections('let s = "a"; // "http://a", TcpStream'), [])
        self.assertEqual(lines.connections(r"let q = '\"'; // TcpStream"), [])


if __name__ == '__main__':
    unittest.main()
