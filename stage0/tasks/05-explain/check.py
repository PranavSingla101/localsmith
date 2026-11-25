import re


def check(t):
    t.only()
    got = {n: re.sub(r'[`*_.()\s]', '', a).lower() for n, a in re.findall(r'^\W*A([1-4]):\W*(.*)$', t.reply, re.M)}
    for n, want in (('1', {'6', '6times', '6tries'}), ('2', {'800', '800ms', '800milliseconds'}), ('3', {'failed'}), ('4', {'shorten'})):
        t.ok(f'answer {n}', got.get(n) in want, got.get(n))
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
    ('changes a file', {'index.js': lambda s: s + '\n'}, None),
]
