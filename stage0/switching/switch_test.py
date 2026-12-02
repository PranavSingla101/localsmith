"""Stage 0.5, first part: switch between Inkling (llama.cpp) and Qwen (Ollama) 10 times each way.

Each load is timed, asked one short question, unloaded, and then checked: no engine process or folder left, nothing in
Ollama, and memory back to within 500 MB of where it started. Uses the model test's memory, lock and sandbox checks.
Needs the user's go-ahead:
    python3 -B switch_test.py go OUT [--each-way=10] [--memory-ok] [--box-checked]
"""
import glob, json, pathlib, subprocess, sys, threading, time
sys.dont_write_bytecode = True
HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'runner'))

INKLING, QWEN = 'inkling', 'qwen3.6-35b-iq3:latest'
BACK_GB = 0.5               # memory must come back to within this much of the start
SETTLE_S = 30               # how long memory gets to come back after an unload
GONE_S = 30                 # how long an engine gets to disappear after an unload
QUESTION = 'Reply with only the word OK.'


class Mac:
    """What's running and what memory macOS can free. Replaced by a pretend one in the self-checks."""
    def __init__(self, ollama):
        import start; self.s, self.o = start, ollama
    def free_gb(self): return self.s.free_gb()
    def swap_mb(self): return self.s.swap_mb()
    def leftovers(self):
        pg = lambda *a: subprocess.run(['pgrep', *a], capture_output=True, text=True).stdout.split()
        return {'llama-server': pg('-x', 'llama-server'), 'keeper': pg('-f', '/private/tmp/lsm-eng-'),
                'ollama runner': pg('-f', 'ollama runner'), 'engine folders': glob.glob('/private/tmp/lsm-eng-*'),
                'in Ollama': [m['name'] for m in self.o.loaded()]}
    def sleep(self, s): time.sleep(s)
    def now(self): return time.monotonic()


def ask(model, name):
    if name.startswith('inkling'): return model.chat([{'role': 'user', 'content': QUESTION}], [], time.monotonic() + 90, limit=64)
    return model.chat([{'role': 'user', 'content': QUESTION}], [], time.monotonic() + 90)


def waited(mac, until, most):
    """Seconds until until() is true, or None if it never was within most seconds."""
    t = mac.now()
    while True:
        if until(): return round(mac.now() - t, 1)
        if mac.now() - t > most: return None
        mac.sleep(0.5)


def cycle(mac, models, order, base, save=lambda r: None, ask=ask):
    """Loads each model in order, one at a time. Stops at the first load that fails, after unloading it."""
    rows, before = [], None
    for name in order:
        m = models[name]
        row = {'model': name, 'after': before, 'free_before': round(mac.free_gb(), 2)}
        t = mac.now()
        try:
            row['loaded'] = str(m.load()); row['load_s'] = round(mac.now() - t, 1)
            a = ask(m, name); row['answer'] = a['text'][:60]; row['answer_ok'] = a['text'].strip().strip('.').upper() == 'OK'
            row['free_loaded'] = round(mac.free_gb(), 2)
        except Exception as e:
            row['error'] = f'{type(e).__name__}: {str(e)[:300]}'
        t = mac.now()
        try: m.unload()
        except Exception as e: row['unload_error'] = f'{type(e).__name__}: {str(e)[:300]}'
        row['gone_s'] = waited(mac, lambda: not any(mac.leftovers().values()), GONE_S)
        row['unload_s'] = round(mac.now() - t, 1)
        row['left'] = {k: v for k, v in mac.leftovers().items() if v}
        row['back_s'] = waited(mac, lambda: mac.free_gb() >= base - BACK_GB, SETTLE_S)
        row['free_after'] = round(mac.free_gb(), 2)
        rows.append(row); save(rows); before = name
        if 'error' in row: break
    return rows


def order(each_way):
    """Inkling, Qwen, Inkling, ...: each_way switches from Inkling to Qwen and each_way back."""
    return [INKLING if i % 2 == 0 else QWEN for i in range(2 * each_way + 1)]


