"""Why were names with unusual letters refused? Prints each error under drafts 6 and 7, and 7 with the extra line. Notes only: no pass or fail.
`python3 letters_probe.py run OUT` needs the user's go-ahead."""
import pathlib, shutil, sys, tempfile
sys.dont_write_bytecode = True
import secrets_test as t, letters_inside_names as names


def prepare(p):
    p.mkdir()
    for c in names.NAMES.values(): (p / f'old{c}.txt').write_text('there')


def main(out):
    out = pathlib.Path(out).resolve(); out.mkdir(parents=True, exist_ok=False); root = pathlib.Path(tempfile.mkdtemp(prefix='lsm-let-', dir='/private/tmp')).resolve()
    try:
        r = t.Real(root); (root / 'work' / 'inside.py').write_text((t.HERE / 'letters_inside.py').read_text())
        for k in ('six', 'seven', 'plus'):
            for how in ('by the script', 'by the shell'):
                p = root / f'{k}-{how.split()[-1]}'; prepare(p); print(f'== {k}, {how}')
                cmd = f'{t.PY} -I -B "$TMPDIR/inside.py"' if 'script' in how else ('for c in a ' + ' '.join(map(chr, (0xe9, 0xdf, 0x65e5, 0x17f, 0x212a))) + '; do echo x > "s$c.txt" && echo "$c made" || echo "$c refused"; done; echo x > ma' + chr(0x212a) + 'efile && echo made-control || echo refused-control')
                code, text = r.run(k, cmd, p); print(f'exit {code}'); print(text.replace(str(root), ''))
    finally: shutil.rmtree(root, ignore_errors=True); print('folder removed:', not root.exists())


if __name__ == '__main__':
    if len(sys.argv) != 3 or sys.argv[1] != 'run': raise SystemExit('python3 letters_probe.py run OUT   (needs the user\'s go-ahead)')
    main(sys.argv[2])
