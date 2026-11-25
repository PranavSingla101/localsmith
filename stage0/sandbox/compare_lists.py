"""Does every name in GUARDRAILS sections 8 and 9 have a rule? Reads the guardrails themselves, so the two can't drift apart. No sandbox.
python3 compare_lists.py [rules file]"""
import pathlib, re, sys
sys.dont_write_bytecode = True
import lists as l
HERE = pathlib.Path(__file__).resolve().parent


def listed(text):
    """(secret names, control names), as written in the guardrails."""
    a = text.split('**Treated as secret**', 1)[1].split('- Names you add', 1)[0]
    b = text.split('## 9. Control files', 1)[1].split('- Editing one', 1)[0]
    tick = lambda s: [x for x in re.findall(r'`([^`]+)`', s)]
    return [x for x in tick(a) if x not in ('.example', '.sample', '.template')], tick(b)


def samples(name):
    """File paths a listed name stands for."""
    if name in ('.ssh', '.aws', '.gnupg', '.kube'): return [f'/p/{name}/x', f'/p/{name.upper()}/y', f'/p/sub/{name}/a/b']
    if name.endswith('/**'): return [f'/p/{name[:-3].replace("*", "x")}/x', f'/p/sub/{name[:-3].replace("*", "x")}/x']
    out = [f'/p/{name.replace("*", r)}' for r in (('x', 'y.json') if '*' in name else ('',))]
    return [p for p in out + [p.upper().replace('/P/', '/p/') for p in out] + [p.replace('/p/', '/p/sub/') for p in out]]


def missing(text, secret=l.secret, control=l.control):
    s, c = listed(text)
    return [n for n in s if not all(secret(p) for p in samples(n))] + [n for n in c if not all(control(p) for p in samples(n))]


def in_rules(rules):
    """The patterns in the rules file must be exactly the ones in lists.py."""
    return [p for p in l.EVERYWHERE + [l.SAMPLE] + l.WORDS + [l.CODE_END] + l.DATA + l.DIRS + l.CONTROL_RES if f'(regex #"{p}")' not in rules]


if __name__ == '__main__':
    rules = (HERE / (sys.argv[1] if len(sys.argv) > 1 else 'profile-7.sb')).read_text()
    s, c = listed((HERE.parent.parent / 'GUARDRAILS.md').read_text())
    bad = missing((HERE.parent.parent / 'GUARDRAILS.md').read_text()), in_rules(rules)
    print(f'{len(s)} secret and {len(c)} control names listed; without a rule: {bad[0] or "none"}; patterns not in the rules: {len(bad[1])}'); sys.exit(any(bad))
