from hard import python

HIDDEN = r"""
from editor import Document

def typed(d, at, text):
    for i, c in enumerate(text): d.insert(at + i, c)

def back(d):
    seen = []
    while d.undo(): seen.append(d.text)
    return seen

def raises(kind, f, *a):
    try: f(*a)
    except kind: return True
    return False

d = Document("abc"); assert d.undo() is False and d.redo() is False and d.text == "abc"
d.insert(3, "def"); d.delete(0, 2); assert d.text == "cdef"
assert d.undo() is True and d.text == "abcdef"; assert d.undo() is True and d.text == "abc" and d.undo() is False
assert d.redo() is True and d.redo() is True and d.text == "cdef" and d.redo() is False
d.undo(); d.insert(0, "xy"); assert d.redo() is False and d.text == "xyabcdef"

# edits that change nothing, and errors, clear nothing
d = Document("ab"); d.insert(2, "cd"); d.undo()
d.insert(0, ""); d.delete(2, 5); d.delete(0, 0)
assert raises(IndexError, d.insert, 9, "x") and raises(IndexError, d.delete, 0, -1) and raises(IndexError, d.delete, -1, 1)
assert d.redo() is True and d.text == "abcd" and back(d) == ["ab"]
d = Document("aaa"); d.delete(0, 1); assert back(d) == ["aaa"]

# typing
d = Document(); typed(d, 0, "hi there you"); assert back(d) == ["hi there ", "hi ", ""], "words"
d = Document(); typed(d, 0, "a  b"); assert d.text == "a  b"; d.undo(); assert d.text == "a  "
d = Document(); typed(d, 0, "ab\nc"); assert back(d)[0] == "ab\n"
d = Document("xy"); typed(d, 1, "ab"); d.insert(1, "c"); d.insert(0, "d"); assert d.text == "dxcaby" and back(d) == ["xcaby", "xaby", "xy"], "elsewhere"
d = Document(); typed(d, 0, "ab"); d.insert(2, "cd"); d.insert(4, "e"); assert back(d) == ["abcd", "ab", ""], "a paste between"
d = Document(); typed(d, 0, "ab"); d.delete(1, 1); d.insert(1, "c"); assert back(d) == ["a", "ab", ""], "a delete between"
d = Document(); typed(d, 0, "ab"); d.undo(); d.redo(); d.insert(2, "c"); assert back(d) == ["ab", ""], "redo ends the step"
d = Document(); typed(d, 0, "ab"); d.insert(0, "z"); d.undo(); d.insert(2, "c"); assert back(d) == ["ab", ""], "undo ends the step"
d = Document(); typed(d, 0, "ab"); d.insert(2, ""); d.insert(2, "c"); assert back(d) == [""], "an empty insert is no step"

# together
d = Document("a"); d.insert(1, "bc")
with d.together():
    d.insert(0, "x"); typed(d, 4, "yz")
    with d.together(): d.delete(0, 1)
    d.insert(0, "Q")
assert d.text == "Qabcyz" and back(d) == ["abc", "a"]
assert d.redo() and d.redo() and d.text == "Qabcyz"
d.undo()
with d.together(): pass
with d.together(): d.insert(0, "x"); d.delete(0, 1)
assert d.redo() and d.text == "Qabcyz", "nothing changed, so it can still be redone"
d = Document("a"); d.insert(1, "bc"); d.insert(3, "de"); d.undo()
try:
    with d.together():
        d.insert(0, "xx")
        with d.together(): d.delete(0, 3)
        raise KeyError("no")
except KeyError: pass
else: raise AssertionError("the error goes on")
assert d.text == "abc" and d.redo() and d.text == "abcde" and back(d) == ["abc", "a"]
d = Document("a"); d.insert(1, "bc")
with d.together():
    assert raises(RuntimeError, d.undo) and raises(RuntimeError, d.redo)
    d.insert(0, "z")
assert back(d) == ["abc", "a"]
d = Document()
with d.together(): d.insert(0, "a")
d.insert(1, "b"); assert back(d) == ["a", ""], "a block isn't typing"

# the limit
d = Document("", limit=2)
for i in range(4): d.insert(0, str(i) * 2)
assert back(d) == ["221100", "1100"] and d.redo() and d.redo() and d.text == "33221100"
d = Document(limit=1); typed(d, 0, "abc de"); assert back(d) == ["abc "]
d = Document()
for i in range(130): d.insert(0, "xy")
assert len(back(d)) == 100
"""


def check(t):
    python(t, HIDDEN, 'tests/test_document.py', 'editor/document.py', 'editor/__init__.py')


WRONG = [
    ('ref+an empty edit clears redo', {'editor/document.py': lambda s: s.replace('if before == after or self._inside:', 'if self._inside:')}, None),
    ('ref+a word at a time isn\'t split', {'editor/document.py': lambda s: s.replace(' and new not in " \\n"', '')}, None),
    ('ref+undo goes on typing', {'editor/document.py': lambda s: s.replace('        self._typing = None\n        if not here:', '        if not here:')}, None),
    ('ref+a failed block stays', {'editor/document.py': lambda s: s.replace('            self.text = before\n            raise', '            raise')}, None),
    ('ref+no limit', {'editor/document.py': lambda s: s.replace('        del self._undo[:-self.limit or len(self._undo)]\n', '')}, None),
]
