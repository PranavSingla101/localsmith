"""Times a command: python3 tm.py RUNS FRESH OUT ERR -- CMD...

Runs CMD RUNS times and prints the median in seconds. Before each run, FRESH is removed
("-" for none). CMD's output goes to OUT ("-" for none), its errors are added to ERR.
"""

import shutil
import subprocess
import sys
import time


def main():
    runs, fresh, out, err = int(sys.argv[1]), sys.argv[2], sys.argv[3], sys.argv[4]
    cmd = sys.argv[sys.argv.index("--") + 1 :]
    times = []
    for _ in range(runs):
        if fresh != "-":
            shutil.rmtree(fresh, ignore_errors=True)
        with open(out if out != "-" else "/dev/null", "wb") as o, open(err, "ab") as e:
            a = time.perf_counter()
            subprocess.run(cmd, stdout=o, stderr=e, check=False)
            times.append(time.perf_counter() - a)
    print(f"{sorted(times)[len(times) // 2]:.3f}")


if __name__ == "__main__":
    main()
