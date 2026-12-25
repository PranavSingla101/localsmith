class Document:
    """Text that can be edited. Positions count from 0."""

    def __init__(self, text=""):
        self.text = text

    def insert(self, at, new):
        if not 0 <= at <= len(self.text):
            raise IndexError(at)
        self.text = self.text[:at] + new + self.text[at:]

    def delete(self, at, count):
        """Deletes `count` letters, or fewer if the text ends first."""
        if not 0 <= at <= len(self.text) or count < 0:
            raise IndexError(at)
        self.text = self.text[:at] + self.text[at + count:]
