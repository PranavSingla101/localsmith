from copy import deepcopy


def merge(base, over):
    """`base` with the settings in `over` on top. Neither is changed. None removes a setting."""
    out = {key: deepcopy(value) for key, value in base.items() if key not in over}
    merged = {}
    for key, value in over.items():
        if isinstance(value, dict):
            under = base.get(key)
            merged[key] = merge(under if isinstance(under, dict) else {}, value)
        elif value is not None:
            merged[key] = deepcopy(value)
    order = [*base, *(key for key in over if key not in base)]
    return {key: out[key] if key in out else merged[key] for key in order if key in out or key in merged}
