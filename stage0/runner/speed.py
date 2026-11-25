"""Stage 0.2's last two tests. Speed: the same prompts inside and outside the sandbox. Stop: cut a reply and time it.
Decided before running: inside must read and write at 90% of outside or more; after a cut while writing, the engine
must be free within 1 second (more than it takes when idle). A cut while reading is measured, with 5 seconds as the aim.
`--inside` (the 512 block, 25 Nov): one load, in the sandbox only. Same Stop limits; speed must be 90% of speed1's inside run."""
import hashlib, json, pathlib, statistics, sys, threading, time
sys.dont_write_bytecode = True
import engine_llama as el
from engine import EngineError

SAME = {'temperature': 0, 'seed': 1, 'cache_prompt': False}
ROUNDS = 3
EARLIER = el.HERE.parent / 'results/speed1/result.json'
LINES = '\n'.join(f'def f{i}(a, b):\n    return a * {i * 7 % 101} + b - {i * 13 % 89}' for i in range(90))
PROMPTS = [('explain', 'Explain how a hash table handles collisions, in about 250 words.', 256),
           ('code', 'Write a Python class for a queue with a size limit: put, get and len, with type hints and docstrings. Only the code.', 256),
           ('read', LINES + '\n\nWhich function is defined last? Reply with its name only.', 64)]
TINY = [{'role': 'user', 'content': 'Reply with OK'}]


def soon(): return time.monotonic() + 240


def one(l, name, prompt, limit):
    t = time.monotonic()
    a = l.chat([{'role': 'user', 'content': prompt}], [], soon(), limit=limit, extra=SAME)
    e = l.timings[-1]
    if e.get('cache_n'): raise EngineError(f'{name}: {e["cache_n"]} tokens were reused, so reading wasn\'t measured')
    return {'name': name, 'wall': round(time.monotonic() - t, 2), **{k: e[k] for k in ('prompt_n', 'prompt_ms', 'predicted_n', 'predicted_ms')},
            'draft_n': e.get('draft_n', 0), 'draft_used': e.get('draft_n_accepted', 0), 'reply': hashlib.sha256((a['thinking'] + a['text']).encode()).hexdigest()[:12]}


def speeds(l):
    one(l, 'warm-up', PROMPTS[0][1], 32)                               # the first reply also prepares the GPU
    return [one(l, *p) for _ in range(ROUNDS) for p in PROMPTS]


def rate(rows, n, ms): return sum(r[n] for r in rows) / sum(r[ms] for r in rows) * 1000


def compare(inside, outside):
    """{'reading': (inside, outside, share), 'writing': ...} and whether both are at least 90%."""
    out = {}
    for label, n, ms in (('reading', 'prompt_n', 'prompt_ms'), ('writing', 'predicted_n', 'predicted_ms')):
        a, b = rate(inside, n, ms), rate(outside, n, ms); out[label] = (round(a, 1), round(b, 1), round(a / b, 3))
    return out, all(v[2] >= 0.9 for v in out.values())


def tiny(l):
    """Seconds until a one-token reply: how long until the engine is free again."""
    t = time.monotonic()
    l.chat(TINY, [], soon(), limit=1, extra=SAME)
    return time.monotonic() - t


def cut(l, when):
    """Start a long reply, drop the connection, then see how soon the engine answers. Returns seconds."""
    long = 'Write a detailed 1,500 word guide to sorting algorithms, with code.' if when == 'writing' else LINES * 3 + '\n\nSummarise this.'
    body = {'model': 'localsmith', 'messages': [{'role': 'user', 'content': long}], 'stream': True, 'max_tokens': 2000,
            'chat_template_kwargs': {'reasoning_effort': l.effort}, **SAME}
    c = el.Unix(l.sock, 120)
    c.request('POST', '/v1/chat/completions', json.dumps(body), {'Content-Type': 'application/json', 'Authorization': f'Bearer {l.token}'})
    if when == 'writing':
        r, seen = c.getresponse(), 0
        while seen < 40:
            line = r.readline()
            if not line: raise EngineError('the reply ended before it was cut')
            d = line[5:].strip() if line.startswith(b'data:') else b''
            if d == b'[DONE]': raise EngineError('the reply finished before it was cut')
            if d and any(ch.get('delta') for ch in json.loads(d).get('choices') or []): seen += 1
        r.close()
    else: time.sleep(2)
    c.close()
    return tiny(l)


def stops(l, tries=3):
    idle = statistics.median(tiny(l) for _ in range(5))
    out = {'idle': round(idle, 3)}
    for when in ('writing', 'reading'): out[when] = [round(cut(l, when) - idle, 3) for _ in range(tries)]
    return out, max(out['writing']) <= 1.0, max(out['reading']) <= 5.0


def main(out, sides=('inside', 'outside')):
    import engine, start
    out.mkdir(parents=True, exist_ok=True)
    need = el.Llama().check()['size'] / start.GB + 2.5
    server, result = engine.Ollama(''), {}
    start.clear(server, need, True); start.check_engine_box()
    swap, done, peak = start.swap_mb(), threading.Event(), {'pressure': 0, 'swap': 0, 'doing': 'loading'}
    threading.Thread(target=start.watch, args=(swap, done, peak, out / 'memory.csv'), daemon=True).start()
    try:
        for side in sides:
            start.clear(server, need, True)                            # also stops if a model is still loaded or an eval began
            l = el.Llama(allowed=True, boxed=side == 'inside'); l.check(); peak['doing'] = f'loading {side}'
            try:
                t = time.monotonic(); print(side, l.load(), f'loaded in {time.monotonic() - t:.0f} s', flush=True)
                peak['doing'] = side; result[side] = speeds(l)
                if side == 'inside': peak['doing'] = 'stopping'; result['stops'] = stops(l)
            finally:
                l.unload(); time.sleep(5)
                (out / f'engine-log-{side}.txt').write_bytes(bytes(l.head) + b'\n[...]\n' + bytes(l.log)[-40_000:])
                print(side, 'keeper:', l.report, '; llama-server running:', start.servers(), flush=True)
            if start.servers(): raise SystemExit('an engine is still running: stopping')
    finally:
        done.set(); (out / 'result.json').write_text(json.dumps(result, indent=1))
        print(f'swap grew at most {peak["swap"]:.0f} MB; highest pressure {peak["pressure"]}')
    before = result.get('outside') or json.loads(EARLIER.read_text())['inside']
    share, ok = compare(result['inside'], before); st = result['stops']
    print(f'speed (inside, {"outside" if "outside" in result else "speed1 inside"}, share):', share, 'GO' if ok else 'NOT MET')
    print('stop, seconds beyond idle:', st[0], 'writing within 1 s:', st[1], '; reading within 5 s:', st[2])
    for side in sides:
        for n in ('explain', 'code', 'read'):
            rows = [r for r in result[side] if r['name'] == n]
            print(f'{side:8}{n:8} read {rate(rows, "prompt_n", "prompt_ms"):6.1f}/s  wrote {rate(rows, "predicted_n", "predicted_ms"):5.1f}/s  wall {[r["wall"] for r in rows]}  replies {sorted({r["reply"] for r in rows})}')


if __name__ == '__main__':
    flag = '--inside' in sys.argv
    a = [x for x in sys.argv[1:] if x != '--inside']
    main(pathlib.Path(a[0]).resolve(), ('inside',) if flag else ('inside', 'outside'))
