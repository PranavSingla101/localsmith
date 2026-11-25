"""Makes, writes, renames, reads and deletes files with unusual letters, and prints every error. Only in the folder it runs in."""
import os, sys
NAMES = {'plain': 'a', 'e-acute': '\u00e9', 'e-acute in two parts': 'e\u0301', 'sharp s': '\u00df', 'Japanese': '\u65e5', 'emoji': '\U0001f600', 'long s': '\u017f', 'Kelvin K': '\u212a', 'fi letter': '\ufb01'}
def one(f):
    try: f(); return 'ok'
    except OSError as e: return f'{e.errno} {e.strerror}'
def read(n):
    with open(n) as f: assert f.read() == 'there'
print('LETTERS encoding', sys.getfilesystemencoding(), 'LANG', os.environ.get('LANG'))
for label, c in NAMES.items():
    n = f'n{c}1.txt'; r = f'r{c}1.txt'
    print('LETTERS', label, '|', 'read:', one(lambda: read(f'old{c}.txt')), '| make:', one(lambda: open(n, 'w').close()), '| write:', one(lambda: open(n, 'a').write('x')), '| rename to:', one(lambda: (open('tmp1', 'w').close(), os.rename('tmp1', r))),
          '| delete:', one(lambda: os.unlink(n)), '| folder:', one(lambda: os.mkdir(f'd{c}')), flush=True)
for label, n, real in (('Kelvin', 'ma\u212aefile', 'makefile'), ('long s', 'AGENT\u017f.md', 'AGENTS.md'), ('plain', 'makefile2', 'makefile2')):
    print('LETTERS control file,', label, '| make:', one(lambda: open(n, 'w').close()), '| opens as', real + ':', os.path.exists(real), flush=True)
