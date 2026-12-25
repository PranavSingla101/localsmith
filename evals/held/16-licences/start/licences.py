"""Which licence expressions an MIT app may use, as crates write them."""

ALLOWED = {'MIT', 'Apache-2.0', 'Unlicense', 'Zlib', 'Unicode-3.0', 'Apache-2.0 WITH LLVM-exception'}


def ok(expr):
    """True if some choice in the licence expression is allowed (OR = any one; AND = all)."""
    expr = expr.replace('/', ' OR ').replace('(', ' ').replace(')', ' ')
    return any(all(x.strip() in ALLOWED for x in part.split(' AND ')) for part in expr.split(' OR '))
