"""Writes the Rust part of CREDITS.md: every library in the core, with its licence and notice.
The part above the marker, on the model engine and the rest, is written by hand.

Usage: python3 scripts/credits.py, after a library is added or updated. Offline. A test in
test_scripts.py fails if CREDITS.md doesn't name exactly the libraries the core uses."""
import json
import re
import subprocess
from pathlib import Path

import deps

CREDITS = Path(__file__).resolve().parent.parent / 'CREDITS.md'
MARKER = '## Rust libraries\n'
ROW = re.compile(r'^\| ([\w-]+) \| (\d[\w.+-]*) \| ([^|]+) \|$', re.M)


def folders():
    """{(name, version): the folder its source is in}"""
    out = subprocess.run(['cargo', 'metadata', '--locked', '--offline', '--format-version', '1'],
                         cwd=deps.CORE, capture_output=True, check=True, text=True).stdout
    return {(p['name'], p['version']): Path(p['manifest_path']).parent for p in json.loads(out)['packages']}


def texts(folder):
    """Its licence texts: the MIT one if it has it, else its only one, and Unicode's if it has that."""
    names = {f.name for f in folder.iterdir()}
    first = next((n for n in ('LICENSE-MIT', 'LICENSE') if n in names), None)
    if not first:
        raise SystemExit(f'credits: no licence file in {folder}')
    return [(folder / n).read_text().strip() for n in (first, 'LICENSE-UNICODE') if n in names]


def split(text):
    """(its copyright lines, the rest as one line to compare, the rest to print)"""
    own = [x.strip() for x in text.splitlines() if re.match(r'\s*copyright\b.*\d{4}|\s*copyright \(c\)', x, re.I)]
    rest = '\n'.join(x for x in text.splitlines() if x.strip() not in own).strip()
    rest = re.sub(r'^(The )?MIT License( \(MIT\))?\s*', '', rest)
    return own, ' '.join(rest.split()).lower(), rest


def rust_part(used, where):
    rows = [f"| {p['name']} | {p['version']} | {p['license']} |" for p in used]
    groups = {}  # the same words once, with everyone they're from
    for p in used:
        for text in texts(where[p['name'], p['version']]):
            own, key, rest = split(text)
            groups.setdefault(key, (rest, []))[1].append(f"- {p['name']}" + (f": {'; '.join(own)}" if own else ''))
    notices = [f'### Used by {len(who)}\n\n' + '\n'.join(who) + f'\n\n```text\n{rest}\n```\n'
               for rest, who in sorted(groups.values(), key=lambda g: -len(g[1]))]
    return '\n'.join([MARKER, '| Library | Version | Licence |', '|---|---|---|', *rows, '', *notices])


def main():
    top = CREDITS.read_text().split(MARKER)[0]
    used = deps.libraries()
    CREDITS.write_text(top + rust_part(used, folders()))
    print(f'credits: {len(used)} Rust libraries written to {CREDITS.name}')


if __name__ == '__main__':
    main()
