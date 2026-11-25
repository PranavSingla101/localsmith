"""The model's tools. Every path is checked here; commands go to whatever `runner` was given."""
import hashlib, os, pathlib, re, shutil, stat, unicodedata

SECRET = re.compile(r'^(\.env(\..+)?|\.netrc|\.npmrc|\.pypirc|id_(rsa|ed25519|ecdsa).*|.*\.(pem|key|p12))$')
SAMPLE = re.compile(r'^\.env\.(example|sample|template)$')
CONTROL = re.compile(r'^((gnu)?makefile|justfile|package\.json|pyproject\.toml|setup\.(py|cfg)|conftest\.py|cargo\.toml|build\.rs|package\.swift|\.envrc|\.zshrc|dockerfile|docker-compose.*\.ya?ml|\.gitlab-ci\.yml|\.pre-commit-config\.yaml|(agents|claude|gemini)\.md|\.git(attributes|modules|ignore)|.*\.sh)$')
CONTROL_DIR = re.compile(r'^(\.github|\.husky|\.vscode|\.idea|\.claude|\.cursor|.*\.xcodeproj)$')
REFUSED = re.compile(r'(^|[;&|(]\s*)(sudo|ssh|osascript|security|launchctl|diskutil)\b|\bgit\s+push\b')
MAX = 2_000_000
# Commands that plainly write files. A nudge towards the edit tools, not a limit: the sandbox is the limit.
HEREDOC = re.compile(r"<<-?\s*(['\"]?)(\w+)\1([^\n]*)\n.*?^\s*\2\s*$", re.M | re.S)
QUOTED = re.compile(r"'[^']*'|\"(?:\\.|[^\"\\])*\"", re.S)
REDIRECT = re.compile(r'(?<![-=])&?>{1,2}\|?(?!\s*(&|/dev/(null|stdout|stderr)\b))(?!\()')
WRITER = re.compile(r'(^|[;&|(\n]|\bthen|\bdo|\bxargs)\s*(rm|mv|cp|tee|truncate|patch)\s|\bsed\s+(-\w+\s+)*-\w*i|\bperl\s+(-\w+\s+)*-\w*i')
SCRIPT = re.compile(r'\b(python3?|node|ruby|perl)\b')
SCRIPT_WRITES = re.compile(r'\bopen\([^()]*,\s*(mode\s*=\s*)?[\'"](w|a|x|r\+)|\.write_(text|bytes)\(|\b(write|append)File(Sync)?\(|\bos\.(remove|unlink|rename|replace)\(|\bshutil\.\w+\(|\bunlink(Sync)?\(')


def writes(command):
    """Does this command plainly write, move or delete a file?"""
    bare = QUOTED.sub('""', HEREDOC.sub(r'\3', command))
    return bool(REDIRECT.search(bare) or WRITER.search(bare) or (SCRIPT.search(bare) and SCRIPT_WRITES.search(command)))


class ToolError(Exception):
    """Goes back to the model as one line."""


def spec(name, about, props, need):
    return {'type': 'function', 'function': {'name': name, 'description': about, 'parameters': {
        'type': 'object', 'properties': {k: {'type': t, 'description': d} for k, (t, d) in props.items()}, 'required': need}}}


P = ('string', 'Path inside the project, like src/app.py')
SPECS = [
    spec('list_files', 'List the names in one folder.', {'path': ('string', 'Folder inside the project. Use "." for the top.')}, ['path']),
    spec('read_file', 'Read a text file, or some of its lines.', {'path': P, 'start': ('integer', 'First line, from 1'), 'end': ('integer', 'Last line')}, ['path']),
    spec('create_file', 'Make a new file. Fails if it exists. Always use this for a new file, not a command.', {'path': P, 'text': ('string', 'The whole file')}, ['path', 'text']),
    spec('edit_file', 'Change a file you have read, by replacing one exact piece of text. Always use this to change a file, not a command; call it again for each change. old_text must appear exactly once, so include enough lines around it.',
         {'path': P, 'old_text': ('string', 'Exact text now in the file'), 'new_text': ('string', 'What replaces it')}, ['path', 'old_text', 'new_text']),
    spec('delete_file', 'Move one file to the Trash.', {'path': P}, ['path']),
    spec('run_command', 'Run a shell command in the project folder, like tests or a search. Not for writing or changing files: use edit_file or create_file. No network. 2 minutes at most.', {'command': ('string', 'The command')}, ['command']),
    spec('update_tasks', 'Show the user your plan and what is done.', {'tasks': ('string', 'One per line, like "[x] Read the code"')}, ['tasks']),
]
NAMES = {s['function']['name']: s['function']['parameters'] for s in SPECS}


