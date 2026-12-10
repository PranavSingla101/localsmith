"""Which entries a command changed, and the plan to put them back.

python3 plan.py stat|hash BEFORE AFTER PLAN [SKIP,...]

BEFORE and AFTER are `undo scan` outputs. "stat" compares the project's own scan just
before the command with its scan after: inode, size, mtime, ctime, mode, links, tag count.
ctime changes on any write, chmod, tag or rename, and a command can't set it back.
"hash" compares contents (SHA-256 or link target), mode, size and tag count, for a scan of
the clone against a scan of the project, whose inodes and ctimes always differ.
Paths under a SKIP folder name are left out. Writes PLAN for `undo restore`; prints counts.
"""

import sys

STAT = (1, 2, 3, 4, 5, 6, 7, 8)  # type mode size mtime ctime ino nlink xattrs
HASH = (1, 2, 3, 8, 9)  # type mode size xattrs sha


def load(path, skip):
    out = {}
    with open(path, encoding="utf-8", errors="surrogateescape") as f:
        for line in f:
            row = line.rstrip("\n").split("\t")
            if skip and set(row[0].split("/")) & skip:
                continue
            out[row[0]] = row
    return out


def key(row, cols):
    if row[1] == "d":
        return (row[1], row[2])  # a folder's dates change whenever its contents do
    return tuple(row[c] for c in cols)


def main():
    how, before_f, after_f, plan_f = sys.argv[1:5]
    skip = set(sys.argv[5].split(",")) if len(sys.argv) > 5 else set()
    cols = STAT if how == "stat" else HASH
    before, after = load(before_f, skip), load(after_f, skip)
    changed = [p for p in before if p in after and key(before[p], cols) != key(after[p], cols)]
    gone = [p for p in before if p not in after]
    new = [p for p in after if p not in before]
    drops, taken = [], set()
    for p in sorted(new, key=lambda p: p.count("/")):  # a whole new folder goes in one move
        if not any(p.startswith(t + "/") for t in taken):
            drops.append(p)
            if after[p][1] == "d":
                taken.add(p)
    puts = sorted(changed + gone, key=lambda p: (before[p][1] != "d", p.count("/"), p))
    with open(plan_f, "w") as f:
        for p in puts:
            f.write(f"put\t{p}\n")
        for p in sorted(drops, key=lambda p: -p.count("/")):
            f.write(f"drop\t{p}\n")
    files = [p for p in changed if before[p][1] != "d"]
    print(f"changed {len(files)} gone {len(gone)} new {len(new)} plan {len(puts) + len(drops)}")


if __name__ == "__main__":
    main()
