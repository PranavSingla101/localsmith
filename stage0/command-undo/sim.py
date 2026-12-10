"""Acts as a command that changes a project: python3 sim.py DIR install|wipe [SEED].

install: like `npm install` plus a build: rewrites 1% of files, adds 1,000 files in new
folders, deletes 100, chmods 10, touches 10 (date only), and rewrites 5 with the same size
and sets their old date back (a sneaky change only ctime or contents can show).
wipe: like `rm -rf node_modules`.
Prints what it did, so the found changes can be checked against it.
"""

import os
import random
import shutil
import sys


def files(root):
    out = []
    for d, _, names in os.walk(root):
        out += [os.path.join(d, n) for n in names]
    return sorted(out)


def install(root, r):
    every = [f for f in files(root) if "/.git/" not in f and not f.endswith(".env")]
    pick = r.sample(every, min(len(every), max(len(every) // 100, 5) + 100 + 10 + 10 + 5))
    edit, rest = pick[: max(len(every) // 100, 5)], pick[max(len(every) // 100, 5) :]
    delete, mode, touch, sneak = rest[:100], rest[100:110], rest[110:120], rest[120:125]
    for f in edit:
        with open(f, "ab") as h:
            h.write(b"// changed by the command\n")
    for i in range(1000):
        p = f"{root}/node_modules/newpkg{i // 50}/index{i}.js"
        os.makedirs(os.path.dirname(p), exist_ok=True)
        with open(p, "wb") as h:
            h.write(r.randbytes(2000))
    for f in delete:
        os.remove(f)
    for f in mode:
        os.chmod(f, 0o755)
    for f in touch:
        os.utime(f)
    for f in sneak:
        st = os.stat(f)
        with open(f, "r+b") as h:
            h.write(b"X")
        os.utime(f, ns=(st.st_atime_ns, st.st_mtime_ns))
    n = len(edit) + len(delete) + len(mode) + len(touch) + len(sneak)
    print(
        f"edited {len(edit)} deleted {len(delete)} chmod {len(mode)} touched {len(touch)}"
        f" sneaky {len(sneak)} added 1000 (files touched {n + 1000})"
    )


def main():
    root, how = sys.argv[1], sys.argv[2]
    r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 2)
    if how == "install":
        install(root, r)
    else:
        shutil.rmtree(f"{root}/node_modules")
        print("removed node_modules")


if __name__ == "__main__":
    main()
