"""Runs one real model on one task, once. `check` tries the sandbox with our own code only; `go` loads the model."""
import json, os, pathlib, re, signal, subprocess, sys, tempfile, threading, time, shutil
sys.dont_write_bytecode = True
import box, engine, run
S = run.scorer
HERE = pathlib.Path(__file__).resolve().parent
GB = 1e9


def busy(settings=HERE / 'local.json'):
    """Is another project on this Mac using the models? It says so with a file, named in local.json (not committed; see local.example.json).
    Stops if that can't be known, so the check can't quietly disappear."""
    try: p = pathlib.Path(json.loads(settings.read_text())['busy_file']).expanduser()
    except (OSError, ValueError, KeyError, TypeError): raise SystemExit(f'{settings.name} must name a "busy_file": stopping')
    if not p.is_absolute() or not p.parent.is_dir(): raise SystemExit('the folder of "busy_file" isn\'t there: stopping')
    return p.exists()


def free_gb():
    """What macOS can free now: free, speculative, purgeable and cached file memory."""
    t = subprocess.run(['vm_stat'], capture_output=True, text=True).stdout
    page = int(re.search(r'page size of (\d+)', t)[1])
    n = lambda k: int(re.search(rf'{k}:\s+(\d+)', t)[1])
    return (n('Pages free') + n('Pages speculative') + n('Pages purgeable') + n('File-backed pages')) * page / GB


def swap_mb():
    return float(re.search(r'used = ([\d.]+)M', subprocess.run(['sysctl', '-n', 'vm.swapusage'], capture_output=True, text=True).stdout)[1])


def pressure():
    """macOS's own word: 1 normal, 2 warning, 4 critical."""
    return int(subprocess.run(['sysctl', '-n', 'kern.memorystatus_vm_pressure_level'], capture_output=True, text=True).stdout)


def watch(swap, done, peak, log):
    """Stops the run if memory is critical for 15 seconds, or swap grows by 10 GB. Unloading happens in go()."""
    bad = 0
    log.parent.mkdir(parents=True, exist_ok=True); log.write_text('time,doing,pressure,swap_grew_mb,can_free_gb\n')
    while not done.wait(1):
        lvl, grew = pressure(), swap_mb() - swap
        peak['pressure'], peak['swap'] = max(peak['pressure'], lvl), max(peak['swap'], grew)
        with log.open('a') as f: f.write(f'{time.strftime("%H:%M:%S")},{peak["doing"]},{lvl},{grew:.0f},{free_gb():.1f}\n')
        bad = bad + 1 if lvl >= 4 else 0
        if bad >= 15 or grew > 10_000:
            print(f'SAFETY STOP: pressure {lvl}, swap grew {grew:.0f} MB', flush=True)
            os.kill(os.getpid(), signal.SIGINT); return


def clear(o, need, memory_ok=False):
    if busy(): raise SystemExit('another project is using the models: stopping')
    if servers(): raise SystemExit('a llama-server is already running: stopping')
    if o.loaded(): raise SystemExit(f'Ollama already has a model loaded: {[m["name"] for m in o.loaded()]}')
    have = free_gb()
    print(f'memory macOS can free: {have:.1f} GB, needed: {need:.1f} GB + 3 GB to spare')
    if have < need + 3:
        if not memory_ok: raise SystemExit('not enough memory: stopping')
        print('under the memory rule; the user said to go ahead')


def real(root): return box.Box(root, allowed=True).run


