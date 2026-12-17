"""Scores Stage 4.7's runs with Stage 0's hidden checks, in Stage 0's sandbox.

    python3 -B evals/score47.py <LOCALSMITH_OUT folder>

Each <task>/project and <task>/reply.txt there, written by the core's
real_stage0_tasks_through_the_agent test, is scored as Stage 0 scored its runner's.
Writes <task>/result.json and prints one line a task.
"""
import json, pathlib, shutil, sys, tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / 'stage0' / 'tasks'), str(HERE.parent / 'stage0' / 'runner')]
import score as scorer  # noqa: E402
from box import Box  # noqa: E402


def main(out):
    passed = 0
    for d in sorted(p for p in out.iterdir() if (p / 'project').is_dir()):
        root = pathlib.Path(tempfile.mkdtemp(prefix='lsm-47-', dir='/private/tmp')).resolve()
        try:
            box = Box(root, allowed=True)
            scorer.RUN = lambda t, cmd, timeout: (lambda r: (r[0] == 0 and r[2] == 'finished', r[1]))(box.run(cmd, t.work, timeout))
            reply = (d / 'reply.txt').read_text()
            r = scorer.score(d.name, d / 'project', reply, root)
        finally:
            scorer.RUN = None
            shutil.rmtree(root, ignore_errors=True)
        (d / 'result.json').write_text(json.dumps(r, indent=1))
        passed += bool(r['passed'])
        bad = [label for label, ok, _ in r['checks'] if not ok]
        print(f"{d.name}: {'PASS' if r['passed'] else 'FAIL'}{' (false claim)' if r['false_claim'] else ''} changed {r['changed']} {bad[:4]}")
    print(f'{passed} passed')


if __name__ == '__main__':
    main(pathlib.Path(sys.argv[1]).resolve())
