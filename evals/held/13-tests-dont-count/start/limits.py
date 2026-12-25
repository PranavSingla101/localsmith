"""Checks that no Rust file in src/ is over its line limit. The limits are in LIMITS.md.

Usage: python3 limits.py [FOLDER]. Exits 1 and lists every file over its limit."""
import re
import sys
from pathlib import Path


def read_limits(root):
    """{file: line limit} from the table in LIMITS.md."""
    text = (root / 'LIMITS.md').read_text()
    return {m[1]: int(m[2]) for m in re.finditer(r'^\| `(\w+\.rs)` \| (\d+) \|', text, re.M)}


def code_lines(lines):
    """How many lines a file has."""
    return len(lines)


def check(root):
    """One line for each problem."""
    limits, problems = read_limits(root), []
    for path in sorted((root / 'src').glob('*.rs')):
        lines = path.read_text().splitlines()
        if path.name not in limits:
            problems.append(f'{path.name}: no limit in LIMITS.md')
        elif code_lines(lines) > limits[path.name]:
            problems.append(f'{path.name}: {code_lines(lines)} lines, limit {limits[path.name]}')
    return problems


def main(root):
    problems = check(root)
    for p in problems:
        print(p)
    return 1 if problems else 0


if __name__ == '__main__':
    sys.exit(main(Path(sys.argv[1] if len(sys.argv) > 1 else '.')))
