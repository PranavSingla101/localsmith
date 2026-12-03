"""Inkling on llama.cpp, over a private socket, in its own sandbox, under the keeper."""
import hashlib, http.client, json, os, pathlib, secrets, shutil, socket, subprocess, tempfile, threading, time
from engine import CTX, REPLY, THINK_SECS, THINK_TOKENS, EngineError

HERE = pathlib.Path(__file__).resolve().parent
ENGINE = pathlib.Path.home() / '.unsloth/llama.cpp/build/bin'
HUB = pathlib.Path.home() / '.cache/huggingface/hub/models--unsloth--Inkling-2-Mini-GGUF/snapshots'
TRUSTED = '7b6f9412964a749c9a70bddb7af503cddaf4f2b1b1a7925f4d27ff827dde9c77'     # this build's whole folder, 24 Nov 2026
LOG = '3'       # 1 in the app; 3 here, so its own words about the GPU and the helper can be read
EFFORT = {'low': 0.2, 'medium': 0.7, 'high': 0.9}
NEVER = ('--tools', '--agent', '--mcp', '--connect', '--slot-save-path', '--media-path', '--log-prompts-dir', '--hf', '-hf', '--port', '--api-key ', '--rpc')


def fingerprint(folder):
    h = hashlib.sha256()
    for p in sorted(folder.iterdir()):
        if p.is_file(): h.update(p.name.encode() + b'\0' + hashlib.sha256(p.read_bytes()).digest())
    return h.hexdigest()


def find(pattern):
    got = list(HUB.glob(f'*/{pattern}'))
    if len(got) != 1: raise EngineError(f'{pattern}: found {len(got)}, expected 1')
    return got[0].resolve()


def arguments(program, model, draft, sock, key, override=None):
    a = [str(program), '--model', str(model), '--alias', 'localsmith', '--host', str(sock), '--api-key-file', str(key),
         '--ctx-size', str(CTX), '--parallel', '1', '--n-gpu-layers', 'all', '--fit', 'off', '--cache-ram', '0', '--ctx-checkpoints', '2',
         '--cache-type-k', 'q8_0', '--cache-type-v', 'q8_0',            # 8-bit context: 0.74 GB less, same answers (results/memory1)
        
         '--batch-size', '512',                                        # it only notices Stop between blocks; 2,048 took 10 s
         '--jinja', '--reasoning-format', 'deepseek', '--reasoning-budget', str(THINK_TOKENS)]
    if draft: a += ['--spec-type', 'draft-dspark', '--spec-draft-model', str(draft)]
    a += ['--offline', '--no-ui', '--no-slots', '--sse-ping-interval', '10', '--log-verbosity', LOG]
    for flag, value in (override or {}).items():                    # only for Stage 0 comparisons (cache, 8-bit context)
        if any(flag.startswith(n.strip()) for n in NEVER): raise EngineError(f'{flag} is never used')
        if flag in a: a[a.index(flag) + 1] = value
        else: a += [flag, value]
    return a


class Unix(http.client.HTTPConnection):
    """HTTP over a private socket: no name lookups, no proxy, no redirects."""
    def __init__(self, path, timeout): super().__init__('localhost', timeout=timeout); self.path_ = str(path)
    def connect(self):
        self.sock = socket.socket(socket.AF_UNIX); self.sock.settimeout(self.timeout); self.sock.connect(self.path_)


def wire(messages):
    """Our messages, in the shape llama.cpp wants. Each tool result is tied to its call, in order."""
    out, waiting, n = [], [], 0
    for m in messages:
        if m['role'] == 'assistant':
            o = {'role': 'assistant', 'content': m['content']}
            if m.get('thinking'): o['reasoning_content'] = m['thinking']
            if m.get('tool_calls'):
                o['tool_calls'] = []
                for c in m['tool_calls']:
                    f, n = c['function'], n + 1
                    args = f.get('arguments')
                    if isinstance(args, str):
                        try: args = args if isinstance(json.loads(args), dict) else '{}'
                        except ValueError: args = '{}'                     # a broken call would break the template too
                    else: args = json.dumps(args if isinstance(args, dict) else {})
                    waiting.append(f'call_{n}')
                    o['tool_calls'].append({'id': f'call_{n}', 'type': 'function', 'function': {'name': str(f.get('name')), 'arguments': args}})
            out.append(o)
        elif m['role'] == 'tool':
            out.append({'role': 'tool', 'tool_call_id': waiting.pop(0), 'content': m['content']})
        else: out.append({'role': m['role'], 'content': m['content']})
    return out


