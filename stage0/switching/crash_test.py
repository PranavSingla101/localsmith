"""Stage 0.5: crash the core with a model loaded.

A small stand-in core loads a model the way the app will, optionally starts a long reply, and is then killed with
SIGKILL, with no chance to clean up. Then:
  Inkling (llama.cpp): the keeper must end the engine on its own once the core's pipe closes. The engine's folder is
    left, and is removed by the "next start" clean-up only if it's the one the core recorded.
  Qwen (Ollama): Ollama keeps the model loaded by design (keep_alive 15m is the safety net). The reply must stop.
    The "next start" clean-up unloads it only if its expiry is still the one the core recorded; if it moved,
    something may have used it since, and the app would ask. That's reported.
Afterwards nothing may be left and memory must come back within 500 MB.
Needs the user's go-ahead:
    python3 -B crash_test.py go OUT [--repeat=3] [--memory-ok] [--box-checked]
"""
import json, os, pathlib, shutil, signal, subprocess, sys, threading, time
sys.dont_write_bytecode = True
HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'runner'))
import switch_test as st

GONE_S = 15             # the keeper checks its pipe often; the engine gets this long to be gone after the core dies
STORY = 'Write a 2,000-word story about a lighthouse keeper.'
CASES = [(st.INKLING, 'idle'), (st.INKLING, 'reply'), (st.QWEN, 'idle'), (st.QWEN, 'reply')]


# ---- The stand-in core (a separate process, so it can be killed) ----
def core(model, state, mode):
    import engine, start
    def write(**kw):
        rec.update(kw); tmp = pathlib.Path(state + '.tmp'); tmp.write_text(json.dumps(rec)); os.replace(tmp, state)
    rec = {'pid': os.getpid(), 'model': model}
    o = start.make(model) if model.startswith('inkling') else engine.Ollama(model, think=False)
    o.check(); info = o.load()
    if model.startswith('inkling'): write(phase='loaded', info=str(info), engine_root=str(o.root), engine_pid=o.proc.pid)
    else: write(phase='loaded', info=str(info), expires_at=next(m['expires_at'] for m in o.loaded() if m['name'] == model))
    if mode == 'reply':
        write(phase='replying', reply_started=time.time())
        kw = {'limit': 3000} if model.startswith('inkling') else {}
        o.chat([{'role': 'user', 'content': STORY}], [], time.monotonic() + 600, **kw)
        write(phase='reply ended before the kill')
    time.sleep(3600)


# ---- The test ----
def read(state):
    try: return json.loads(pathlib.Path(state).read_text())
    except (OSError, ValueError): return {}


def crash_once(mac, model, mode, state, spawn, ollama, settle=st.SETTLE_S, reply_s=6, gone_s=GONE_S, base=None):
    """One crash. spawn(model, state, mode) starts the stand-in core and returns its Popen."""
    pathlib.Path(state).unlink(missing_ok=True)
    row = {'model': model, 'mode': mode, 'free_before': round(mac.free_gb(), 2)}
    base = mac.free_gb() if base is None else base        # the run's start, as in switch_test: before-load figures are inflated (results/crash1)
    p = spawn(model, state, mode)
    want = 'replying' if mode == 'reply' else 'loaded'
    t = mac.now()
    while read(state).get('phase') not in (want, 'reply ended before the kill'):
        if p.poll() is not None: row['error'] = f'the core stopped by itself before {want!r}'; break
        if mac.now() - t > 240: row['error'] = f'the core never got to {want!r}'; break
        mac.sleep(0.5)
    if mode == 'reply' and 'error' not in row: mac.sleep(reply_s)                  # well into the reply
    rec = read(state); row['phase_at_kill'] = rec.get('phase')
    row['free_loaded'] = round(mac.free_gb(), 2)
    try: os.kill(p.pid, signal.SIGKILL)
    except ProcessLookupError: pass                                              # it had already stopped by itself
    p.wait(); t = mac.now()
    if model.startswith('inkling'):
        row['engine_gone_s'] = st.waited(mac, lambda: not (mac.leftovers()['llama-server'] or mac.leftovers()['keeper']), gone_s)
        left = mac.leftovers(); row['left_after_crash'] = {k: v for k, v in left.items() if v}
        root = rec.get('engine_root')
        row['cleanup'] = 'removed the recorded folder' if root and pathlib.Path(root).exists() and not left['llama-server'] and not left['keeper'] else 'nothing to remove' if not root or not pathlib.Path(root).exists() else 'engine still running: folder kept'
        if row['cleanup'] == 'removed the recorded folder': shutil.rmtree(root, ignore_errors=True)
    else:
        ps = {m['name']: m for m in ollama.loaded()}
        row['still_loaded_after_crash'] = model in ps
        row['expiry_same'] = model in ps and ps[model].get('expires_at') == rec.get('expires_at')
        t2 = mac.now(); row['probe_ok'] = ollama_probe(ollama, model); row['probe_s'] = round(mac.now() - t2, 1)   # a busy model would make this wait
        row['cleanup'] = 'unloaded: expiry matched' if row['expiry_same'] else 'expiry moved: the app would ask; unloaded for the test'
        if model in ps: ollama.unload(model)
        row['engine_gone_s'] = st.waited(mac, lambda: not ollama.loaded() and not mac.leftovers()['ollama runner'], gone_s)
    row['left'] = {k: v for k, v in mac.leftovers().items() if v}
    row['back_s'] = st.waited(mac, lambda: mac.free_gb() >= base - st.BACK_GB, settle)
    row['free_after'] = round(mac.free_gb(), 2)
    return row


