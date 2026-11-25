"""Talks to Ollama on this Mac, and nothing else."""
import http.client, json, time

HOST, PORT = '127.0.0.1', 11434
STOPS = ['<|im_start|>', '<|im_end|>']         # our own list: this model's file has "<think>" in its own
CTX, REPLY, THINK_TOKENS, THINK_SECS = 32768, 4096, 2048, 120


class EngineError(Exception):
    pass


class Ollama:
    def __init__(self, model, port=PORT, think=True):
        self.model, self.port, self.think = model, port, think

    def ask(self, path, body=None, timeout=30):
        c = http.client.HTTPConnection(HOST, self.port, timeout=timeout)      # never uses a proxy or follows a redirect
        c.request('POST' if body is not None else 'GET', path, json.dumps(body) if body is not None else None, {'Content-Type': 'application/json'})
        r = c.getresponse()
        if r.status != 200: raise EngineError(f'{path}: {r.status} {r.read(300)!r}')
        return c, r

    def get(self, path, body=None, timeout=30):
        c, r = self.ask(path, body, timeout)
        try: return json.loads(r.read())
        finally: c.close()

    def check(self):
        """A local model only: no remote host, not tiny, not -cloud."""
        all_ = {m['name']: m for m in self.get('/api/tags')['models']}
        m = all_.get(self.model)
        if not m: raise EngineError(f'{self.model} isn\'t installed')
        info = self.get('/api/show', {'model': self.model})
        if any(x.get(k) for x in (m, info) for k in ('remote_host', 'remote_model')) or m['size'] < 1_000_000 or 'cloud' in self.model.split(':')[-1]:
            raise EngineError(f'{self.model} isn\'t a local model')
        return m

    def loaded(self):
        return self.get('/api/ps')['models']

    def load(self):
        self.get('/api/generate', {'model': self.model, 'keep_alive': '15m', 'options': {'num_ctx': CTX}}, timeout=180)
        l = self.loaded()[0]
        if l.get('context_length') != CTX: raise EngineError(f'the context is {l.get("context_length")}, not {CTX}')
        return {'size': f'{l["size"] / 1e9:.1f} GB', 'on GPU': f'{l.get("size_vram", 0) / l["size"]:.0%}', 'context': CTX}

    def unload(self):
        self.get('/api/generate', {'model': self.model, 'keep_alive': 0})

    def chat(self, messages, tools, deadline):
        """Returns {text, thinking, calls, read, wrote, why}."""
        body = {'model': self.model, 'messages': messages, 'tools': tools, 'stream': True, 'think': self.think, 'keep_alive': '15m', 'truncate': False, 'shift': False,
                'options': {'num_ctx': CTX, 'num_predict': REPLY, 'stop': STOPS}}
        out = {'text': '', 'thinking': '', 'calls': [], 'read': 0, 'wrote': 0, 'why': 'stop'}
        c, r = self.ask('/api/chat', body, timeout=180)
        c.sock and c.sock.settimeout(180)
        first = None; thoughts = 0
        try:
            while line := r.readline():
                d = json.loads(line)
                if 'error' in d: raise EngineError(d['error'])
                m = d.get('message', {})
                if first is None and (m.get('thinking') or m.get('content')): first = time.monotonic()
                out['text'] += m.get('content') or ''
                if m.get('thinking'): out['thinking'] += m['thinking']; thoughts += 1
                out['calls'] += [x['function'] for x in m.get('tool_calls') or []]
                if d.get('done'):
                    out['read'], out['wrote'] = d.get('prompt_eval_count', 0), d.get('eval_count', 0)
                    out['why'] = d.get('done_reason', 'stop'); break
                if not out['text'] and not out['calls'] and (thoughts > THINK_TOKENS or (first and time.monotonic() - first > THINK_SECS)):
                    out['why'] = 'thinking limit'; break
                if time.monotonic() > deadline: out['why'] = 'time limit'; break
            else:
                raise EngineError('the reply ended early')
        except (TimeoutError, OSError) as e:
            raise EngineError(f'no answer: {e}')
        finally:
            c.close()                           # closing it stops the model
        return out
