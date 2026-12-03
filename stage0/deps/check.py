"""Stage 0.9: licences and known problems of every Rust library the core would build on macOS.
Sends only crate names and versions to osv.dev. Run from this folder after `cargo generate-lockfile`."""
import json, subprocess, sys, urllib.request

ALLOWED = {'MIT', 'Apache-2.0', 'Unlicense', 'Zlib', 'Unicode-3.0', 'Apache-2.0 WITH LLVM-exception'}   # all fine for an MIT app
tree = subprocess.run(['cargo', 'tree', '--locked', '-e', 'normal,build', '--target', 'aarch64-apple-darwin', '--prefix', 'none',
                       '--format', '{p}\t{l}'], capture_output=True, check=True, text=True).stdout
used = {}
for line in tree.splitlines():
    if '\t' not in line: continue
    p, lic = line.split('\t', 1); name, ver = p.split()[:2]
    if name != 'deps-check': used[(name, ver.lstrip('v'))] = lic.strip()
used = [{'name': n, 'version': v, 'license': l} for (n, v), l in sorted(used.items())]

def ok(expr):
    """True if some choice in the licence expression is allowed (OR = any one; AND = all)."""
    expr = expr.replace('/', ' OR ').replace('(', ' ').replace(')', ' ')
    return any(all(x.strip() in ALLOWED for x in part.split(' AND ')) for part in expr.split(' OR '))


bad = [(p['name'], p['version'], p['license']) for p in used if not p['license'] or not ok(p['license'])]
q = {'queries': [{'package': {'ecosystem': 'crates.io', 'name': p['name']}, 'version': p['version']} for p in used]}
r = json.load(urllib.request.urlopen(urllib.request.Request('https://api.osv.dev/v1/querybatch', json.dumps(q).encode(),
                                                            {'Content-Type': 'application/json', 'User-Agent': 'deps-check'}), timeout=60))
known = [(p['name'], p['version'], [v['id'] for v in x['vulns']]) for p, x in zip(used, r['results']) if x.get('vulns')]
for p in used: print(f"{p['name']:28} {p['version']:10} {p['license']}")
print(f'\n{len(used)} libraries built for this Mac (aarch64-apple-darwin); licences not allowed: {bad or "none"}; known problems (osv.dev): {known or "none"}')
sys.exit(1 if bad or known else 0)
