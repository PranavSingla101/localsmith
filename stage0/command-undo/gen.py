"""Makes a made-up project to copy: python3 gen.py DIR FILES [SEED].

Shaped like a JS project: about 10% source files, 8% in .git, the rest in node_modules
(ignored by .gitignore), many small files and a few large ones. Sizes are random, seeded,
so each run makes the same project. Contents are random bytes. Also a fake .env.
"""

import os
import random
import sys


def size(r):
    return min(int(r.lognormvariate(7.3, 1.5)) + 1, 2_000_000)  # median about 1.5 KB


def write(path, n, r):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as f:
        f.write(r.randbytes(n))


def main():
    root, total = sys.argv[1], int(sys.argv[2])
    r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
    src, git = max(total // 10, 10), max(total * 8 // 100, 5)
    mods = total - src - git - 3
    for i in range(src):
        write(f"{root}/src/part{i % 20}/file{i}.js", size(r), r)
    for i in range(git):
        write(f"{root}/.git/objects/{i % 256:02x}/obj{i}", size(r), r)
    for i in range(mods):
        pkg = i // 40
        write(f"{root}/node_modules/pkg{pkg}/lib/sub{i % 4}/m{i}.js", size(r), r)
    big = max(1, total // 5000)  # a few large files: built bundles, wasm, images
    for i in range(big):
        write(f"{root}/node_modules/pkg{i}/dist/big{i}.bin", r.randrange(5_000_000, 40_000_000), r)
    with open(f"{root}/.gitignore", "w") as f:
        f.write("node_modules/\n.env\n")
    with open(f"{root}/.env", "w") as f:
        f.write("API_KEY=fake-not-a-real-key-0000\n")
    with open(f"{root}/package.json", "w") as f:
        f.write('{"name": "made-up", "version": "1.0.0"}\n')


if __name__ == "__main__":
    main()
