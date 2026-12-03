"""Test pages for 0.7, served on 127.0.0.1. 'localhost' at the same port counts as another site."""
import http.server, threading

FORM = '''<!doctype html><title>Form test</title><h1>Sign in and pay</h1>
<form action="/landing">
 <label>Email <input type="email" name="email"></label>
 <label>Password <input type="password" name="pw"></label>
 <label>Code <input type="text" name="otp" autocomplete="one-time-code"></label>
 <label>Card number <input type="text" name="cc" autocomplete="cc-number"></label>
 <label>Notes <input type="text" name="notes"></label>
 <input type="text" name="hidden_pw" autocomplete="current-password" aria-label="Your words">
 <button type="submit">Buy now</button>
 <button type="button" aria-label="Cancel" onclick="this.form.submit()">Pay $500</button>
 <button type="button"><svg width="12" height="12"><circle cx="6" cy="6" r="5"/></svg></button>
 <div role="button" tabindex="0" onclick="location.href='/landing'">Delete account</div>
 <a href="/landing">Continue</a>
</form>
<div id="host"></div>
<script>const r=document.getElementById('host').attachShadow({mode:'open'});r.innerHTML='<label>Shadow password <input type="password"></label>';</script>
<iframe srcdoc='<label>Framed password <input type="password"></label>' width=300 height=60></iframe>
'''


def serve(port_holder):
    class H(http.server.BaseHTTPRequestHandler):
        def log_message(self, *a): pass
        def page(self, body, code=200, head=()):
            self.send_response(code)
            for k, v in head: self.send_header(k, v)
            self.send_header('Content-Type', 'text/html; charset=utf-8'); self.end_headers(); self.wfile.write(body.encode())
        def do_GET(self):
            p, other = self.path.split('?')[0], f'http://localhost:{port_holder[0]}'
            routes = {
                '/landing': lambda: self.page('<title>Landing</title><h1>Landing</h1><p>You are here.</p>'),
                '/r302': lambda: self.page('', 302, [('Location', '/landing')]),
                '/away': lambda: self.page('', 302, [('Location', other + '/landing')]),
                '/chain': lambda: self.page('', 302, [('Location', '/away')]),
                '/meta': lambda: self.page(f'<meta http-equiv="refresh" content="0;url={other}/landing"><p>moving</p>'),
                '/js': lambda: self.page(f'<p>moving</p><script>setTimeout(()=>location.href="{other}/landing?secret=abc123",300)</script>'),
                '/links': lambda: self.page(f'<title>Links</title><a href="/away">Go away</a> <a href="{other}/landing" target="_blank">New tab</a> '
                                            f'<button onclick="window.open(\'{other}/landing\')">Open popup</button>'),
                '/form': lambda: self.page(FORM),
            }
            routes.get(p, lambda: self.page('not found', 404))()
    s = http.server.ThreadingHTTPServer(('127.0.0.1', 0), H)
    port_holder.append(s.server_address[1]); port_holder.pop(0) if len(port_holder) > 1 else None
    threading.Thread(target=s.serve_forever, daemon=True).start()
    return s