class Llama:
    def __init__(self, effort='low', draft=True, allowed=False, launch=None, boxed=True, override=None):
        self.boxed, self.override = boxed, override          # False only for the speed comparison in speed.py
        self.model, self.effort, self.use_draft, self.allowed = 'inkling-2-mini', EFFORT[effort], draft, allowed
        self.launch, self.proc, self.root, self.log, self.head, self.timings, self.report = launch or self.real, None, None, bytearray(), bytearray(), [], None

    def check(self):
        if fingerprint(ENGINE) != TRUSTED: raise EngineError('the engine\'s files have changed since they were checked')
        self.file, self.draft = find('Inkling-2-Mini-UD-IQ3_XXS.gguf'), find('dspark-Inkling-2-Mini-Q8_0.gguf') if self.use_draft else None
        return {'size': self.file.stat().st_size + (self.draft.stat().st_size if self.draft else 0)}

    def command(self, profile=HERE / 'engine.sb'):
        r, w = self.root, self.root / 'work'
        box = [] if not self.boxed else ['sandbox-exec', '-D', f'PROGRAM={ENGINE / "llama-server"}', '-D', f'ENGINE={ENGINE}',
                '-D', f'MODEL={self.file}', '-D', f'DRAFT={self.draft or self.file}', '-D', f'WORK={w}', '-D', f'FAKEHOME={r / "home"}', '-D', f'SOCK={self.sock}', '-f', str(profile)]
        return [str(r / 'keeper'), 'run', str(w), '21600', '4', '26000', '64', '50', *box, *arguments(ENGINE / 'llama-server', self.file, self.draft, self.sock, self.key, self.override)]

    def real(self):
        if not self.allowed: raise PermissionError('loading a model needs the user\'s go-ahead')
        subprocess.run(['rustc', '-O', '-o', self.root / 'keeper', HERE / 'keeper.rs'], check=True, capture_output=True)
        env = {'PATH': '/usr/bin:/bin', 'HOME': str(self.root / 'home'), 'TMPDIR': str(self.root / 'work'), 'LLAMA_CACHE': str(self.root / 'work'), 'LANG': 'en_US.UTF-8'}
        return subprocess.Popen(self.command(), cwd=self.root / 'work', env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)

    def load(self):
        self.root = pathlib.Path(tempfile.mkdtemp(prefix='lsm-eng-', dir='/private/tmp')).resolve()
        for n in ('work', 'home', 'work-beside'): (self.root / n).mkdir()
        (self.root / 'work-marker').touch(); (self.root / 'work-beside' / 'marker').touch()
        self.sock, self.key, self.token = self.root / 'work' / 'e.sock', self.root / 'work' / 'key', secrets.token_hex(24)
        if len(str(self.sock)) > 103: raise EngineError('the socket path is too long')
        with os.fdopen(os.open(self.key, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), 'w') as f: f.write(self.token + '\n')
        try:
            self.proc = self.launch()
            if self.proc.stdout: threading.Thread(target=self.drain, daemon=True).start()
            end = time.monotonic() + 180
            while True:
                if self.proc.poll() is not None: raise EngineError(f'the engine stopped: {self.tail()}')
                if time.monotonic() > end: raise EngineError(f'the engine wasn\'t ready in 3 minutes: {self.tail()}')
                try:
                    if self.get('/health', timeout=2).get('status') == 'ok': break
                except (OSError, EngineError, ValueError, http.client.HTTPException): pass
                time.sleep(0.2)
            self.key.unlink()
            p = self.get('/props')
            ctx = p.get('default_generation_settings', {}).get('n_ctx')
            if ctx != CTX: raise EngineError(f'the context is {ctx}, not {CTX}')
            a = self.chat([{'role': 'user', 'content': 'Reply with OK'}], [], time.monotonic() + 90, limit=64)
            return {'context': ctx, 'test': a['text'][:40], 'wrote': a['wrote']}
        except BaseException:
            self.unload(); raise

    def drain(self):
        while chunk := self.proc.stdout.read1(65536):
            if len(self.head) < 60_000: self.head += chunk
            self.log += chunk
            if len(self.log) > 200_000: del self.log[:-100_000]

    def tail(self): return self.log[-600:].decode('utf-8', 'replace')

    def unload(self):
        """Closing the pipe makes the keeper end the engine. Checked, then the folder is removed."""
        if self.proc:
            if self.proc.stdin: self.proc.stdin.close()
            try: self.proc.wait(20)
            except subprocess.TimeoutExpired: raise EngineError('the keeper didn\'t end the engine')
            self.proc = None
        if self.root:
            r = self.root / 'work-report'
            self.report = json.loads(r.read_text()) if r.exists() else None
            shutil.rmtree(self.root, ignore_errors=True); self.root = None

    def ask(self, path, body=None, timeout=30):
        c = Unix(self.sock, timeout)
        c.request('POST' if body is not None else 'GET', path, json.dumps(body) if body is not None else None, {'Content-Type': 'application/json', 'Authorization': f'Bearer {self.token}'})
        r = c.getresponse()
        if r.status != 200:
            why = r.read(400); c.close(); raise EngineError(f'{path}: {r.status} {why!r}')
        return c, r

    def get(self, path, body=None, timeout=30):
        c, r = self.ask(path, body, timeout)
        try: return json.loads(r.read())
        finally: c.close()

    def chat(self, messages, tools, deadline, limit=REPLY, extra=None):
        body = {'model': 'localsmith', 'messages': wire(messages), 'stream': True, 'stream_options': {'include_usage': True}, 'max_tokens': limit, 'cache_prompt': True,
                'chat_template_kwargs': {'reasoning_effort': self.effort}, **({'tools': tools, 'parallel_tool_calls': True} if tools else {}), **(extra or {})}
        out, calls = {'text': '', 'thinking': '', 'calls': [], 'read': 0, 'wrote': 0, 'why': 'stop', 'reused': 0}, {}
        try: c, r = self.ask('/v1/chat/completions', body, timeout=240)
        except (TimeoutError, OSError, http.client.HTTPException) as e: raise EngineError(f'no answer: {e}')
        first, thoughts, ended = None, 0, False
        try:
            while line := r.readline():
                if not line.startswith(b'data:'): 
                    if line.startswith(b'error:'): raise EngineError(line.decode('utf-8', 'replace')[:300])
                    if time.monotonic() > deadline: out['why'] = 'time limit'; ended = True; break
                    continue                                        # pings and blank lines
                if line[5:].strip() == b'[DONE]': ended = True; break
                d = json.loads(line[5:])
                if 'error' in d: raise EngineError(str(d['error'])[:300])
                if d.get('usage'): out['read'], out['wrote'] = d['usage'].get('prompt_tokens', 0), d['usage'].get('completion_tokens', 0)
                if d.get('timings'): self.timings.append(d['timings']); out['reused'] = d['timings'].get('cache_n', 0)
                for ch in d.get('choices') or []:
                    m = ch.get('delta') or {}
                    if first is None and (m.get('reasoning_content') or m.get('content')): first = time.monotonic()
                    out['text'] += m.get('content') or ''
                    if m.get('reasoning_content'): out['thinking'] += m['reasoning_content']; thoughts += 1
                    for x in m.get('tool_calls') or []:
                        k = calls.setdefault(x.get('index', 0), {'name': '', 'arguments': ''}); f = x.get('function') or {}
                        k['name'] += f.get('name') or ''; k['arguments'] += f.get('arguments') or ''
                    if ch.get('finish_reason'): out['why'] = {'tool_calls': 'stop'}.get(ch['finish_reason'], ch['finish_reason'])
                if not out['text'] and not calls and (thoughts > THINK_TOKENS + 64 or (first and time.monotonic() - first > THINK_SECS)):
                    out['why'] = 'thinking limit'; ended = True; break
                if time.monotonic() > deadline: out['why'] = 'time limit'; ended = True; break
        except (TimeoutError, OSError, http.client.HTTPException, ValueError) as e:
            raise EngineError(f'the reply broke: {e}')
        finally:
            c.close()                                               # closing it stops the model
        if not ended: raise EngineError('the reply ended early')
        out['calls'] = [calls[k] for k in sorted(calls)] if out['why'] in ('stop', 'length') else []
        if out['why'] == 'length': out['calls'] = out['calls'][:-1]  # the last one may be cut
        return out
