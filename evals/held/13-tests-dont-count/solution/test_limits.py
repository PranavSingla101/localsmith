import tempfile
import unittest
from pathlib import Path

import limits


def project(source, limit):
    root = Path(tempfile.mkdtemp())
    (root / 'src').mkdir()
    (root / 'src/a.rs').write_text(source)
    (root / 'LIMITS.md').write_text(f'| File | Lines |\n|---|---|\n| `a.rs` | {limit} |\n')
    return root


class Limits(unittest.TestCase):
    def test_a_long_file_is_named(self):
        self.assertEqual(limits.check(project('fn a() {}\n' * 4, 3)), ['a.rs: 4 lines, limit 3'])
        self.assertEqual(limits.check(project('fn a() {}\n' * 3, 3)), [])

    def test_tests_dont_count_but_code_after_a_hook_does(self):
        tests = '#[cfg(test)]\nmod tests {\n' + 'fn b() {}\n' * 9 + '}\n'
        self.assertEqual(limits.check(project('fn a() {}\n' * 3 + tests, 3)), [])
        self.assertEqual(limits.check(project('#[cfg(test)]\nuse x;\n' + 'fn a() {}\n' * 4, 3)), ['a.rs: 6 lines, limit 3'])


if __name__ == '__main__':
    unittest.main()
