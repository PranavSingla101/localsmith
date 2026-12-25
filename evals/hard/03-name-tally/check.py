from hard import node

HIDDEN = r"""
const a = require('assert');
const { tally, report } = require('./index');
const from = (...names) => names.map((n) => ({ from: n }));
const t = (...names) => tally(from(...names)).map((p) => `${p.name}=${p.count}`);
a.deepEqual(t(), []);
a.deepEqual(t('b', 'a', 'a'), ['a=2', 'b=1']);
a.deepEqual(t('b', 'a'), ['b=1', 'a=1']);
a.deepEqual(t('10', 'x', '2', '1'), ['10=1', 'x=1', '2=1', '1=1']);
a.deepEqual(t('constructor', '__proto__', 'toString', '__proto__', 'hasOwnProperty'), ['__proto__=2', 'constructor=1', 'toString=1', 'hasOwnProperty=1']);
a.deepEqual(t(' Ana ', 'ANA', 'ana  ', 'Ben'), ['Ana=3', 'Ben=1']);
a.deepEqual(t('José', 'JOSÉ'), ['José=2']);
a.deepEqual(t('a b', 'a  b'), ['a b=1', 'a  b=1']);
a.deepEqual(t(undefined, null, '', '  ', 5, {}, 'x'), ['(no name)=6', 'x=1']);
a.deepEqual(t('(no name)', undefined), ['(no name)=2']);
a.equal(tally(from('(No Name)', undefined))[0].count, 2); // how that one is written can be read two ways
a.deepEqual(tally([{}, { from: 'x', text: 'hi' }]), [{ name: '(no name)', count: 1 }, { name: 'x', count: 1 }]);
const given = Object.freeze([Object.freeze({ from: ' b ' }), Object.freeze({ from: 'a' }), Object.freeze({ from: 'a' })]);
a.deepEqual(tally(given).map((p) => p.name), ['a', 'b']);
a.equal(report([]), 'No messages');
a.equal(report([], 3), 'No messages');
const many = from('a', 'b', 'c', 'c', 'd');
a.equal(report(many), 'c: 2\na: 1\nb: 1\nd: 1');
a.equal(report(many, 2), 'c: 2\na: 1\nand 2 more');
a.equal(report(many, 4), report(many));
a.equal(report(many, 9), report(many));
a.equal(report(many, 0), 'and 4 more');
"""


def check(t):
    node(t, HIDDEN, 'test/tally.test.js', 'src/tally.js', 'src/report.js', 'index.js')


WRONG = [
    ('ref+a plain object', {'src/tally.js': lambda s: s.replace('const people = new Map();', 'const o = {}; const people = { has: (k) => k in o, set: (k, v) => { o[k] = v; }, get: (k) => o[k], values: () => Object.values(o) };')}, None),
    ('ref+sorted by name', {'src/tally.js': lambda s: s.replace('b.count - a.count', 'b.count - a.count || (a.name < b.name ? -1 : 1)')}, None),
    ('ref+numbers are names', {'src/tally.js': lambda s: s.replace('(typeof from === "string" && from.trim())', 'String(from ?? "").trim()')}, None),
    ('ref+none shown means all', {'src/report.js': lambda s: s.replace('slice(0, top)', 'slice(0, top || Infinity)')}, None),
    ('ref+the last spelling', {'src/tally.js': lambda s: s.replace('people.get(key).count += 1;', 'people.get(key).count += 1; people.get(key).name = name;')}, None),
]
