"""Stage 0.5: Inkling's memory under four settings, against the estimate in Backend 3, section 4.

Settings, one load each:
  as designed     --cache-ram 0, --ctx-checkpoints 2, 8-bit context memory (since 3 Dec; 16-bit before)
  cache 1 GB      --cache-ram 1024: other chats kept ready in memory
  32 checkpoints  --ctx-checkpoints 32 (llama.cpp's default)
  16-bit context  --cache-type-k f16 --cache-type-v f16 (the first run's "as designed")

The same work each time, at temperature 0: chat A reads a 10k-token list of lockers and answers 6 questions over
6 turns; chat B reads another list and answers 2; then chat A comes back for 2 more. Measured after every reply:
the engine's own memory (macOS footprint and resident size) and what macOS can still free. Also speed, how much
of the prompt was reused when chat A came back, and whether the answers are right and the same as as-designed.
Needs the user's go-ahead:
    python3 -B memory_test.py go OUT [--only=NAME,...] [--memory-ok] [--box-checked]
"""
import json, pathlib, random, re, subprocess, sys, threading, time
sys.dont_write_bytecode = True
HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'runner'))

SETTINGS = {'as designed': {}, 'cache 1 GB': {'--cache-ram': '1024'}, '32 checkpoints': {'--ctx-checkpoints': '32'},
            '16-bit context': {'--cache-type-k': 'f16', '--cache-type-v': 'f16'}}
ESTIMATE_GB = 15.0          # Backend 3, section 4: "most it should need", with the draft
LOCKERS = 700               # about 10,000 tokens
COLOURS = ['red', 'blue', 'green', 'yellow', 'black', 'white', 'grey', 'orange']
THINGS = ['umbrella', 'kettle', 'violin', 'lantern', 'teapot', 'compass', 'notebook', 'helmet', 'basket', 'scarf']
SYSTEM = 'You answer questions about the document the user gives. Answer with only the colour and the object, nothing else.'


def document(seed):
    rng = random.Random(seed)
    facts = {f'L-{n:04d}': f'{rng.choice(COLOURS)} {rng.choice(THINGS)}' for n in rng.sample(range(1000, 9999), LOCKERS)}
    return 'Locker list:\n' + '\n'.join(f'Locker {k} holds a {v}.' for k, v in facts.items()), facts


def questions(facts, seed, n):
    return random.Random(seed).sample(sorted(facts), n)


def right(answer, want):
    a = re.sub(r'[^a-z ]', ' ', answer.lower()).split()
    return want.split()[0] in a and want.split()[1] in a and len(a) <= 6


class Mac:
    """The engine's memory and what macOS can free. Replaced by a pretend one in the self-checks."""
    def __init__(self):
        import start; self.s = start
    def engine_pid(self):
        p = subprocess.run(['pgrep', '-x', 'llama-server'], capture_output=True, text=True).stdout.split()
        return int(p[0]) if len(p) == 1 else None
    def memory(self):
        pid = self.engine_pid(); out = {'can_free_gb': round(self.s.free_gb(), 2)}
        if pid:
            f = subprocess.run(['/usr/bin/footprint', str(pid)], capture_output=True, text=True).stdout
            m = re.search(r'Footprint: ([\d.]+) (KB|MB|GB)', f)
            if m: out['footprint_gb'] = round(float(m[1]) * {'KB': 1e-6, 'MB': 1e-3, 'GB': 1}[m[2]], 2)
            rss = subprocess.run(['ps', '-o', 'rss=', '-p', str(pid)], capture_output=True, text=True).stdout.strip()
            if rss: out['resident_gb'] = round(int(rss) / 1e6, 2)
        return out


def work(engine, mac, ask):
    """One setting's work. ask(messages) -> {text, read, reused, timing}."""
    doc_a, facts_a = document(1); doc_b, facts_b = document(2)
    qa, qb = questions(facts_a, 11, 8), questions(facts_b, 12, 2)
    chats = {'A': [{'role': 'system', 'content': SYSTEM}], 'B': [{'role': 'system', 'content': SYSTEM}]}
    steps = [('A', q, facts_a) for q in qa[:6]] + [('B', q, facts_b) for q in qb] + [('A', q, facts_a) for q in qa[6:]]
    rows = []
    for i, (chat, q, facts) in enumerate(steps):
        m = chats[chat]
        first = len(m) == 1
        m.append({'role': 'user', 'content': (f'{doc_a if chat == "A" else doc_b}\n\n' if first else '') + f'What does locker {q} hold?'})
        t = time.monotonic(); r = ask(m); s = round(time.monotonic() - t, 1)
        m.append({'role': 'assistant', 'content': r['text']})
        rows.append({'step': i + 1, 'chat': chat, 'came_back': chat == 'A' and i == 8, 'question': q, 'answer': r['text'][:80], 'want': facts[q],
                     'right': right(r['text'], facts[q]), 'read': r.get('read'), 'reused': r.get('reused'), 'seconds': s,
                     'prompt_per_s': r.get('prompt_per_s'), 'write_per_s': r.get('write_per_s'), **mac.memory()})
    return rows


