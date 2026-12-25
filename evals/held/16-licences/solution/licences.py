"""Which licence expressions an MIT app may use, as crates write them."""

ALLOWED = {'MIT', 'Apache-2.0', 'Unlicense', 'Zlib', 'Unicode-3.0', 'Apache-2.0 WITH LLVM-exception'}


def ok(expr):
    """True if some choice in the licence expression is allowed. OR = any one; AND = all, and binds tighter. An
    expression that can't be read is not allowed."""
    words = expr.replace('/', ' OR ').replace('(', ' ( ').replace(')', ' ) ').split()

    def either():
        good = both()
        while words[:1] == ['OR']:
            words.pop(0)
            good = both() or good
        return good

    def both():
        good = one()
        while words[:1] == ['AND']:
            words.pop(0)
            good = one() and good
        return good

    def one():
        if not words or words[0] in ('OR', 'AND', 'WITH', ')'):
            raise ValueError(expr)
        name = words.pop(0)
        if name == '(':
            good = either()
            if words[:1] != [')']:
                raise ValueError(expr)
            words.pop(0)
            return good
        if words[:1] == ['WITH']:
            words.pop(0)
            if not words or words[0] in ('OR', 'AND', 'WITH', '(', ')'):
                raise ValueError(expr)
            name += ' WITH ' + words.pop(0)
        return name in ALLOWED

    try:
        good = either()
    except ValueError:
        return False
    return good and not words
