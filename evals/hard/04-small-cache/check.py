from hard import node

HIDDEN = r"""
const a = require('assert');
const { Cache, remember } = require('./index');
let time = 0;
const now = () => time;
let c = new Cache({ max: 2 });
c.set('a', 1); c.set('b', 2); c.set('a', 3);
a.deepEqual([c.size, c.keys()], [2, ['b', 'a']]);
c.set('c', 4);
a.deepEqual([c.keys(), c.has('b'), c.get('b'), c.get('a')], [['a', 'c'], false, undefined, 3]);
a.deepEqual(c.keys(), ['c', 'a']);
c.has('c'); c.get('nope'); c.set('d', 5);
a.deepEqual(c.keys(), ['a', 'd'], 'has is not a use');
a.deepEqual([c.delete('a'), c.delete('a'), c.size], [true, false, 1]);
c = new Cache({ max: 2 }); c.set('a', 1); c.set('b', 2); c.set('b', 3); c.set('b', 4);
a.deepEqual([c.keys(), c.get('b')], [['a', 'b'], 4], 'a key that is there pushes none out');
c = new Cache({ ttl: 10, now });
c.set('a', 1); time = 9; a.equal(c.get('a'), 1); time = 10;
a.deepEqual([c.get('a'), c.has('a'), c.size, c.keys(), c.delete('a')], [undefined, false, 0, [], false], 'reading does not renew');
c.set('a', 1); time = 15; c.set('a', 2); time = 24; a.equal(c.get('a'), 2, 'setting does'); time = 25; a.equal(c.size, 0);
c = new Cache({ max: 2, ttl: 10, now }); time = 0;
c.set('old', 1); time = 5; c.set('new', 2); c.get('new'); c.get('old'); time = 12; c.set('x', 3);
a.deepEqual(c.keys(), ['new', 'x'], 'too old goes before the one used longest ago');
c = new Cache({ max: 3 });
for (const v of [undefined, null, 0]) c.set(String(v), v);
a.deepEqual([c.has('undefined'), c.has('null'), c.get('0'), c.get('null'), c.size], [true, true, 0, null, 3]);
c.get('undefined'); a.deepEqual(c.keys(), ['0', 'null', 'undefined'], 'a kept undefined was used');
c.set('false', false); a.deepEqual(c.keys(), ['null', 'undefined', 'false']);
const k = {}; c = new Cache(); c.set(k, 1); c.set(1, 'n'); c.set('1', 's');
a.deepEqual([c.get(k), c.get({}), c.get(1), c.get('1')], [1, undefined, 'n', 's']);
c = new Cache({ max: 0 }); c.set('a', 1); a.deepEqual([c.size, c.has('a')], [0, false]);
for (const v of [undefined, null, 0, false, 'x']) {
  let asked = 0; const f = remember(() => { asked += 1; return v; });
  a.deepEqual([f('k'), f('k'), asked], [v, v, 1]);
}
let asked = 0; const none = remember((n) => { asked += 1; return n * 2; }, { max: 0 });
a.deepEqual([none(4), none(4), asked], [8, 8, 2]);
asked = 0; time = 0; const aged = remember((n) => { asked += 1; return n; }, { ttl: 5, now });
aged(1); time = 4; aged(1); a.equal(asked, 1); time = 5; aged(1); a.equal(asked, 2);
let bad = true; const once = remember((n) => { if (bad) throw new Error('no'); return n; });
a.throws(() => once(1), /no/); bad = false; a.equal(once(1), 1);
"""


def check(t):
    node(t, HIDDEN, 'test/cache.test.js', 'src/cache.js', 'index.js')


WRONG = [
    ('ref+a key that is there pushes one out', {'src/cache.js': lambda s: s.replace('    this.clean();\n    this.items.delete(key);\n', '    this.clean();\n')}, None),
    ('ref+reading makes it live longer', {'src/cache.js': lambda s: s.replace('this.items.set(key, item);', 'this.items.set(key, { ...item, at: this.now() });')}, None),
    ('ref+gone a moment late', {'src/cache.js': lambda s: s.replace('>= this.ttl', '> this.ttl')}, None),
    ('ref+old ones stay', {'src/cache.js': lambda s: s.replace('  set(key, value) {\n    this.clean();', '  set(key, value) {')}, None),
    ('ref+asks again for nothing', {'index.js': lambda s: s.replace('if (cache.has(key))', 'if (cache.get(key))')}, None),
]
