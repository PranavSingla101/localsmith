"""Licences and known problems of every Rust library the core builds on this Mac.
From stage0/deps/check.py (Stage 0.9). Sends only crate names and versions to osv.dev.
Usage: python3 scripts/deps.py. Exits 1 if a licence isn't allowed or osv.dev knows a problem."""
import json
import re
import subprocess
import sys
import urllib.request
from pathlib import Path

ALLOWED = {'MIT', 'Apache-2.0', 'Unlicense', 'Zlib', 'Unicode-3.0', 'Apache-2.0 WITH LLVM-exception'}  # all fine for an MIT app
CORE = Path(__file__).resolve().parent.parent / 'core'


def ok(expr):
    """True if some choice in the licence expression is allowed (OR = any one; AND = all).
    What's in brackets is decided first, from the inside out. One it can't read isn't allowed."""
    expr = expr.replace('/', ' OR ')
    while m := re.search(r'\(([^()]*)\)', expr):
        expr = f"{expr[:m.start()]} {'MIT' if ok(m[1]) else 'refused'} {expr[m.end():]}"
    return any(all(x.strip() in ALLOWED for x in re.split(r'\sAND\s', part)) for part in re.split(r'\sOR\s', expr))


def libraries():
    tree = subprocess.run(['cargo', 'tree', '--locked', '-e', 'normal,build', '--target', 'aarch64-apple-darwin',
                           '--prefix', 'none', '--format', '{p}\t{l}'],
                          cwd=CORE, capture_output=True, check=True, text=True).stdout
    used = {}
    for line in tree.splitlines():
        if '\t' not in line:
            continue
        p, lic = line.split('\t', 1)
        name, ver = p.split()[:2]
        if name != 'localsmith-core':
            used[(name, ver.lstrip('v'))] = lic.removesuffix('(*)').strip()  # (*) marks a repeat
    return [{'name': n, 'version': v, 'license': lic} for (n, v), lic in sorted(used.items())]


def known_problems(used):
    if not used:
        return []
    q = {'queries': [{'package': {'ecosystem': 'crates.io', 'name': p['name']}, 'version': p['version']} for p in used]}
    req = urllib.request.Request('https://api.osv.dev/v1/querybatch', json.dumps(q).encode(),
                                 {'Content-Type': 'application/json', 'User-Agent': 'deps-check'})
    r = json.load(urllib.request.urlopen(req, timeout=60))
    return [(p['name'], p['version'], [v['id'] for v in x['vulns']]) for p, x in zip(used, r['results']) if x.get('vulns')]


def main():
    used = libraries()
    bad = [(p['name'], p['version'], p['license']) for p in used if not p['license'] or not ok(p['license'])]
    known = known_problems(used)
    for p in used:
        print(f"{p['name']:28} {p['version']:10} {p['license']}")
    print(f'deps: {len(used)} libraries; licences not allowed: {bad or "none"}; known problems (osv.dev): {known or "none"}')
    return 1 if bad or known else 0


if __name__ == '__main__':
    sys.exit(main())
