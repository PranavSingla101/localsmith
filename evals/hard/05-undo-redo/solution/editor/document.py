from contextlib import contextmanager


class Document:
    """Text that can be edited, with undo and redo. Positions count from 0."""

    def __init__(self, text="", limit=100):
        self.text = text
        self.limit = limit
        self._undo = []  # (before, after) for each step
        self._redo = []
        self._typing = None  # where the next typed letter goes to join the last step
        self._inside = False

    def insert(self, at, new):
        if not 0 <= at <= len(self.text):
            raise IndexError(at)
        joins = len(new) == 1 and self._typing == at
        self._change(self.text[:at] + new + self.text[at:], joins)
        if new and not self._inside:
            self._typing = at + 1 if len(new) == 1 and new not in " \n" else None

    def delete(self, at, count):
        """Deletes `count` letters, or fewer if the text ends first."""
        if not 0 <= at <= len(self.text) or count < 0:
            raise IndexError(at)
        self._change(self.text[:at] + self.text[at + count:], False)

    def _change(self, after, joins):
        before, self.text = self.text, after
        if before == after or self._inside:
            return
        self._typing = None
        self._redo.clear()
        if joins:
            before = self._undo.pop()[0]
        self._undo.append((before, after))
        del self._undo[:-self.limit or len(self._undo)]

    def undo(self):
        return self._step(self._undo, self._redo, 0)

    def redo(self):
        return self._step(self._redo, self._undo, 1)

    def _step(self, here, there, side):
        if self._inside:
            raise RuntimeError("not inside together()")
        self._typing = None
        if not here:
            return False
        there.append(here.pop())
        self.text = there[-1][side]
        return True

    @contextmanager
    def together(self):
        if self._inside:
            yield
            return
        before, self._inside = self.text, True
        try:
            yield
        except BaseException:
            self.text = before
            raise
        finally:
            self._inside = False
        after, self.text = self.text, before
        self._change(after, False)
