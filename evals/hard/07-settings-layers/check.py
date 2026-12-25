from hard import python

HIDDEN = r"""
from copy import deepcopy
from settings import MISSING, changes, merge

def m(base, over, want):
    b, o = deepcopy(base), deepcopy(over)
    got = merge(base, over)
    assert repr(got) == repr(want), (b, o, got)
    assert repr(base) == repr(b) and repr(over) == repr(o), "an input was changed"
    def deep(x):
        if isinstance(x, dict):
            for v in x.values(): deep(v)
            x["spoilt"] = 1
        elif isinstance(x, list):
            for v in x: deep(v)
            x.append("spoilt")
    deep(got)
    assert repr(base) == repr(b) and repr(over) == repr(o), "the result shares something"

m({}, {}, {})
m({"a": 1, "b": 2, "c": 3}, {"d": 4, "b": 5}, {"a": 1, "b": 5, "c": 3, "d": 4})
m({"w": {"x": 1, "y": {"z": 1, "q": 2}}}, {"w": {"y": {"z": 9}}}, {"w": {"x": 1, "y": {"z": 9, "q": 2}}})
m({"a": [1, [2], {"b": 3}], "g": {"l": [1]}}, {"c": [4, {"d": [5]}], "h": {"l": [1]}}, {"a": [1, [2], {"b": 3}], "g": {"l": [1]}, "c": [4, {"d": [5]}], "h": {"l": [1]}})
m({"a": [1, 2, 3]}, {"a": [4]}, {"a": [4]})
m({"a": {"b": 1}}, {"a": 2}, {"a": 2})
m({"a": 2}, {"a": {"b": 1}}, {"a": {"b": 1}})
m({"a": 1, "b": {"c": 1, "d": 2}}, {"a": None, "b": {"c": None}, "z": None}, {"b": {"d": 2}})
m({}, {"a": {"b": None, "c": {"d": None}}}, {"a": {"c": {}}})
m({"a": 5}, {"a": {"b": None}}, {"a": {}})
m({"a": {"b": 1}}, {"a": {}}, {"a": {"b": 1}})
m({"a": 1}, {"a": [None, {"b": None}]}, {"a": [None, {"b": None}]})
m({"a": None, "b": 1}, {"b": 0}, {"a": None, "b": 0})
m({"a": 1}, {"a": False, "b": "", "c": []}, {"a": False, "b": "", "c": []})

def c(old, new, want):
    got = changes(old, new)
    assert repr(got) == repr(want), (old, new, got)
M = MISSING
c({}, {}, [])
c({"b": 1, "a": 2}, {"z": 0, "a": 3, "b": 1, "y": 4}, [("a", 2, 3), ("z", M, 0), ("y", M, 4)])
c({"w": {"s": {"x": 1, "y": 2}, "t": 0}}, {"w": {"s": {"x": 1, "y": 3, "n": 4}}}, [("w.s.y", 2, 3), ("w.s.n", M, 4), ("w.t", 0, M)])
c({"a": 1, "b": [1, True], "c": 1.0, "d": [0]}, {"a": True, "b": [True, 1], "c": 1, "d": [False]}, [("a", 1, True), ("b", [1, True], [True, 1]), ("c", 1.0, 1), ("d", [0], [False])])
c({"a": [{"k": 1, "j": 2}]}, {"a": [{"j": 2, "k": 1}]}, [])
c({"a": [{"k": 1}]}, {"a": [{"k": True}]}, [("a", [{"k": 1}], [{"k": True}])])
c({"a": {"b": 1}, "e": {}}, {"a": 2}, [("a", {"b": 1}, 2), ("e", {}, M)])
c({}, {"a": {"b": {"c": 1}}}, [("a", M, {"b": {"c": 1}})])
c({"a": None}, {}, [("a", None, M)])
c({}, {"a": None}, [("a", M, None)])
c({"a": None}, {"a": None}, [])
c({"a": {}}, {"a": {}}, [])
c({"a": {"b.c": {"d": 1}, "": 2, 'q"r': 3, "s t": 4}}, {"a": {"b.c": {"d": 2}, "": 3, 'q"r': 4, "s t": 5}}, [('a."b.c".d', 1, 2), ('a.""', 2, 3), ('a."q""r"', 3, 4), ("a.s t", 4, 5)])
"""


def check(t):
    python(t, HIDDEN, 'tests/test_settings.py', 'settings/merge.py', 'settings/diff.py', 'settings/__init__.py')


WRONG = [
    ('ref+a new group keeps its Nones', {'settings/merge.py': lambda s: s.replace('            under = base.get(key)\n            merged[key] = merge(under if isinstance(under, dict) else {}, value)', '            under = base.get(key)\n            merged[key] = merge(under, value) if isinstance(under, dict) else deepcopy(value)')}, None),
    ('ref+the result shares lists', {'settings/merge.py': lambda s: s.replace('merged[key] = deepcopy(value)', 'merged[key] = value')}, None),
    ('ref+True is 1', {'settings/diff.py': lambda s: s.replace('    if type(a) is not type(b):\n        return False\n', '    if a is MISSING or b is MISSING:\n        return a is b\n')}, None),
    ('ref+None is missing', {'settings/diff.py': lambda s: s.replace('not same(before, after)', 'not same(old.get(key), new.get(key))')}, None),
    ('ref+empty names not in quotes', {'settings/diff.py': lambda s: s.replace('if key and "."', 'if "."')}, None),
]
