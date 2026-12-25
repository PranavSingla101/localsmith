MISSING = object()  # stands for a setting that isn't there


def changes(old, new):
    """What differs between two settings: (name, before, after) for each."""
    found = []
    for key in old:
        if old[key] != new.get(key):
            found.append((key, old[key], new.get(key)))
    return found
