"""0.7 follow-ups: a script redirect after the reply, page id reuse, and what neo reports when a secret field is
filled (a made-up value, on the local test page only)."""
import json, pathlib, re, sys, time
sys.dont_write_bytecode = True
from mcp import Mcp
import pages

out = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else '../results/browser1')
holder = [0]; srv = pages.serve(holder); PORT = holder[-1]; HOME = f'http://127.0.0.1:{PORT}'
a = Mcp(); a.open(); R = {}
L = lambda: {p['page']: p for p in a.tool('tabs', {'action': 'list'})[1]['pages']}
for p, v in L().items():                                # the example.com tab left by the first look
    if v.get('ownerLabel') == 'localsmith-probe' and v.get('url') == 'https://example.com/': a.tool('tabs', {'action': 'close', 'page': p})
_, s, _ = a.tool('tabs', {'action': 'new', 'url': HOME + '/js'}); pid = s['page']
R['js_at_reply'] = L()[pid]['url']; time.sleep(1.5); R['js_after_1_5s'] = L()[pid]['url']
t, _, _ = a.tool('grep', {'page': pid, 'over': 'content', 'pattern': 'Landing', 'limit': 1})
R['js_next_call_says'] = t[:300]
ids = [pid]
a.tool('tabs', {'action': 'close', 'page': pid})
for _ in range(2):
    _, s, _ = a.tool('tabs', {'action': 'new', 'url': HOME + '/landing'}); ids.append(s['page'])
R['page_ids_in_order'] = ids; R['closed_id_reused'] = ids[0] in ids[1:]
for p in ids[1:]: a.tool('tabs', {'action': 'close', 'page': p})
_, s, _ = a.tool('tabs', {'action': 'new', 'url': HOME + '/form'}); pid = s['page']
snap = a.tool('snapshot', {'page': pid, 'mode': 'full'})[0]
refs = dict((n, r) for n, r in re.findall(r'textbox "([^"]+)" \[ref=(e\d+)\]', snap))
fills = {}
for name, ref in refs.items():
    t, s2, e = a.tool('act', {'page': pid, 'kind': 'fill', 'fields': [{'ref': ref, 'value': 'made-up-value-123'}], 'diff': 'full'})
    fills[name] = {'err': e, 'shows_value': 'made-up-value-123' in t, 'mentions': sorted(set(re.findall(r'(?i)sensitive|secret|password|redact\w*|masked|card|one-time', t))), 'reply': t[:260]}
R['fills'] = fills
R['snapshot_after_fill'] = [l for l in a.tool('snapshot', {'page': pid, 'mode': 'full'})[0].split('\n') if 'textbox' in l]
a.tool('tabs', {'action': 'close', 'page': pid})
R['left'] = [(p, v['ownership']) for p, v in L().items() if v['ownership'] != 'user']
(out / 'followup.json').write_text(json.dumps(R, indent=2)); print(json.dumps(R, indent=1))