def ollama_probe(ollama, model):
    """A one-token request. If the killed reply were still being written, this would queue behind it."""
    try: return bool(ollama.get('/api/generate', {'model': model, 'prompt': 'Hi', 'stream': False, 'think': False, 'keep_alive': '15m',
                                                   'options': {'num_predict': 1, 'num_ctx': 32768}}, timeout=20).get('done'))
    except Exception: return False


def verdict(rows, repeat):
    want = len(CASES) * repeat
    bad = []
    for i, r in enumerate(rows, 1):
        why = [r['error']] if 'error' in r else []
        if r.get('engine_gone_s') is None: why.append('the engine was never gone')
        if r['left']: why.append(f'left {r["left"]}')
        if r['back_s'] is None: why.append(f'memory back to only {r["free_after"]} GB')
        if r['model'] == st.QWEN and 'error' not in r:
            if not r.get('still_loaded_after_crash'): why.append('Qwen was gone after the crash, which the test assumed it would not be')
            if r['mode'] == 'reply' and (not r.get('probe_ok') or r.get('probe_s', 99) > 5): why.append(f'the killed reply may still have been running (probe took {r.get("probe_s")} s)')
        if r['mode'] == 'reply' and r.get('phase_at_kill') != 'replying' and 'error' not in r: why.append('the reply ended before the kill, so the crash wasn\'t mid-reply')
        if why: bad.append(f'{i} {r["model"]} {r["mode"]}: ' + ', '.join(why))
    if len(rows) < want: bad.append(f'only {len(rows)} of {want} crashes ran')
    if bad: return 'NOT PASSED: ' + '; '.join(bad)
    ink = sorted(r['engine_gone_s'] for r in rows if r['model'] == st.INKLING)
    moved = sum(not r['expiry_same'] for r in rows if r['model'] == st.QWEN)
    return (f'PASSED: {len(rows)} crashes; Inkling\'s engine ended by the keeper in at most {ink[-1]} s every time; '
            f'Qwen stayed loaded as designed, its reply stopped, and the clean-up left nothing. '
            f'Qwen\'s expiry moved in {moved} of {len(rows) - len(ink)} (then the app would ask instead of unloading)')


def spawn_real(model, state, mode):
    return subprocess.Popen([sys.executable, '-B', str(HERE / 'crash_test.py'), 'core', model, state, mode],
                            stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=open(state + '.err', 'w'), start_new_session=True)


def go(out, repeat=3, memory_ok=False, box_checked=False):
    import engine, start
    out.mkdir(parents=True, exist_ok=True)
    ollama = engine.Ollama('')
    ollama.unload = lambda name: engine.Ollama(name).unload()
    need = max(start.make(st.INKLING).check()['size'], engine.Ollama(st.QWEN).check()['size']) / start.GB + 2.5
    start.clear(ollama, need, memory_ok)
    mac = st.Mac(ollama)
    if any(mac.leftovers().values()): raise SystemExit(f'something is already running: {mac.leftovers()}')
    if not box_checked: start.check_engine_box()
    base, swap = mac.free_gb(), mac.swap_mb()
    print(f'start: macOS can free {base:.2f} GB; swap {swap:.0f} MB', flush=True)
    done, peak = threading.Event(), {'pressure': 0, 'swap': 0, 'doing': 'crashing'}
    threading.Thread(target=start.watch, args=(swap, done, peak, out / 'memory.csv'), daemon=True).start()
    state = str(out / 'core-state.json'); rows = []; t = time.monotonic()
    save = lambda: (out / 'results.json').write_text(json.dumps({'base_free_gb': base, 'rows': rows}, indent=1))
    try:
        for _ in range(repeat):
            for model, mode in CASES:
                peak['doing'] = f'{model} {mode}'
                rows.append(crash_once(mac, model, mode, state, spawn_real, ollama, base=base)); save()
                print(rows[-1], flush=True)
                if 'error' in rows[-1]: raise RuntimeError(rows[-1]['error'])
    finally:
        done.set()
        for p in subprocess.run(['pgrep', '-f', 'crash_test.py core'], capture_output=True, text=True).stdout.split(): os.kill(int(p), signal.SIGKILL)
        time.sleep(3)
        for m in ollama.loaded():
            if m['name'] == st.QWEN: ollama.unload(st.QWEN)
        time.sleep(3)
        v = verdict(rows, repeat); save()
        r = json.loads((out / 'results.json').read_text())
        r.update(verdict=v, seconds=round(time.monotonic() - t), end_free_gb=mac.free_gb(), swap_grew_mb=round(mac.swap_mb() - swap), peak=peak, left_at_end=mac.leftovers())
        (out / 'results.json').write_text(json.dumps(r, indent=1))
        print(f'{r["seconds"]} s; swap grew {r["swap_grew_mb"]} MB, at most {peak["swap"]:.0f}; highest pressure {peak["pressure"]}; at the end {mac.leftovers()}; macOS can free {mac.free_gb():.1f} GB')
        print(v)


if __name__ == '__main__':
    if sys.argv[1:2] == ['core']: core(*sys.argv[2:5]); sys.exit()
    flags = ('--memory-ok', '--box-checked')
    rep = next((int(x[9:]) for x in sys.argv if x.startswith('--repeat=')), 3)
    a = [x for x in sys.argv[1:] if x not in flags and not x.startswith('--repeat=')]
    if len(a) != 2 or a[0] != 'go': raise SystemExit('needs the go-ahead word: ' + __doc__)
    go(pathlib.Path(a[1]).resolve(), rep, '--memory-ok' in sys.argv, '--box-checked' in sys.argv)
