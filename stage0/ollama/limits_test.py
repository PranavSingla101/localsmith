"""Stage 0.5: Ollama's long-prompt handling and Qwen's stop words.

1. Too long: a prompt over the 32,768-token context, sent the way Localsmith sends it (truncate and shift off),
   must be refused, not quietly cut. The same prompt with truncate on must be cut, or this check can't see cutting.
2. Prompt + reply over the context: with shift off, the reply must stop at the context's end, not drop the prompt's
   start to keep going. Reported: how it stops.
3. Stop words: Qwen 3.6's file stops at "<think>" and a piece of template. A reply that must contain "<think>"
   is asked for with Localsmith's own list and with the file's list. With ours it must arrive whole: that also shows
   whether Ollama replaces the file's list or adds to it. Every reply must still end at the turn's end.
Needs the user's go-ahead:
    python3 -B limits_test.py go OUT [--memory-ok]
"""
import json, pathlib, random, sys, threading, time
sys.dont_write_bytecode = True
HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'runner'))

MODEL, CTX = 'qwen3.6-35b-iq3:latest', 32768
OURS = ['<|im_start|>', '<|im_end|>']                 # engine.STOPS
TRIES = 3
TAG_ASK = 'Reply with exactly this line and nothing else: the tag <think> opens a block'
TAG_LINE = 'the tag <think> opens a block'


class Side:
    """One Ollama model, asked without streaming. Replaced by a pretend one in the self-checks."""
    def __init__(self, o): self.o = o
    def chat(self, text, *, truncate=False, shift=False, stop=OURS, predict=64, think=False):
        from engine import EngineError
        opts = {'num_ctx': CTX, 'num_predict': predict, **({'stop': stop} if stop is not None else {})}
        body = {'model': MODEL, 'messages': [{'role': 'user', 'content': text}], 'stream': False, 'think': think, 'keep_alive': '15m',
                'truncate': truncate, 'shift': shift, 'options': opts}
        t = time.monotonic()
        try: r = self.o.get('/api/chat', body, timeout=600)
        except EngineError as e: return {'refused': str(e)[:300], 's': round(time.monotonic() - t, 1)}
        return {'text': r.get('message', {}).get('content', ''), 'read': r.get('prompt_eval_count', 0), 'wrote': r.get('eval_count', 0),
                'why': r.get('done_reason'), 's': round(time.monotonic() - t, 1)}


def numbers(n, seed):
    """n random four-digit numbers: no two prompts share a start, so Ollama's cache can't hide what it read."""
    rng = random.Random(seed)
    return ' '.join(str(rng.randint(1000, 9999)) for _ in range(n))


def per_number(side):
    """Tokens per number, from two prompts that fit: (b - a) / (nb - na)."""
    a, b = side.chat(f'Say OK. {numbers(500, 1)}', predict=1), side.chat(f'Say OK. {numbers(2500, 2)}', predict=1)
    if 'refused' in a or 'refused' in b: raise RuntimeError(f'calibration refused: {a} {b}')
    return (b['read'] - a['read']) / 2000, a['read'] - 500 * (b['read'] - a['read']) / 2000


def too_long(side, per, fixed):
    n = int((CTX * 1.25 - fixed) / per)                        # about 41,000 tokens
    want = round(fixed + n * per)
    ours = side.chat(f'Say OK. {numbers(n, 3)}', predict=8)
    cut = side.chat(f'Say OK. {numbers(n, 4)}', truncate=True, shift=True, predict=8)
    return {'sent_about': want, 'ours': ours, 'truncate_on': cut}


def over_by_reply(side, per, fixed):
    """A prompt that fits, with room for only about 200 tokens of reply, asked for 2,000."""
    n = int((CTX - 200 - fixed) / per)
    r = side.chat(f'{numbers(n, 5)}\n\nNow count upwards from 1, one number per line, and do not stop.', predict=2000)
    return {'sent_about': round(fixed + n * per), 'room_about': CTX - round(fixed + n * per), 'reply': r}


def stops(side, file_stops):
    out = {}
    for label, stop in (('ours', OURS), ('the file\'s', file_stops)):
        rs = [side.chat(TAG_ASK, stop=stop, predict=40) for _ in range(TRIES)]
        out[label] = {'whole': sum(TAG_LINE in r.get('text', '') for r in rs), 'of': TRIES,
                      'cut_at_tag': sum(r.get('text', '').rstrip().endswith('the tag') for r in rs),
                      'leaked_marker': sum(any(m in r.get('text', '') for m in OURS) for r in rs),
                      'replies': [r.get('text', r.get('refused', ''))[:120] for r in rs], 'why': [r.get('why') for r in rs]}
    return out