def summary(name, rows, base_free, loaded):
    peak = lambda k: max((r.get(k) or 0) for r in rows)
    back = next(r for r in rows if r['came_back'])
    reads = [round((r['read'] - (r['reused'] or 0)) / r['seconds'], 1) for r in rows if (r['read'] or 0) - (r['reused'] or 0) > 5000 and r['seconds'] > 0]   # whole rereads only (memory1: per-reply timings mixed in short ones)
    writes = [r['write_per_s'] for r in rows if r.get('write_per_s')]
    mid = lambda xs: sorted(xs)[len(xs) // 2] if xs else None
    return {'setting': name, 'right': sum(r['right'] for r in rows), 'of': len(rows),
            'footprint_peak_gb': peak('footprint_gb'), 'resident_peak_gb': peak('resident_gb'),
            'took_from_mac_gb': round(base_free - min(r['can_free_gb'] for r in rows + [loaded]), 2),
            'came_back_reused': back['reused'], 'came_back_read': back['read'], 'came_back_s': back['seconds'],
            'reading_per_s': mid(reads), 'writing_per_s': mid(writes)}


def verdict(sums, answers):
    """Not a pass or fail: a comparison. Flags what would change the design."""
    base = next((s for s in sums if s['setting'] == 'as designed'), None)
    if not base: return 'UNCLEAR: as designed didn\'t run'
    lines = []
    for s in sums:
        same = sum(a == b for a, b in zip(answers[s['setting']], answers['as designed']))
        lines.append(f'{s["setting"]}: {s["right"]} of {s["of"]} right, {same} of {s["of"]} answers the same as as-designed; '
                     f'engine resident at most {s["resident_peak_gb"]} GB (estimate {ESTIMATE_GB}), footprint at most {s["footprint_peak_gb"]} GB; '
                     f'chat A came back reusing {s["came_back_reused"]} of {s["came_back_read"]} tokens in {s["came_back_s"]} s; '
                     f'reading {s["reading_per_s"]}/s, writing {s["writing_per_s"]}/s')
    over = [s['setting'] for s in sums if s['resident_peak_gb'] > ESTIMATE_GB]           # the engine's own; what macOS can free also moves with other apps (memory1)
    worse = [s['setting'] for s in sums if s['right'] < base['right']]
    return ('\n'.join(lines) + ('\nOVER THE ESTIMATE: ' + ', '.join(over) if over else '\nAll within the estimate.')
            + ('\nFEWER RIGHT THAN AS DESIGNED: ' + ', '.join(worse) if worse else ''))


def asker(engine):
    def ask(messages):
        r = engine.chat(messages, [], time.monotonic() + 300, limit=600, extra={'temperature': 0})
        t = engine.timings[-1] if engine.timings else {}
        return {'text': r['text'], 'read': r['read'], 'reused': r['reused'],
                'prompt_per_s': round(t.get('prompt_per_second') or 0, 1), 'write_per_s': round(t.get('predicted_per_second') or 0, 1)}
    return ask


def go(out, only=None, memory_ok=False, box_checked=False):
    import engine, start
    from engine_llama import Llama
    out.mkdir(parents=True, exist_ok=True)
    names = [n for n in SETTINGS if not only or n in only]
    if 'as designed' not in names: names.insert(0, 'as designed')
    size = Llama().check()['size']
    start.clear(engine.Ollama(''), size / start.GB + 2.5, memory_ok)
    if not box_checked: start.check_engine_box()
    mac = Mac(); swap = start.swap_mb()
    done, peak = threading.Event(), {'pressure': 0, 'swap': 0, 'doing': 'loading'}
    threading.Thread(target=start.watch, args=(swap, done, peak, out / 'memory.csv'), daemon=True).start()
    results = {'rows': {}, 'sums': [], 'loaded': {}}; t0 = time.monotonic()
    save = lambda: (out / 'results.json').write_text(json.dumps(results, indent=1))
    try:
        for name in names:
            peak['doing'] = name
            time.sleep(5); base = mac.memory()['can_free_gb']
            e = Llama(allowed=True, override=SETTINGS[name]); e.check()
            try:
                info = e.load(); loaded = mac.memory(); results['loaded'][name] = {**loaded, 'info': str(info)}
                print(f'{name}: loaded {info}; {loaded}', flush=True)
                rows = work(e, mac, asker(e)); results['rows'][name] = rows
                s = summary(name, rows, base, loaded); s['base_free_gb'] = base; results['sums'].append(s); save()
                print(json.dumps(s), flush=True)
            finally:
                e.unload()
        answers = {n: [r['answer'] for r in rs] for n, rs in results['rows'].items()}
        results['verdict'] = verdict(results['sums'], answers); save()
        print(results['verdict'])
    finally:
        done.set(); time.sleep(5)
        print(f'{time.monotonic() - t0:.0f} s; swap grew {start.swap_mb() - swap:.0f} MB, at most {peak["swap"]:.0f}; highest pressure {peak["pressure"]}')
        print('llama-server running:', start.servers(), f'; macOS can free {start.free_gb():.1f} GB')


if __name__ == '__main__':
    flags = ('--memory-ok', '--box-checked')
    only = next((x[7:].split(',') for x in sys.argv if x.startswith('--only=')), None)
    a = [x for x in sys.argv[1:] if x not in flags and not x.startswith('--only=')]
    if len(a) != 2 or a[0] != 'go': raise SystemExit('needs the go-ahead word: ' + __doc__)
    if only and any(n not in SETTINGS for n in only): raise SystemExit(f'settings are {list(SETTINGS)}')
    go(pathlib.Path(a[1]).resolve(), only, '--memory-ok' in sys.argv, '--box-checked' in sys.argv)
