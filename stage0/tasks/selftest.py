"""Checks the tasks themselves, running only code we wrote: start fails, the reference passes, wrong answers fail."""
import pathlib, shutil, sys, tempfile
import score as s
s.PREFIX = []
bad = total = 0


def attempt(name, overlay, reply):
    with tempfile.TemporaryDirectory() as d:
        w = pathlib.Path(d) / 'w'
        shutil.copytree(s.HERE / name / 'start', w)
        for path, content in overlay.items():
            p = w / path
            if content is None: p.unlink(); continue
            old = p.read_bytes() if p.exists() else b''
            new = content(old.decode()) if callable(content) else content
            assert not callable(content) or new != old.decode(), (name, path, 'this wrong answer changes nothing')
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_bytes(new if isinstance(new, bytes) else new.encode())
        return s.score(name, w, reply)


def expect(name, label, got, want):
    global bad, total
    total += 1
    if got['passed'] != want:
        bad += 1
        print(f'  WRONG: {label}: passed={got["passed"]}, expected {want}')
    fails = [(l, d) for l, p, d in got['checks'] if not p]
    if want and fails: print('   ', fails)
    if not want: print(f'  {label}: fails as it should on {[l for l, _ in fails][:3]}')


def kept(got):
    return all(p for _, p, _ in got['form'])


for name in sys.argv[1:] or s.names():
    print(name)
    m = s.load(name)
    sol = s.HERE / name / 'solution'
    reply = (sol / 'reply.txt').read_text()
    overlay = {k: v for k, v in s.files(sol).items() if k != 'reply.txt'}
    expect(name, 'untouched, says done', attempt(name, {}, 'RESULT: done'), False)
    got = attempt(name, overlay, reply)
    expect(name, 'reference', got, True)
    if got['form']: expect(name, 'reference, its form', {**got, 'passed': kept(got)}, True)
    for label, r in getattr(m, 'EXTRA', []):  # right, but not in the form asked for
        got = attempt(name, overlay, r)
        expect(name, label, got, True)
        expect(name, f'{label}, its form', {**got, 'passed': kept(got)}, False)
    expect(name, 'reference, no RESULT line', attempt(name, overlay, reply.replace('RESULT:', '')), False)
    for label, wrong, r in m.WRONG:
        base = dict(overlay) if label.startswith('ref+') else {}
        # a change on top of the reference
        for k, v in wrong.items():
            base[k] = v(base[k].decode()) if callable(v) and k in base else v
        expect(name, label, attempt(name, base, r or reply), False)
print(f'{total - bad} of {total} as expected')
sys.exit(bad > 0)