def verdict(r):
    bad, notes = [], []
    t = r['too_long']
    if 'refused' not in t['truncate_on'] and t['truncate_on'].get('read', 0) >= CTX: notes.append('truncate on did not cut either')
    if 'refused' in t['truncate_on']: return f'VOID: even with truncate on, the long prompt was refused, so this can\'t show cutting ({t["truncate_on"]["refused"][:120]})'
    if 'refused' not in t['ours']:
        bad.append(f'a prompt of about {t["sent_about"]} tokens was not refused: it read {t["ours"].get("read")} and replied')
    o = r['over_by_reply']['reply']
    if 'refused' not in o and o.get('read', 0) + o.get('wrote', 0) > CTX: bad.append(f'the reply went past the context ({o["read"]} + {o["wrote"]}): it shifted')
    s = r['stops']
    if s['ours']['whole'] < s['ours']['of']: bad.append(f'with our stop list the line arrived whole only {s["ours"]["whole"]} of {s["ours"]["of"]}'
                                                        + (f', cut right at "<think>" {s["ours"]["cut_at_tag"]} times: Ollama adds the file\'s list to ours' if s['ours']['cut_at_tag'] else ', never cut at "<think>": the model didn\'t write it'))
    if s['ours']['leaked_marker'] or s['the file\'s']['leaked_marker']: bad.append('a turn marker showed up in a reply')
    cut_by_file = s['the file\'s']['of'] - s['the file\'s']['whole']
    if bad: return 'NOT PASSED: ' + '; '.join(bad)
    how = (f'too long: refused ({t["ours"]["refused"][:80]!r}) in {t["ours"]["s"]} s, and cut with truncate on (read {t["truncate_on"]["read"]}); '
           f'over by the reply: {"refused" if "refused" in o else "stopped: " + str(o.get("why")) + ", read " + str(o.get("read")) + " + wrote " + str(o.get("wrote"))}; '
           f'"<think>" line whole with ours {s["ours"]["whole"]} of {s["ours"]["of"]}, with the file\'s {s["the file\'s"]["whole"]} of {s["the file\'s"]["of"]}')
    return 'PASSED: ' + how + ('' if cut_by_file else ' (the file\'s list didn\'t cut it either, so the stop check shows little)')


def run_all(side, file_stops, save=lambda r: None):
    per, fixed = per_number(side); r = {'tokens_per_number': round(per, 3), 'fixed': round(fixed)}
    r['too_long'] = too_long(side, per, fixed); save(r)
    r['over_by_reply'] = over_by_reply(side, per, fixed); save(r)
    r['stops'] = stops(side, file_stops); save(r)
    r['verdict'] = verdict(r)
    return r


def file_stops(o):
    """The stop words in the model's own settings."""
    out = []
    for line in o.get('/api/show', {'model': MODEL}).get('parameters', '').splitlines():
        k, _, v = line.partition(' ')
        if k == 'stop': out.append(json.loads(v.strip()))
    return out


def go(out, memory_ok=False):
    import engine, start
    out.mkdir(parents=True, exist_ok=True)
    o = engine.Ollama(MODEL, think=False); m = o.check()
    fs = file_stops(o)
    start.clear(engine.Ollama(''), m['size'] / start.GB + 2.5, memory_ok)
    swap = start.swap_mb(); done, peak = threading.Event(), {'pressure': 0, 'swap': 0, 'doing': 'loading'}
    threading.Thread(target=start.watch, args=(swap, done, peak, out / 'memory.csv'), daemon=True).start()
    t = time.monotonic()
    save = lambda r: (out / 'results.json').write_text(json.dumps(r, indent=1, ensure_ascii=False))
    try:
        print('the file\'s stop words:', fs)
        print('loaded:', o.load(), flush=True); peak['doing'] = 'limits'
        r = run_all(Side(o), fs, save); r['file_stops'] = fs; save(r)
        print(json.dumps({k: v for k, v in r.items() if k != 'verdict'}, indent=1, ensure_ascii=False)[:6000])
        print(r['verdict'])
    finally:
        done.set(); o.unload(); time.sleep(5)
        print(f'{time.monotonic() - t:.0f} s; swap grew {start.swap_mb() - swap:.0f} MB, at most {peak["swap"]:.0f}; highest pressure {peak["pressure"]}')
        print('still loaded in Ollama:', [x['name'] for x in engine.Ollama('').loaded()], f'; macOS can free {start.free_gb():.1f} GB')


if __name__ == '__main__':
    a = [x for x in sys.argv[1:] if x != '--memory-ok']
    if len(a) != 2 or a[0] != 'go': raise SystemExit('needs the go-ahead word: ' + __doc__)
    go(pathlib.Path(a[1]).resolve(), '--memory-ok' in sys.argv)