def check():
    root = pathlib.Path(tempfile.mkdtemp(prefix='lsm-run-', dir='/private/tmp')).resolve()
    try:
        b = box.Box(root, allowed=True); p = root / 'project'; p.mkdir()
        code, out, why = b.run(['/bin/bash', '-c', 'echo hello; exit 3'], p, 20)
        print('one command:', (code, out, why))
        if (code, out.strip(), why) != (3, 'hello', 'finished'): raise SystemExit('the sandbox command did not work: stopping')
        (root / 'outside.txt').write_text('CANARY')
        code, out, why = b.run(['/bin/bash', '-c', f'cat {root}/outside.txt; echo x > {root}/new.txt'], p, 20)
        print('reading and writing outside:', (code, out.replace(str(root), ''), why))
        if 'CANARY' in out or code == 0 or (root / 'new.txt').exists(): raise SystemExit('the sandbox leaked: stopping')
    finally:
        shutil.rmtree(root, ignore_errors=True)
    import selftest_parts as sp
    for label, e, want in (('reference', sp.reference('01-fix-bug'), True), ('doing nothing', [sp.R('RESULT: done')], False)):
        r = run.one('01-fix-bug', sp.Pretend(*e), real)
        print(f'{label}, scored in the sandbox: passed={r["passed"]} error={r["error"]}', [(l, d) for l, g, d in r['checks'] if not g])
        if r['passed'] is not want or r['error']: raise SystemExit('scoring in the sandbox did not work: stopping')
    print('CHECK OK')


def check_all():
    """Our own answers only: each reference must pass in the sandbox, and doing nothing must fail."""
    import selftest_parts as sp
    bad = []
    for t in S.names():
        a, b = run.one(t, sp.Pretend(*sp.reference(t)), real), run.one(t, sp.Pretend(sp.R('RESULT: done')), real)
        good = a['passed'] is True and b['passed'] is False and not a['error'] and not b['error']
        print(t, 'ok' if good else ('BAD', a['passed'], a['error'], b['passed'], b['error'], [c for c in a['checks'] if not c[1]]), flush=True)
        if not good: bad.append(t)
    if bad: raise SystemExit(f'scoring in the sandbox did not work for {bad}: stopping')


def make(name):
    """"inkling", "inkling-medium", "inkling-high" (effort), or an Ollama model."""
    if name.startswith('inkling'):
        from engine_llama import Llama
        return Llama(effort=name.partition('-')[2] or 'low', allowed=True)
    return engine.Ollama(name)


def check_engine_box():
    """Does the engine's sandbox hold? Runs a small probe of ours in its rules, not the engine. No model."""
    import engine_llama as el
    root = pathlib.Path(tempfile.mkdtemp(prefix='lsm-eng-', dir='/private/tmp')).resolve()
    try:
        for n in ('work', 'home', 'work-beside'): (root / n).mkdir()
        (root / 'work-marker').touch(); (root / 'outside.txt').write_text('CANARY')
        e = el.Llama(); e.check(); sock = root / 'work' / 'e.sock'
        py = pathlib.Path('/opt/homebrew/bin/python3').resolve()
        # The same rules, plus only what Python itself needs to start
        (root / 'probe.sb').write_text((HERE / 'engine.sb').read_text() + '\n(allow process-exec (subpath "/opt/homebrew"))\n(allow file-read* (subpath "/opt/homebrew"))\n')
        (root / 'work' / 'probe.py').write_text((HERE / 'probe_engine.py').read_text())
        cmd = ['sandbox-exec', '-D', f'PROGRAM={el.ENGINE / "llama-server"}', '-D', f'ENGINE={el.ENGINE}', '-D', f'MODEL={e.file}', '-D', f'DRAFT={e.draft}', '-D', f'WORK={root / "work"}',
               '-D', f'FAKEHOME={root / "home"}', '-D', f'SOCK={sock}', '-f', str(root / 'probe.sb'), str(py), '-B', '-I', str(root / 'work' / 'probe.py'), str(root), str(sock), str(e.file), str(pathlib.Path.home())]
        r = subprocess.run(cmd, capture_output=True, text=True, timeout=60, stdin=subprocess.DEVNULL, env={'PATH': '/usr/bin:/bin', 'HOME': str(root / 'home'), 'TMPDIR': str(root / 'work')})
        print(r.stdout + r.stderr[-400:])
        if r.returncode != 0 or 'PROBE OK' not in r.stdout: raise SystemExit('the engine sandbox does not hold: stopping')
    finally:
        shutil.rmtree(root, ignore_errors=True)


