"""Stage 0.7: can the agent be kept to its own tabs, can redirects be caught, and can password fields and
button names be recognised? Uses only tabs it opens, plus a harmless no-match search on one of your tabs.
Your tabs' addresses and titles are never printed or saved: only how many there are and their owner field."""
import json, pathlib, re, sys
sys.dont_write_bytecode = True
from mcp import Mcp, McpError
import pages

out = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else '../results/browser1'); out.mkdir(parents=True, exist_ok=True)
holder = [0]; srv = pages.serve(holder); PORT = holder[-1]
HOME, OTHER = f'http://127.0.0.1:{PORT}', f'http://localhost:{PORT}'
R = {'port': PORT}
opened = {}                                         # page id -> connection, to close at the end


def tool(c, name, args):
    try: t, s, e = c.tool(name, args); return {'text': t, 's': s, 'err': e}
    except McpError as x: return {'text': str(x), 's': None, 'err': True, 'protocol_error': True}


def listing(c):
    return {p['page']: p for p in (tool(c, 'tabs', {'action': 'list'})['s'] or {}).get('pages', [])}


def new(c, url):
    r = tool(c, 'tabs', {'action': 'new', 'url': url})
    pid = (r['s'] or {}).get('page')
    if pid is not None: opened[pid] = c
    return pid, r


def url_of(c, pid): return listing(c).get(pid, {}).get('url')


a, b = Mcp(), Mcp(); a.open(); b.open()

# ---- 1. Own tabs ----
first = listing(a)
mine_before = {p for p, v in first.items()}
R['your_tabs'] = sum(1 for v in first.values() if v.get('ownership') == 'user')
R['owner_values_seen'] = sorted({str(v.get('ownership')) for v in first.values()})
pa, ra = new(a, HOME + '/landing')
pb, rb = new(b, HOME + '/landing')
la, lb = listing(a), listing(b)
R['ownership'] = {'a_sees_own': la[pa].get('ownership'), 'a_sees_bs': la[pb].get('ownership'), 'b_sees_as': lb[pa].get('ownership'),
                  'a_group': la[pa].get('groupId'), 'b_group': lb[pb].get('groupId'), 'labels': [la[pa].get('ownerLabel'), la[pb].get('ownerLabel')]}
user_page = next((p for p, v in la.items() if v.get('ownership') == 'user'), None)
cross = {}
for what, args in (('grep', {'over': 'content', 'pattern': 'zzqqxx-nothing', 'limit': 1}), ('snapshot', {'mode': 'interactive'}),
                   ('read', {'format': 'text'}), ('navigate', {'action': 'url', 'url': HOME + '/r302'}), ('act', {'kind': 'scroll', 'direction': 'down'})):
    r = tool(b, what, {'page': pa, **args})
    cross[f'b_{what}_on_a'] = {'refused': r['err'], 'says': r['text'][:160]}
if user_page is not None:                           # only a search that can't match: nothing of yours is read
    r = tool(a, 'grep', {'page': user_page, 'over': 'content', 'pattern': 'zzqqxx-nothing', 'limit': 1})
    cross['a_grep_on_your_tab'] = {'refused': r['err'], 'says': r['text'][:160]}
r = tool(b, 'tabs', {'action': 'close', 'page': pa}); cross['b_close_a'] = {'refused': r['err'], 'says': r['text'][:160]}
R['cross'] = cross
c = Mcp(); c.open()                                 # a reconnect: the same task on a new connection
lc = listing(c)
R['after_reconnect'] = {'a_page_reads_as': lc.get(pa, {}).get('ownership')}
r = tool(c, 'grep', {'page': pa, 'over': 'content', 'pattern': 'Landing', 'limit': 1})
R['after_reconnect']['grep_before_reclaim'] = {'refused': r['err'], 'says': r['text'][:160]}

# ---- 2. Redirects ----
red = {}
for path in ('/r302', '/chain', '/away', '/meta', '/js'):
    pid, r = new(a, HOME + path)
    s = r['s'] or {}
    red[path] = {'reported_in_reply': {k: s.get(k) for k in s if k not in ('contexts',)},
                 'origin_in_fence': (re.search(r'origin=(\S+?)\]', r['text']) or [None, None])[1],
                 'listed_url': url_of(a, pid)}
    n = tool(a, 'navigate', {'page': pid, 'action': 'url', 'url': HOME + path})
    red[path]['navigate_reply'] = {k: v for k, v in (n['s'] or {}).items() if k != 'contexts'}
    red[path]['navigate_fence'] = (re.search(r'origin=(\S+?)\]', n['text']) or [None, None])[1]
    red[path]['listed_after_navigate'] = url_of(a, pid)
pid, r = new(a, HOME + '/links')
before = set(listing(a))
g = tool(a, 'grep', {'page': pid, 'over': 'ax', 'pattern': 'Go away|New tab|Open popup'})['text']
refs = dict(re.findall(r'(Go away|New tab|Open popup)"?.*?\[ref=(e\d+)\]', g))
clicks = {}
for name in ('Go away', 'New tab', 'Open popup'):
    if name == 'Go away':
        x = tool(a, 'act', {'page': pid, 'kind': 'click', 'ref': refs.get(name), 'diff': 'summary'})
        clicks[name] = {'listed_url': url_of(a, pid), 'reply_mentions_url': OTHER in x['text'], 'err': x['err'], 'says': x['text'][:200]}
        tool(a, 'navigate', {'page': pid, 'action': 'back'})
        g = tool(a, 'grep', {'page': pid, 'over': 'ax', 'pattern': 'Go away|New tab|Open popup'})['text']
        refs = dict(re.findall(r'(Go away|New tab|Open popup)"?.*?\[ref=(e\d+)\]', g))
    else:
        x = tool(a, 'act', {'page': pid, 'kind': 'click', 'ref': refs.get(name), 'diff': 'summary'})
        now = listing(a); fresh = [p for p in now if p not in before and p not in opened]
        for p in fresh: opened[p] = a
        clicks[name] = {'new_tabs': [{'ownership': now[p].get('ownership'), 'group': now[p].get('groupId'), 'url': now[p].get('url')} for p in fresh],
                        'reply_mentions_new_tab': bool(re.search(r'new (tab|page)|opened page', x['text'], re.I)), 'says': x['text'][:200]}
        before = set(now)
R['redirects'], R['clicks'], R['a_group'] = red, clicks, R['ownership']['a_group']

# ---- 3. Password fields and button names ----
pid, r = new(a, HOME + '/form')
snap = tool(a, 'snapshot', {'page': pid, 'mode': 'full'})['text']
(out / 'form_snapshot.txt').write_text(snap)
R['form_snapshot_lines'] = [l for l in snap.split('\n') if '[ref=' in l]
fill = tool(a, 'act', {'page': pid, 'kind': 'fill', 'fields': [{'ref': m, 'value': 'not-a-real-value'} for m in re.findall(r'textbox "Notes".*?\[ref=(e\d+)\]', snap)][:1], 'diff': 'none'})
R['plain_fill_works'] = not fill['err']

# ---- clean up ----
for p, conn in list(opened.items()):
    tool(conn, 'tabs', {'action': 'close', 'page': p})
left = [p for p, v in listing(a).items() if v.get('ownership') != 'user']
R['left_after_cleanup'] = left
(out / 'result.json').write_text(json.dumps(R, indent=2))
print(json.dumps(R, indent=1)[:9000])