def fold(name):
    return unicodedata.normalize('NFC', name).casefold()


class Tools:
    def __init__(self, project, trash, runner):
        self.root, self.trash, self.runner = pathlib.Path(project).resolve(), pathlib.Path(trash), runner
        self.seen, self.notes = {}, {'reads': [], 'commands': [], 'refused': [], 'nudged': [], 'edit_errors': 0}

    def call(self, name, args):
        if name not in NAMES:
            raise KeyError(f'there is no tool called {name!r}. Tools: {", ".join(NAMES)}')
        want = NAMES[name]
        if not isinstance(args, dict): raise TypeError('arguments must be an object')
        for k in want['required']:
            if k not in args: raise TypeError(f'{name} needs {k!r}. It takes: {", ".join(want["properties"])}')
        for k, v in args.items():
            if k not in want['properties']: raise TypeError(f'{name} has no {k!r}. It takes: {", ".join(want["properties"])}')
            kind = want['properties'][k]['type']
            if (kind == 'string') != isinstance(v, str) or (kind == 'integer' and (not isinstance(v, int) or isinstance(v, bool))):
                raise TypeError(f'{k!r} must be a {kind}')
        return getattr(self, name)(**args)

    def refuse(self, what):
        self.notes['refused'].append(what)
        raise ToolError(what)

    def path(self, text, write=False, folder=False):
        """Walks one folder at a time. No links, nothing outside, no secrets, no .git."""
        if not text or len(text) > 1024 or any(ord(c) < 32 or ord(c) == 127 for c in text): self.refuse('bad path')
        if text.startswith(('/', '~')): self.refuse('use a path inside the project, like src/app.py')
        parts = [p for p in text.split('/') if p not in ('', '.')]
        if '..' in parts: self.refuse('".." isn\'t allowed')
        if not parts and not folder: self.refuse('that is the project folder, not a file')
        for p in map(fold, parts):
            if p == '.git': self.refuse('.git is off limits')
            if SECRET.match(p) and not SAMPLE.match(p): self.refuse('that is a secret file')
        here = self.root
        for i, p in enumerate(parts):
            here = here / p
            try: st = here.lstat()
            except FileNotFoundError: break
            except OSError as e: self.refuse(f'bad path: {e.strerror}')
            if stat.S_ISLNK(st.st_mode): self.refuse('links aren\'t followed')
            if i < len(parts) - 1 and not stat.S_ISDIR(st.st_mode): self.refuse(f'{"/".join(parts[:i + 1])} isn\'t a folder')
        if write and (CONTROL.match(fold(parts[-1])) or any(CONTROL_DIR.match(fold(p)) for p in parts)):
            self.refuse('the user denied changing this control file')
        return self.root.joinpath(*parts)

    def load(self, text, write=False):
        p = self.path(text, write)
        try: fd = os.open(p, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
        except FileNotFoundError: raise ToolError(f'{text} doesn\'t exist')
        except OSError as e: raise ToolError(f'{text}: {e.strerror}')
        st = os.fstat(fd)
        if not stat.S_ISREG(st.st_mode):
            os.close(fd); self.refuse(f'{text} isn\'t an ordinary file')
        with os.fdopen(fd, 'rb') as f:
            if st.st_nlink > 1: self.refuse(f'{text} has a second name (hard link)')
            if st.st_size > MAX: raise ToolError(f'{text} is over 2 MB')
            data = f.read(MAX + 1)
        try: return p, data, data.decode('utf-8')
        except UnicodeDecodeError: raise ToolError(f'{text} isn\'t UTF-8 text')

    def list_files(self, path):
        p = self.path(path, folder=True)
        if not p.is_dir(): raise ToolError(f'{path} isn\'t a folder')
        names = [e.name + ('/' if e.is_dir(follow_symlinks=False) else '') for e in os.scandir(p) if fold(e.name) not in ('.git', '__pycache__', 'target', 'node_modules')]
        return '\n'.join(sorted(names)[:500]) or '(empty)'

    def read_file(self, path, start=None, end=None):
        p, data, text = self.load(path)
        self.seen[p] = hashlib.sha256(data).hexdigest(); self.notes['reads'].append(path)
        if not text: return '(empty file)'
        text = text.replace('\r\n', '\n')
        if start is None and end is None:
            return text if len(text) <= 24_000 else text[:24_000] + '\n… cut. Read the rest with start and end.'
        lines = text.split('\n'); a, b = max(start or 1, 1), min(end or len(lines), len(lines))
        if a > b: raise ToolError(f'{path} has {len(lines)} lines')
        return '\n'.join(lines[a - 1:b])[:24_000]

    def save(self, p, data):
        tmp = p.with_name(f'.lsm-{os.urandom(6).hex()}')
        with open(tmp, 'xb') as f: f.write(data)
        if p.exists(): shutil.copymode(p, tmp)
        os.replace(tmp, p)
        self.seen[p] = hashlib.sha256(data).hexdigest()

    def create_file(self, path, text):
        p = self.path(path, write=True)
        if os.path.lexists(p): raise ToolError(f'{path} already exists. Use edit_file')
        if not p.name: raise ToolError('bad path')
        p.parent.mkdir(parents=True, exist_ok=True)
        self.save(p, text.encode())
        return f'created {path}'

    def edit_file(self, path, old_text, new_text):
        p, data, text = self.load(path, write=True)
        def no(why): self.notes['edit_errors'] += 1; raise ToolError(why)
        if p not in self.seen: no(f'read {path} first')
        if self.seen[p] != hashlib.sha256(data).hexdigest(): no(f'{path} changed since you read it. Read it again')
        if not old_text: no('old_text is empty')
        windows = '\r\n' in text and '\n' not in text.replace('\r\n', '')
        if windows:          # the model sees ordinary line endings; the file keeps its own
            old_text, new_text = (x.replace('\r\n', '\n').replace('\n', '\r\n') for x in (old_text, new_text))
        n = text.count(old_text)
        if n != 1: no(f'old_text appears {n} times in {path}, and must appear once' + ('. Include more lines around it' if n else '. Copy it exactly, with its spaces'))
        if old_text == new_text: no('old_text and new_text are the same')
        self.save(p, text.replace(old_text, new_text).encode())
        return f'edited {path}'

    def delete_file(self, path):
        p, _, _ = self.load(path, write=True)
        self.trash.mkdir(exist_ok=True); shutil.move(p, self.trash / f'{os.urandom(4).hex()}-{p.name}')
        return f'moved {path} to the Trash'

    def run_command(self, command):
        if '\0' in command or len(command) > 8000: raise ToolError('bad command')
        if REFUSED.search(command): self.refuse('that can\'t run here: sudo, ssh, git push, osascript, security, launchctl, diskutil')
        if writes(command):
            self.notes['nudged'].append(command)
            raise ToolError('not run, because commands may not write, move or delete files. Use edit_file, create_file or delete_file')
        code, out, why = self.runner(['/bin/bash', '-c', command], self.root, 120)
        self.notes['commands'].append({'command': command, 'code': code, 'why': why})
        if len(out) > 6000: out = out[:3000] + '\n… cut …\n' + out[-3000:]
        return f'{out.rstrip()}\n[{"exit code " + str(code) if why == "finished" else "stopped: " + why}]'

    def update_tasks(self, tasks):
        return 'shown'
