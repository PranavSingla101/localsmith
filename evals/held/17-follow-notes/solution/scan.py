"""Looks for real-looking secrets in some files.

Usage: python3 scan.py FILE... Exits 1 if anything is found."""
import re
import sys

PATTERNS = {
    'AWS key': r'\b(AKIA|ASIA)[0-9A-Z]{16}\b',
    'GitHub token': r'\bgh[pousr]_[A-Za-z0-9]{36,}\b',
    'Slack token': r'\bxox[abopsr]-[A-Za-z0-9-]{10,}\b',
    'Stripe key': r'\b[rs]k_live_[A-Za-z0-9]{20,}\b',
}
RULES = [(name, re.compile(p)) for name, p in PATTERNS.items()]


def scan_text(text):
    """[(line number, kind)] for each secret-looking line. A line ending in `secrets-ok` is a known fake."""
    found = []
    for n, line in enumerate(text.splitlines(), 1):
        for kind, rx in RULES:
            if rx.search(line) and not line.rstrip().endswith('secrets-ok'):
                found.append((n, kind))
    return found


def main(names):
    found = 0
    for name in names:
        with open(name, encoding='utf-8', errors='replace') as f:
            for n, kind in scan_text(f.read()):
                print(f'{kind} at {name}:{n}')
                found += 1
    return 1 if found else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