def verdict(rows, base, each_way, end_free):
    n = len(order(each_way))
    bad = [f'{i + 1} {r["model"]}: ' + ', '.join(w for w, b in (
              (r.get('error', ''), 'error' in r), (r.get('unload_error', ''), 'unload_error' in r),
              (f'left {r["left"]}', bool(r['left'])), ('never fully gone', r['gone_s'] is None),
              (f'memory back to only {r["free_after"]} of {base:.2f} GB', r['back_s'] is None),
              (f'answered {r.get("answer")!r}', 'error' not in r and not r.get('answer_ok'))) if b)
           for i, r in enumerate(rows)]
    bad = [b for b in bad if not b.endswith(': ')]
    if len(rows) < n and not bad: bad.append(f'only {len(rows)} of {n} loads ran')
    if end_free < base - BACK_GB: bad.append(f'at the end macOS could free {end_free:.2f} GB, {base - end_free:.2f} GB less than at the start')
    if bad: return 'NOT PASSED: ' + '; '.join(bad)
    t = lambda k, m: sorted(r[k] for r in rows if r['model'] == m)
    mid = lambda xs: xs[len(xs) // 2]
    return (f'PASSED: {n} loads, {each_way} switches each way; nothing left over and memory back within {BACK_GB} GB every time. '
            f'Load, middle: Inkling {mid(t("load_s", INKLING))} s, Qwen {mid(t("load_s", QWEN))} s; '
            f'unload until gone, middle: Inkling {mid(t("unload_s", INKLING))} s, Qwen {mid(t("unload_s", QWEN))} s')


def go(out, each_way=10, memory_ok=False, box_checked=False):
    import engine, start
    out.mkdir(parents=True, exist_ok=True)
    ollama = engine.Ollama('')
    models = {INKLING: start.make(INKLING), QWEN: engine.Ollama(QWEN, think=False)}
    need = max(models[INKLING].check()['size'], models[QWEN].check()['size']) / start.GB + 2.5
    start.clear(ollama, need, memory_ok)
    mac = Mac(ollama)
    if any(mac.leftovers().values()): raise SystemExit(f'something is already running: {mac.leftovers()}')
    if not box_checked: start.check_engine_box()
    base, swap = mac.free_gb(), mac.swap_mb()
    print(f'start: macOS can free {base:.2f} GB; swap {swap:.0f} MB', flush=True)
    done, peak = threading.Event(), {'pressure': 0, 'swap': 0, 'doing': 'switching'}
    threading.Thread(target=start.watch, args=(swap, done, peak, out / 'memory.csv'), daemon=True).start()
    save = lambda rows: (out / 'results.json').write_text(json.dumps({'base_free_gb': base, 'rows': rows}, indent=1))
    t = time.monotonic(); rows = []
    try:
        rows = cycle(mac, models, order(each_way), base, save)
    finally:
        done.set()
        for m in models.values():
            try: m.unload()
            except Exception: pass
        time.sleep(5)
        end = mac.free_gb()
        v = verdict(rows, base, each_way, end)
        save(rows); r = json.loads((out / 'results.json').read_text())
        r.update(verdict=v, end_free_gb=end, seconds=round(time.monotonic() - t), swap_grew_mb=round(mac.swap_mb() - swap), peak=peak, left_at_end=mac.leftovers())
        (out / 'results.json').write_text(json.dumps(r, indent=1))
        for i, x in enumerate(rows, 1):
            print(f'{i:>2} {x["model"]:<24} load {x.get("load_s")} s, answer {x.get("answer")!r}, gone in {x["gone_s"]} s, '
                  f'memory {x["free_before"]} -> {x.get("free_loaded")} -> {x["free_after"]} GB{"  LEFT " + str(x["left"]) if x["left"] else ""}{"  " + x["error"] if "error" in x else ""}')
        print(f'{r["seconds"]} s; swap grew {r["swap_grew_mb"]} MB, at most {peak["swap"]:.0f}; highest pressure {peak["pressure"]}; at the end {mac.leftovers()}')
        print(v)


if __name__ == '__main__':
    flags = ('--memory-ok', '--box-checked')
    each = next((int(x[11:]) for x in sys.argv if x.startswith('--each-way=')), 10)
    a = [x for x in sys.argv[1:] if x not in flags and not x.startswith('--each-way=')]
    if len(a) != 2 or a[0] != 'go': raise SystemExit('needs the go-ahead word: ' + __doc__)
    go(pathlib.Path(a[1]).resolve(), each, '--memory-ok' in sys.argv, '--box-checked' in sys.argv)
