"""Stage 0.5: Inkling with its thinking kept or dropped between steps, and with or without its draft helper.

Three variants, one load each, each doing all 10 coding tasks once in the sandbox, scored as in 0.3:
  as designed       draft on, earlier thinking sent back with each step
  thinking dropped  draft on, earlier thinking left out of what's sent back
  no draft          draft off, earlier thinking sent back
Compared: tasks passed and false claims (answers), time in tasks, tokens read and reused, writing speed, and how
many of the draft's guesses were used. One run each: Inkling has scored 8 to 10 of 10 on the same settings, so a
difference of one or two tasks is noise.
Needs the user's go-ahead:
    python3 -B variants_test.py go OUT [--only=NAME,...] [--memory-ok] [--box-checked]
"""
import json, pathlib, sys, threading, time
sys.dont_write_bytecode = True
HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'runner'))

VARIANTS = {'as designed': {'draft': True, 'thinking': True}, 'thinking dropped': {'draft': True, 'thinking': False},
            'no draft': {'draft': False, 'thinking': True}}
NOISE = 2       # tasks


class DropThinking:
    """Sends back earlier steps without their thinking. Everything else is the engine's own."""
    def __init__(self, engine): self.e = engine
    def chat(self, messages, tools, deadline, **kw):
        return self.e.chat([{k: v for k, v in m.items() if k != 'thinking'} for m in messages], tools, deadline, **kw)


def run_variant(engine, tasks, one):
    """one(task, engine) -> run.one's result. Returns rows and the engine's own figures."""
    rows = []
    for task in tasks:
        r = one(task, engine); f = r.get('facts') or {}
        rows.append({'task': task, 'passed': bool(r.get('passed')), 'false_claim': bool(r.get('false_claim')), 'error': r.get('error'),
                     'steps': f.get('steps'), 'seconds': f.get('seconds'), 'read': f.get('read'), 'wrote': f.get('wrote'), 'stopped': f.get('stopped')})
    return rows


def figures(timings):
    n = lambda k: sum(t.get(k) or 0 for t in timings)
    per = lambda a, ms: round(n(a) / n(ms) * 1000, 1) if n(ms) else None
    return {'replies': len(timings), 'read_new': n('prompt_n'), 'reused': n('cache_n'), 'reading_per_s': per('prompt_n', 'prompt_ms'),
            'wrote': n('predicted_n'), 'writing_per_s': per('predicted_n', 'predicted_ms'),
            'draft_used': n('draft_n_accepted'), 'draft_guessed': n('draft_n')}


def summary(name, rows, fig):
    return {'variant': name, 'passed': sum(r['passed'] for r in rows), 'of': len(rows), 'false_claims': sum(r['false_claim'] for r in rows),
            'errors': sum(bool(r['error']) for r in rows), 'minutes': round(sum(r['seconds'] or 0 for r in rows) / 60, 1), **fig}


def compare(sums):
    base = next((s for s in sums if s['variant'] == 'as designed'), None)
    if not base: return 'UNCLEAR: as designed didn\'t run'
    out = []
    for s in sums:
        line = (f'{s["variant"]}: {s["passed"]} of {s["of"]} passed, {s["false_claims"]} false claims, {s["errors"]} engine errors; '
                f'{s["minutes"]} min in tasks; read {s["read_new"]} new tokens, reused {s["reused"]}; writing {s["writing_per_s"]}/s'
                + (f'; draft guesses used {s["draft_used"]} of {s["draft_guessed"]}' if s['draft_guessed'] else ''))
        if s is not base:
            d = s['passed'] - base['passed']
            line += (f' -> {"worse" if d < 0 else "better"} by {abs(d)}, more than noise' if abs(d) > NOISE else ' -> answers within noise')
            if base['minutes']: line += f', time {s["minutes"] / base["minutes"]:.0%} of as designed'
        if s['errors']: line += ' (ENGINE ERRORS: the run isn\'t a fair comparison)'
        out.append(line)
    return '\n'.join(out)


def go(out, only=None, memory_ok=False, box_checked=False):
    import engine, run, start
    from engine_llama import Llama
    out.mkdir(parents=True, exist_ok=True)
    names = [n for n in VARIANTS if not only or n in only]
    if 'as designed' not in names: names.insert(0, 'as designed')
    size = Llama().check()['size']; server = engine.Ollama('')
    start.clear(server, size / start.GB + 2.5, memory_ok); start.check()
    if not box_checked: start.check_engine_box()
    start.check_all()
    tasks = run.scorer.names()
    swap = start.swap_mb(); done, peak = threading.Event(), {'pressure': 0, 'swap': 0, 'doing': 'loading'}
    threading.Thread(target=start.watch, args=(swap, done, peak, out / 'memory.csv'), daemon=True).start()
    res = {'rows': {}, 'sums': []}; t0 = time.monotonic()
    save = lambda: (out / 'results.json').write_text(json.dumps(res, indent=1))
    try:
        for name in names:
            v = VARIANTS[name]; peak['doing'] = name
            if start.busy(): print('another project started using the models: stopping here', flush=True); break
            e = Llama(allowed=True, draft=v['draft']); e.check()
            try:
                print(f'{name}: loaded {e.load()}', flush=True)
                eng = e if v['thinking'] else DropThinking(e)
                def one(task, eng):
                    peak['doing'] = f'{name} {task}'
                    r = run.one(task, eng, start.real, out / name / task); f = r['facts']
                    print(f'  {task}: passed={r["passed"]} false_claim={r["false_claim"]} {f.get("steps")} steps {f.get("seconds")} s stopped={f.get("stopped")} error={r["error"]}', flush=True)
                    return r
                rows = run_variant(eng, tasks, one)
            finally:
                e.unload(); time.sleep(5); start.measured(e, out / name)
            res['rows'][name] = rows; res['sums'].append(summary(name, rows, figures(e.timings))); save()
            print(json.dumps(res['sums'][-1]), flush=True)
        res['verdict'] = compare(res['sums']); save()
        print(res['verdict'])
    finally:
        done.set()
        print(f'{time.monotonic() - t0:.0f} s; swap grew {start.swap_mb() - swap:.0f} MB, at most {peak["swap"]:.0f}; highest pressure {peak["pressure"]}')
        print('still loaded in Ollama:', [x['name'] for x in server.loaded()], '; llama-server running:', start.servers(), f'; macOS can free {start.free_gb():.1f} GB')


if __name__ == '__main__':
    flags = ('--memory-ok', '--box-checked')
    only = next((x[7:].split(',') for x in sys.argv if x.startswith('--only=')), None)
    a = [x for x in sys.argv[1:] if x not in flags and not x.startswith('--only=')]
    if len(a) != 2 or a[0] != 'go': raise SystemExit('needs the go-ahead word: ' + __doc__)
    if only and any(n not in VARIANTS for n in only): raise SystemExit(f'variants are {list(VARIANTS)}')
    go(pathlib.Path(a[1]).resolve(), only, '--memory-ok' in sys.argv, '--box-checked' in sys.argv)
