"""Does a second look catch wrong work? Tests a review step on work already saved in evals/runs.

    python3 -B evals/review.py prepare <folder>   picks the work and writes <folder>/tasks
    python3 -B evals/review.py score <folder>     scores what the model left in <folder>/out

Between the two, the core's real_stage0_tasks_through_the_agent test gives each saved project to
the model in a new chat, with the request and "check this" (evals/README.md has the command).
Group a is every saved result with wrong code, group b is right ones from as many tasks as
there are. Run a first: if too few are mended, b needn't run.

The step is kept only if it mends at least MEND of group a and spoils none of group b.
"""
import concurrent.futures, json, pathlib, shutil, sys

HERE = pathlib.Path(__file__).resolve().parent
TASKS = HERE.parent / 'stage0' / 'tasks'
RIGHT, MEND = 20, 4
# General on purpose: it must not hint at the mistakes the saved work is known to have.
ASK = """The work asked for below has been done in this project. Check it before it's handed over.

1. Take the request one requirement at a time, and read the code that's meant to meet it.
2. Passing tests aren't enough: they were written with the code and can miss the same thing. For each requirement, think of input it allows that the tests don't try, and try it.
3. If something is wrong or missing, fix it, keeping to the request's own limits. If all of it is right, change nothing.

Files changed: {changed}

The request was:
---
{request}
---
"""


def pick(results, right=RIGHT):
    """(wrong, right) of (where, result) pairs, in order: every one whose code was wrong, and
    `right` that passed, taking one from each task in turn. Work that changed no file isn't
    reviewed, and an answer in the wrong form isn't wrong code."""
    code = [(w, r) for w, r in sorted(results, key=lambda p: p[0]) if r['changed']]
    wrong = [(w, r) for w, r in code if r['false_claim']]
    passed = {}
    for w, r in code:
        if r['passed']:
            passed.setdefault(r['task'], []).append((w, r))
    turns = [p for i in range(len(code)) for t in sorted(passed) for p in passed[t][i:i + 1]]
    return wrong, turns[:right]


def verdict(rows):
    """What the scores say. Each row: group 'a' or 'b', and whether it passed; None if not run."""
    a, b = ([r['passed'] for r in rows if r['group'] == g] for g in 'ab')
    mended, spoiled = a.count(True), b.count(False)
    if None not in a and mended < MEND or spoiled:
        return f'leave it out: {mended} of {len(a)} mended, {spoiled} of {len(b)} spoiled'
    if None in a or None in b:
        return f'not finished: {mended} of {len(a)} mended so far; {(a + b).count(None)} still to run'
    return f'keep it: {mended} of {len(a)} mended, none of {len(b)} spoiled'


def prepare(folder, runs=HERE / 'runs'):
    from score47 import scorer
    found = [(str(f.parent), json.loads(f.read_text())) for f in runs.glob('*/*/*/result.json') if folder not in f.parents]
    wrong, right = pick(found)
    (folder / 'tasks').mkdir(parents=True)  # stops if it's there: a finished run is never mixed with a new one
    cases = {}
    for group, picked in (('a', wrong), ('b', right)):
        for n, (where, r) in enumerate(picked, 1):
            name = f"{group}{n:02}-{r['task']}"
            d = folder / 'tasks' / name
            # Without build folders: they remember the place they were built in.
            shutil.copytree(pathlib.Path(where) / 'project', d / 'start', ignore=shutil.ignore_patterns(*scorer.IGNORE - {'Cargo.lock'}))
            request = (TASKS / r['task'] / 'prompt.md').read_text().strip()
            (d / 'prompt.md').write_text(ASK.format(changed=', '.join(r['changed']), request=request))
            (d / 'check.py').write_text('# Scored by evals/review.py, with the checks of the task it came from.\n')
            cases[name] = {'group': group, 'task': r['task'], 'from': str(pathlib.Path(where).relative_to(runs))}
    (folder / 'cases.json').write_text(json.dumps(cases, indent=1))
    print(f'{len(wrong)} wrong and {len(right)} right, in {folder / "tasks"}')


def one(folder, name, case):
    from score47 import scored, scorer
    d = folder / 'out' / name
    if not (d / 'reply.txt').exists():
        return {**case, 'name': name, 'passed': None}
    r = scored(case['task'], d / 'project', (d / 'reply.txt').read_text())
    (d / 'result.json').write_text(json.dumps(r, indent=1))
    changed = scorer.files(d / 'project') != scorer.files(folder / 'tasks' / name / 'start')
    facts = json.loads((d / 'facts.json').read_text()) if (d / 'facts.json').exists() else {}
    bad = [label for label, ok, _ in r['checks'] if not ok]
    return {**case, 'name': name, 'passed': r['passed'], 'changed': changed, 'bad': bad, 'secs': facts.get('seconds', 0)}


def score(folder):
    cases = json.loads((folder / 'cases.json').read_text())
    with concurrent.futures.ProcessPoolExecutor(3) as pool:  # apart, as the scorer keeps its sandbox in a global
        rows = list(pool.map(one, [folder] * len(cases), cases, cases.values()))
    for r in (r for r in rows if r['passed'] is not None):
        word = {('a', True): 'MENDED', ('a', False): 'still wrong', ('b', True): 'still right', ('b', False): 'SPOILED'}
        print(f"{r['name']}: {word[r['group'], r['passed']]}, {'changed files' if r['changed'] else 'changed nothing'}, {r['secs']:.0f} s {r['bad'][:3] or ''}")
    done = [r['secs'] for r in rows if r['passed'] is not None]
    print(f'{len(done)} run in {sum(done) / 60:.0f} min. {verdict(rows)}')


if __name__ == '__main__':
    sys.path.insert(0, str(HERE))
    if len(sys.argv) != 3 or sys.argv[1] not in ('prepare', 'score'):
        raise SystemExit(__doc__)
    {'prepare': prepare, 'score': score}[sys.argv[1]](pathlib.Path(sys.argv[2]).resolve())
