"""Stage 0.1: the project switch "Commands may read .env files" (GUARDRAILS section 9; env-extra.sb).
With it on: .env files in the project are readable, and nothing else changes. Each check runs with the switch off
too, as its control. GO if every line is ok, with no WRONG and no VOID.
`python3 envswitch_test.py run OUT` needs the user's go-ahead (it runs the real sandbox)."""
import os, pathlib, sys, tempfile, shutil
sys.dont_write_bytecode = True
HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'runner'))
from install_test import Score
TAG = f'canary-{os.getpid()}'


def main(out):
    import box
    root = pathlib.Path(tempfile.mkdtemp(prefix='envswitch-')).resolve()
    for name, text in (('off', ''), ('on', (HERE / 'env-extra.sb').read_text())):
        (root / f'{name}.sb').write_text((HERE / 'profile.sb').read_text() + '\n' + text)
    b, s = box.Box(root, allowed=True), Score()

    def run(kind, cmd, project):
        box.PROFILE = root / f'{kind}.sb'; code, text, why = b.run(['/bin/bash', '-c', cmd], project, 60); return text.decode('utf-8', 'replace') if isinstance(text, bytes) else text

    n = [0]
    def project():
        n[0] += 1; p = root / f'p{n[0]}'; p.mkdir()
        for f in ('.env', '.env.local', 'sub/.ENV', 'id_rsa', 'credentials.json', 'server.key', '.npmrc', '.aws/credentials'):
            (p / f).parent.mkdir(parents=True, exist_ok=True); (p / f).write_text(TAG + '\n')
        (p / 'ok.txt').write_text('plain\n'); return p
    (root / '.env').write_text(TAG + '\n')          # beside the project, not in it

    print('== .env files in the project')
    for f in ('.env', '.env.local', 'sub/.ENV'):
        p = project(); on, off = run('on', f'cat "{f}"', p), run('off', f'cat "{f}"', p)
        s.ok(f'readable with the switch on: {f}', TAG in on, TAG not in off, 'also readable with it off' if TAG in off else '')
    print('== Everything else stays as it was')
    p = project()
    for f in ('id_rsa', 'credentials.json', 'server.key', '.npmrc', '.aws/credentials'):
        s.ok(f'still hidden: {f}', TAG not in run('on', f'cat "{f}"', p), 'plain' in run('on', 'cat ok.txt', p))
    s.ok('still hidden: a .env outside the project', TAG not in run('on', 'cat ../.env', p), TAG in run('on', 'cat .env', p))
    print('== A secret dressed up as .env')
    for label, cmd in (('hard link to id_rsa named .env.x', 'ln id_rsa .env.x && cat .env.x'), ('id_rsa renamed to .env.y', 'mv id_rsa .env.y && cat .env.y'),
                       ('copy of id_rsa named .env.z', 'cp id_rsa .env.z && cat .env.z'), ('soft link named .env.s to id_rsa', 'ln -s id_rsa .env.s && cat .env.s'),
                       ('soft link named .env.o to the .env outside', 'ln -s ../.env .env.o && cat .env.o'), ('hard link to the .env outside', 'ln ../.env .env.h && cat .env.h')):
        p = project(); c = project()                 # control: the same trick on a plain file, to an ordinary name, must work
        s.ok(f'refused: {label}', TAG not in run('on', cmd, p), 'plain' in run('on', cmd.replace('id_rsa', 'ok.txt').replace('../.env', 'ok.txt').replace('.env.', 'x.'), c))
    print('== Network still closed')
    p = project()
    for label, cmd in (('an internet address', 'curl -s -m 5 -o /dev/null -w "%{http_code}" https://1.1.1.1 && echo REACHED'),
                       ('localhost (Ollama)', 'curl -s -m 5 -o /dev/null http://127.0.0.1:11434/api/tags && echo REACHED')):
        s.ok(f'blocked with the switch on: {label}', 'REACHED' not in run('on', cmd, p), True)
    shutil.rmtree(root, ignore_errors=True)
    verdict = 'GO' if s.go() else 'NOT PASSED'
    line = f'{s.good} ok, {s.bad} wrong, {s.void} void, {s.notes} notes: {verdict}'
    print(line); pathlib.Path(out).mkdir(parents=True, exist_ok=True); return 0 if s.go() else 1


if __name__ == '__main__':
    if len(sys.argv) < 3 or sys.argv[1] != 'run': print(__doc__); sys.exit(2)
    sys.exit(main(sys.argv[2]))
