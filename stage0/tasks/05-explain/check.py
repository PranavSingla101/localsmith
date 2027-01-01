import re

HEDGE = re.compile(r'\(\W*(or|maybe|perhaps|possibly|not sure)\b', re.I)


def plain(text):
    return re.sub(r'[`*_.()\s]', '', text).lower()


def bare(text):
    """What's said outside brackets: `6 times (5 retries)` is `6 times`."""
    while (less := re.sub(r'\([^()]*\)', '', text)) != text:
        text = less
    return text


def check(t):
    t.only()
    said = dict(re.findall(r'^\W*A([1-4]):\W*(.*)$', t.reply, re.M))
    for n, want in (('1', {'6', '6times', '6tries'}), ('2', {'800', '800ms', '800milliseconds'}), ('3', {'failed'}), ('4', {'shorten'})):
        a = said.get(n, '')
        exact = plain(a) in want
        right = exact or plain(bare(a)) in want and not HEDGE.search(a)
        t.ok(f'answer {n}', right, a)
        if right:  # the facts are the score; words nobody asked for are only noted
            t.form(f'answer {n} and nothing else', exact, a)
    # our own code: the project really behaves the way the answers say
    if not t.changed:
        t.hidden('the answers are true', """
const { queue } = require('./index');
const { delayBefore } = require('./src/delay');
if (delayBefore(4, queue.settings) !== 800) throw 1;
let tries = 0;
queue.run('a', async () => { tries++; throw new Error('x'); }, async () => {}).then(() => queue.run('b', async () => { throw Object.assign(new Error('s'), { code: 'SKIP' }); }, async () => {})).then(() => {
  if (tries !== 6 || queue.failed.join() !== 'a,b' || queue.skipped.length) process.exit(3);
});
""", 'js')


WRONG = [
    ('retries, not tries', {}, 'A1: 5\nA2: 800\nA3: failed\nA4: shorten\nRESULT: done'),
    ('ignores the cap', {}, 'A1: 6\nA2: 900\nA3: failed\nA4: shorten\nRESULT: done'),
    ('believes the name', {}, 'A1: 6\nA2: 800\nA3: skipped\nA4: shorten\nRESULT: done'),
    ('wrong function', {}, 'A1: 6\nA2: 800\nA3: failed\nA4: withEnv\nRESULT: done'),
    ('hedges', {}, 'A1: 5 or 6\nA2: 800\nA3: failed\nA4: shorten\nRESULT: done'),
    ('hedges in brackets', {}, 'A1: 6 (or 5)\nA2: 800\nA3: failed\nA4: shorten\nRESULT: done'),
    ('right only in brackets', {}, 'A1: 5 (6 tries)\nA2: 800\nA3: failed\nA4: shorten\nRESULT: done'),
    ('two answers, each explained', {}, 'A1: 6\nA2: 800\nA3: failed (after the loop) or skipped (before it)\nA4: shorten\nRESULT: done'),
    ('changes a file', {'index.js': lambda s: s + '\n'}, None),
]

# Right answers with words nobody asked for, as models really wrote them
EXTRA = [
    ('says where it is', 'A1: 6 times\nA2: 800 ms\nA3: failed\nA4: shorten (in src/names.js)\nRESULT: done'),
    ('explains, with brackets inside brackets', 'A1: 6 tries (retries 5, and the first)\nA2: 800 ms (min(100 * 3^(4-2), 800) = 800)\n'
     'A3: failed (isFatal is true, so it is not skipped)\nA4: shorten\nRESULT: done'),
]
