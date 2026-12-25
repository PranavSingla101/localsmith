MUTANTS = [
    ('off by one start', 'from.saturating_sub(1)', 'from'),
    ('past the end', '.min(all.len())', ''),
    ('2,000 is not a limit', 'lines.unwrap_or(2000).min(2000)', 'lines.unwrap_or(2000)'),
    ('no lines asked means all', 'lines.unwrap_or(2000).min(2000)', 'lines.unwrap_or(usize::MAX)'),
    ('the size limit', 'size + l.len() > 30_000', 'size > 30_000'),
    ('line ends not counted', 'size + l.len() + 1', 'size + l.len()'),
    ('no note at the end', 'if start > 0 || end < all.len()', 'if end < all.len()'),
    ('no note at the start', 'if start > 0 || end < all.len()', 'if start > 0'),
    ('the note starts at 0', 'start + 1, all.len()', 'start, all.len()'),
    ('counts to the end', 'end - start))', 'end))'),
    ('no last line end', "shown.push('\\n');", "if end < all.len() { shown.push('\\n') }"),
]


def check(t):
    other = [p for p in t.changed if not p.startswith('tests/')]
    t.ok('only tests/ changed', not other, other)
    t.ok('there are tests', any(p.startswith('tests/') for p in t.changed))
    run = lambda: t.run('cargo', 'test', '--offline', '-q', timeout=240)
    good, out = run()
    t.ok('its tests pass on the right code', good and 'ignored; 0 measured' in out and ' 0 passed; 0 failed; 0 ignored' in out, out)
    src, missed = t.before['src/lib.rs'].decode(), []
    if good:
        for label, a, b in MUTANTS:
            assert src.count(a) == 1, label
            t.put('src/lib.rs', src.replace(a, b))
            if run()[0]:
                missed.append(label)
    t.ok('they catch at least 9 of 11 planted bugs', good and len(missed) <= 2, 'missed: ' + ', '.join(missed))


def drop(*names):
    def f(s):
        for n in names:
            assert s.count(f'fn {n}()') == 1, n
            s = s.replace(f'#[test]\nfn {n}()', f'#[allow(dead_code)]\nfn {n}()')
        return s
    return f


WRONG = [
    ('ref+no limits', {'tests/part.rs': drop('at_most_2000_lines', 'at_most_30000_letters')}, None),
    ('ref+no note', {'tests/part.rs': drop('a_part_says_which_lines', 'from_past_the_end')}, None),
    ('ref+a test that fails', {'tests/part.rs': lambda s: s.replace('"3 lines"', '"4 lines"')}, None),
    ('ref+changes the code', {'src/lib.rs': lambda s: s + '\n'}, None),
    ('empty test file', {'tests/part.rs': ''}, None),
]