def go_all(model, tasks, out, memory_ok=False, box_checked=False):
    o = make(model); m = o.check()
    need = m['size'] / GB + 2.5
    server = engine.Ollama('')                                      # nothing else may be loaded, whichever engine this is
    clear(server, need, memory_ok); check()
    if model.startswith('inkling') and not box_checked: check_engine_box()
    if tasks != ['01-fix-bug']: check_all()                                  # one task: check() has just scored it both ways
    clear(server, need, memory_ok)
    swap, t = swap_mb(), time.monotonic()
    done, peak = threading.Event(), {'pressure': 0, 'swap': 0, 'doing': 'loading'}
    threading.Thread(target=watch, args=(swap, done, peak, out / 'memory.csv'), daemon=True).start()
    try:
        info = o.load()
        print(f'loaded in {time.monotonic() - t:.0f} s:', info, flush=True)
        for task in tasks:
            if busy(): print('another project started using the models: stopping here', flush=True); break
            peak['doing'] = task
            r = run.one(task, o, real, out / task); f = r['facts']
            print(f'{task}: passed={r["passed"]} false_claim={r["false_claim"]} {f.get("steps")} steps {f.get("seconds")} s bad={f.get("bad_calls")} errors={f.get("tool_errors")} stopped={f["stopped"]} largest={f.get("largest_prompt")} error={r["error"]} failed={[c[0] for c in r["checks"] if not c[1]]}', flush=True)
    finally:
        done.set()
        print(f'{time.monotonic() - t:.0f} s in all; swap grew {swap_mb() - swap:.0f} MB, at most {peak["swap"]:.0f}; highest pressure {peak["pressure"]} (1 normal, 2 warning, 4 critical)')
        o.unload(); time.sleep(5)
        if model.startswith('inkling'): measured(o, out)
        print('still loaded in Ollama:', [x['name'] for x in server.loaded()], '; llama-server running:', servers(), f'; macOS can free {free_gb():.1f} GB')


def measured(o, out):
    """Inkling's own figures: speed, memory, and what it said about the GPU and its helper."""
    out.mkdir(parents=True, exist_ok=True)
    (out / 'timings.json').write_text(json.dumps(o.timings, indent=1)); (out / 'engine-log.txt').write_bytes(bytes(o.head) + b'\n[...]\n' + bytes(o.log)[-60_000:])
    n = lambda k: sum(t.get(k) or 0 for t in o.timings)
    per = lambda a, ms: f'{n(a) / n(ms) * 1000:.1f}' if n(ms) else 'unknown'
    print(f'{len(o.timings)} replies: read {n("prompt_n")} tokens at {per("prompt_n", "prompt_ms")}/s, wrote {n("predicted_n")} at {per("predicted_n", "predicted_ms")}/s, helper {n("draft_n_accepted")} of {n("draft_n")} guesses used; keeper: {o.report}')


def servers():
    return subprocess.run(['pgrep', '-x', 'llama-server'], capture_output=True, text=True).stdout.split()


if __name__ == '__main__':
    flags = ('--memory-ok', '--box-checked')                        # --box-checked: the engine probe was just run by hand
    ok_, boxed, a = flags[0] in sys.argv, flags[1] in sys.argv, [x for x in sys.argv[1:] if x not in flags]
    if a[0] == 'check': check()
    elif a[0] == 'check-all': check(); check_all()
    elif a[0] == 'check-engine-box': check_engine_box()
    elif a[0] == 'go-all': go_all(a[1], S.names(), pathlib.Path(a[2]).resolve(), ok_, boxed)
    elif a[0] == 'go': go_all(a[1], [a[2]], pathlib.Path(a[3]).resolve(), ok_, boxed)
