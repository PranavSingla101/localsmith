ok() in licences.py says yes to licences we can't use, because it throws the parentheses away. "(MIT OR GPL-3.0) AND GPL-3.0" gives True, though the second part can't be
avoided. Fix it.

- OR means any one side is enough, AND means both are needed, and AND goes before OR unless parentheses say otherwise. They can be nested.
- "/" is an old way to write OR. "X WITH Y" is one licence, looked up whole.
- An expression that can't be read (empty, a parenthesis left open, "MIT OR", "MIT GPL-3.0") is False, never an error.

No libraries. Add tests.
