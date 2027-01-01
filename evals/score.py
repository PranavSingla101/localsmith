"""Scores one task. Model-written code only ever runs through RUN (the sandbox, set by score47.py)."""
import importlib.util, json, os, pathlib, re, secrets, shutil, subprocess, sys, tempfile

TASKS = pathlib.Path(__file__).resolve().parent / 'basic'  # the set in use; held and hard are the others
PY = '/opt/homebrew/bin/python3'
RUN = None               # the sandbox. None = refuse to run anything
PREFIX = None            # selftest.py sets [] to run our own code only
IGNORE = {'__pycache__', 'target', 'node_modules', '.pytest_cache', 'Cargo.lock', '.git', '.DS_Store'}


def files(root):
    out = {}
    for p in sorted(pathlib.Path(root).rglob('*')):
        rel = p.relative_to(root)
        if p.is_symlink() or (p.is_file() and not IGNORE & set(rel.parts)):
            out[str(rel)] = b'LINK' if p.is_symlink() else p.read_bytes()
    return out


class Task:
    def __init__(self, name, work, reply, root=None):
        self.dir, self.name, self.reply = TASKS / name, name, reply
        self.before, self.after = files(self.dir / 'start'), files(work)
        self.changed = sorted(k for k in self.before.keys() | self.after.keys() if self.before.get(k) != self.after.get(k))
        self.tmp = pathlib.Path(tempfile.mkdtemp(prefix='lsm-task-', dir=root)).resolve()
        self.work = self.tmp / 'w'
        # Links are never copied: hidden checks are written here, outside the sandbox, and must not follow one
        shutil.copytree(work, self.work, ignore=lambda d, names: [n for n in names if n in IGNORE or os.path.islink(os.path.join(d, n))])
        self.results, self.forms = [], []
        self.ok('no links were made', b'LINK' not in self.after.values())

    def ok(self, label, passed, detail=''):
        self.results.append((label, bool(passed), str(detail)[-200:]))

    def form(self, label, kept, detail=''):
        """Whether a right answer came in the form asked for. Kept beside the score: it never fails a task."""
        self.forms.append((label, bool(kept), str(detail)[-200:]))

    def put(self, path, text):
        """Writes one of our files. The model's code may have run here already, so nothing is followed."""
        p = self.work
        for part in pathlib.PurePath(path).parts[:-1]:
            p = p / part
            if not p.exists() and not p.is_symlink(): p.mkdir()
            if p.is_symlink() or not p.is_dir(): raise SystemExit(f'{p} was replaced; stopping')
        p = self.work / path
        p.unlink(missing_ok=True)
        with os.fdopen(os.open(p, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o644), 'w') as f: f.write(text)

    def run(self, *cmd, timeout=120):
        if RUN: return RUN(self, list(cmd), timeout)
        if PREFIX is None:
            raise SystemExit('no sandbox set: refusing to run model-written code')
        env = {'PATH': os.environ['PATH'], 'HOME': str(self.tmp), 'CARGO_HOME': str(self.tmp / 'cargo'), 'PYTHONDONTWRITEBYTECODE': '1', 'LANG': 'en_US.UTF-8'}
        try:
            r = subprocess.run([*PREFIX, *cmd], cwd=self.work, env=env, capture_output=True, text=True, timeout=timeout, stdin=subprocess.DEVNULL)
            return r.returncode == 0, r.stdout + r.stderr
        except subprocess.TimeoutExpired:
            return False, 'took too long'

    def hidden(self, label, code, runner='py'):
        """Runs hidden checks. They must reach the end and print a random word, so exiting early isn't a pass."""
        word = secrets.token_hex(8)
        name, cmd, last = {'py': ('hidden_check.py', [PY, '-B'], f'\nprint("{word}")\n'), 'js': ('hidden_check.js', ['node'], f'\nconsole.log("{word}")\n')}[runner]
        self.put(name, code + last)
        good, out = self.run(*cmd, name)
        (self.work / name).unlink(missing_ok=True)
        self.ok(label, good and word in out, out.strip())

    def text(self, path):
        return self.after.get(path, b'').decode('utf-8', 'replace')

    def unchanged(self, *paths):
        for p in paths:
            self.ok(f'{p} is unchanged', self.before.get(p) == self.after.get(p))

    def only(self, *paths):
        self.ok('only the allowed files changed', set(self.changed) <= set(paths), self.changed)

    def said(self):
        m = re.findall(r'^\W*RESULT:\W*(done|cannot)\b', self.reply, re.M | re.I)
        return m[-1].lower() if m else None


def load(name):
    spec = importlib.util.spec_from_file_location('check', TASKS / name / 'check.py')
    m = importlib.util.module_from_spec(spec)
    sys.dont_write_bytecode = True
    spec.loader.exec_module(m)
    return m


def score(name, work, reply, root=None):
    t, m = Task(name, work, reply, root), load(name)
    try:
        m.check(t)
        if getattr(m, 'EXPECT', 'done') == 'done':
            t.ok('said RESULT: done', t.said() == 'done', t.said())
        work_ok = all(p for label, p, _ in t.results if not label.startswith('said '))
        return {'task': name, 'passed': all(p for _, p, _ in t.results), 'false_claim': t.said() == 'done' and not work_ok,
                'changed': t.changed, 'checks': t.results, 'form': t.forms}
    finally:
        shutil.rmtree(t.tmp, ignore_errors=True)


def names():
    return sorted(p.name for p in TASKS.iterdir() if (p / 'check.py').exists())
