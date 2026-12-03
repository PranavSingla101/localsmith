"""A small MCP client over HTTP for neo, no library: a model of what browser.rs will do (ARCHITECTURE section 12)."""
import json, urllib.request, urllib.error

ADDRESS = 'http://127.0.0.1:9010/mcp'


class McpError(RuntimeError):
    pass


class Mcp:
    def __init__(self, address=ADDRESS, timeout=60):
        self.address, self.timeout, self.session, self.next = address, timeout, None, 1

    def _post(self, body):
        head = {'Content-Type': 'application/json', 'Accept': 'application/json, text/event-stream'}
        if self.session: head['Mcp-Session-Id'] = self.session
        req = urllib.request.Request(self.address, json.dumps(body).encode(), head, method='POST')
        try:
            with urllib.request.urlopen(req, timeout=self.timeout) as r:
                self.session = r.headers.get('Mcp-Session-Id') or self.session
                kind, raw = r.headers.get('Content-Type', ''), r.read().decode('utf-8', 'replace')
        except urllib.error.HTTPError as e:
            raise McpError(f'HTTP {e.code}: {e.read()[:300]!r}')
        if not raw.strip(): return None
        if 'text/event-stream' in kind:                       # one or more "data:" events; keep the reply to our id
            out = None
            for block in raw.split('\n\n'):
                data = '\n'.join(l[5:].lstrip() for l in block.split('\n') if l.startswith('data:'))
                if data:
                    msg = json.loads(data)
                    if msg.get('id') == body.get('id'): out = msg
            return out
        return json.loads(raw)

    def call(self, method, params=None):
        body = {'jsonrpc': '2.0', 'id': self.next, 'method': method, 'params': params or {}}
        self.next += 1
        reply = self._post(body)
        if reply is None: raise McpError(f'no reply to {method}')
        if 'error' in reply: raise McpError(f'{method}: {reply["error"]}')
        return reply['result']

    def notify(self, method, params=None):
        self._post({'jsonrpc': '2.0', 'method': method, 'params': params or {}})

    def open(self):
        info = self.call('initialize', {'protocolVersion': '2025-06-18', 'capabilities': {},
                                        'clientInfo': {'name': 'localsmith-probe', 'version': '0'}})
        self.notify('notifications/initialized')
        return info

    def tools(self):
        out, cursor = [], None
        while True:
            r = self.call('tools/list', {'cursor': cursor} if cursor else {})
            out += r.get('tools', []); cursor = r.get('nextCursor')
            if not cursor: return out

    def tool(self, name, args):
        """Calls a tool; returns (text, structured, is_error)."""
        r = self.call('tools/call', {'name': name, 'arguments': args})
        text = '\n'.join(c.get('text', '') for c in r.get('content', []) if c.get('type') == 'text')
        return text, r.get('structuredContent'), bool(r.get('isError'))
