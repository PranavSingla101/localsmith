"""Counts, from saved run logs, what Stage 0.3 asks to record: passed, steps, wrong tool calls, false claims and
files read unnecessarily. No model is run.   python3 tally.py RUN_FOLDER [RUN_FOLDER...]

- A step is one model reply. A wrong tool call is one whose result starts with "Error:" (bad arguments, an unknown
  tool, or a refusal such as a command that writes files).
- A file read unnecessarily is a read_file of a file it had already read, when nothing could have changed it since:
  no edit, create or delete of that file, and no command run in between (a command may change anything).
  Reading files the task didn't need can't be judged without a list per task, so it isn't counted."""
import ast, json, pathlib, sys

WRITES = {'edit_file', 'create_file', 'delete_file', 'move_file'}


def args(e):
    a = e.get('args', {})
    if isinstance(a, dict): return a                     # older logs keep a dict, newer ones its text
    try: return ast.literal_eval(a)
    except (ValueError, SyntaxError): return {}


def task(folder):
    log = [json.loads(l) for l in open(folder / 'log.jsonl')]
    res = json.load(open(folder / 'result.json'))
    steps = sum(1 for e in log if e.get('kind') == 'reply')
    calls = [e for e in log if e.get('kind') == 'tool']
    wrong = [e for e in calls if str(e.get('result', '')).startswith('Error')]
    seen, again = set(), []
    for e in calls:
        name, a = e.get('name'), args(e)
        if name == 'run_command': seen.clear()
        elif name in WRITES: seen.discard(a.get('path'))
        elif name == 'read_file' and not str(e.get('result', '')).startswith('Error'):
            p = a.get('path')
            if p is None: continue
            if p in seen: again.append(p)
            seen.add(p)
    return {'task': folder.name, 'passed': bool(res.get('passed')), 'false_claim': bool(res.get('false_claim')), 'steps': steps,
            'calls': len(calls), 'wrong': len(wrong), 'wrong_kinds': sorted({str(e['result'])[:60] for e in wrong}), 'read_again': len(again)}


def run(folder):
    tasks = sorted(p.parent for p in pathlib.Path(folder).glob('**/log.jsonl'))
    return [task(t) for t in tasks]


if __name__ == '__main__':
    for f in sys.argv[1:]:
        rows = run(f)
        tot = lambda k: sum(r[k] for r in rows)
        print(f"{f}: {len(rows)} tasks, passed {tot('passed')}, false claims {tot('false_claim')}, steps {tot('steps')}, "
              f"tool calls {tot('calls')}, wrong {tot('wrong')}, files read again unchanged {tot('read_again')}")
