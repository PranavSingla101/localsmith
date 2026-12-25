MISSING = object()  # stands for a setting that isn't there


def same(a, b):
    """Whether two values are the same, their types included."""
    if type(a) is not type(b):
        return False
    if isinstance(a, dict):
        return a.keys() == b.keys() and all(same(a[key], b[key]) for key in a)
    if isinstance(a, (list, tuple)):
        return len(a) == len(b) and all(map(same, a, b))
    return a == b


def written(key):
    if key and "." not in key and '"' not in key:
        return key
    return '"' + key.replace('"', '""') + '"'


def changes(old, new, inside=""):
    """What differs between two settings: (name, before, after) for each."""
    found = []
    for key in [*old, *(key for key in new if key not in old)]:
        name = inside + written(key)
        before, after = old.get(key, MISSING), new.get(key, MISSING)
        if isinstance(before, dict) and isinstance(after, dict):
            found += changes(before, after, name + ".")
        elif not same(before, after):
            found.append((name, before, after))
    return found
