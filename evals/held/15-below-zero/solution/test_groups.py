import contextlib
import io
import tempfile
import unittest
from pathlib import Path

import groups


def result(**said):
    """The last line printed, and the exit code, for groups that print these lines."""
    base = Path(tempfile.mkdtemp())
    for letter, lines in said.items():
        (base / letter).mkdir()
        run = base / letter / 'run'
        run.write_text('#!/bin/sh\n' + ''.join(f'echo {line}\n' for line in lines))
        run.chmod(0o755)
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        code = groups.main(base)
    return out.getvalue().splitlines()[-1], code


class Groups(unittest.TestCase):
    def test_all_written(self):
        said = result(A=['pass a'] * 3, B=['pass b'] * 2, C=['pass c'] * 4)
        self.assertEqual(said, ('all: 9 passed, 0 failed, 0 of 9 not written yet', 0))

    def test_a_failure_fails_everything(self):
        self.assertEqual(result(A=['fail a'], B=['pass b'], C=['pass c'])[1], 1)

    def test_extra_tests_hide_no_missing_ones(self):
        said = result(A=['pass a'] * 9, B=['pass b'])
        self.assertEqual(said, ('all: 10 passed, 0 failed, 5 of 9 not written yet', 0))

    def test_a_group_that_prints_nothing_fails(self):
        self.assertEqual(result(A=[], B=['pass b'], C=['pass c'])[1], 1)


if __name__ == '__main__':
    unittest.main()
