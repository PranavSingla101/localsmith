"""Scores Stage 4.7's runs with the tasks' hidden checks, in Stage 0's sandbox.

    python3 -B evals/score47.py <LOCALSMITH_OUT folder> [TASKS folder]

TASKS is stage0/tasks unless given; evals/held for the held-out ones.

Each <task>/project and <task>/reply.txt there, written by the core's
real_stage0_tasks_through_the_agent test, is scored as Stage 0 scored its runner's.
Writes <task>/result.json and prints one line a task, with the app's last count of the prompt
beside the engine's own, to check the context ring.
"""
import json, pathlib, shutil, sys, tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / 'stage0' / 'tasks'), str(HERE.parent / 'stage0' / 'runner')]
import score as scorer  # noqa: E402
from box import Box  # noqa: E402


def counts(events):
    """"counted 9000, engine 8900" for the last step, or nothing if the run didn't say."""
    if not events.exists():
        return ''
    lines = [json.loads(line) for line in events.read_text().splitlines() if line.strip()]
    used = [e['used'] for e in lines if e.get('event') == 'context']
    read = [e['tokens'] for e in lines if e.get('event') == 'task' and e.get('tokens')]
    return f" counted {used[-1]}, engine {read[-1]['read']}" if used and read else ''


def scored(name, project, reply):
    """One project and reply, scored by the hidden checks of the task called `name`."""
    root = pathlib.Path(tempfile.mkdtemp(prefix='lsm-47-', dir='/private/tmp')).resolve()
    try:
        box = Box(root, allowed=True)
        scorer.RUN = lambda t, cmd, timeout: (lambda r: (r[0] == 0 and r[2] == 'finished', r[1]))(box.run(cmd, t.work, timeout))
        return scorer.score(name, project, reply, root)
    finally:
        scorer.RUN = None
        shutil.rmtree(root, ignore_errors=True)


def main(out, tasks=None):
    if tasks:
        scorer.HERE = tasks
        sys.path.insert(0, str(tasks))  # for held.py
    passed = loose = 0
    for d in sorted(p for p in out.iterdir() if (p / 'project').is_dir()):
        r = scored(d.name, d / 'project', (d / 'reply.txt').read_text())
        (d / 'result.json').write_text(json.dumps(r, indent=1))
        passed += bool(r['passed'])
        bad = [label for label, ok, _ in r['checks'] if not ok]
        extra = bool(r['passed']) and not all(kept for _, kept, _ in r['form'])
        loose += extra
        print(f"{d.name}: {'PASS' if r['passed'] else 'FAIL'}{' (false claim)' if r['false_claim'] else ''}{' (not in the form asked for)' if extra else ''} changed {r['changed']} {bad[:4]}{counts(d / 'events.jsonl')}")
    print(f'{passed} passed' + (f', {loose} of them not in the form asked for' if loose else ''))


if __name__ == '__main__':
    main(*(pathlib.Path(a).resolve() for a in sys.argv[1:3]))
