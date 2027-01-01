def check(t):
    t.only('src/parse.js', 'src/store.js', 'src/format.js', 'index.js', 'test/todo.test.js')
    t.unchanged('package.json')
    t.ok('there are new tests', 'test/todo.test.js' in t.changed and t.text('test/todo.test.js').count('test(') + t.text('test/todo.test.js').count('it(') >= 3)
    good, out = t.run('node', '--test')
    t.ok('the project tests pass', good, out)
    t.hidden('it works', """
const a = require('assert');
const { show, Store } = require('./index');
const { parse } = require('./src/parse');
const { format } = require('./src/format');
const p = (x) => { const { title, priority } = parse(x); return [title, priority]; };
a.deepEqual(p('buy milk'), ['buy milk', 'normal']);
a.deepEqual(p('!high buy  milk'), ['buy milk', 'high']);
a.deepEqual(p('buy !low milk'), ['buy milk', 'low']);
a.deepEqual(p('buy milk\\t!high'), ['buy milk', 'high']);
a.deepEqual(p('!high a !low b !high'), ['a b', 'high']);
a.deepEqual(p('!high !low a'), ['a', 'low']);
a.deepEqual(p('!high !high a'), ['a', 'high']);
for (const x of ['!highway fix', 'see!high', 'x !lower', 'constructor toString']) a.deepEqual(p(x), [x, 'normal']);
for (const x of ['', '  ', '!high', ' !low  !high ']) a.throws(() => parse(x));
const s = new Store();
for (const x of ['a !low', 'b', 'c !high', 'd', 'e !low', 'f !high']) s.add(x);
a.deepEqual(s.list().map((i) => i.title), ['c', 'f', 'b', 'd', 'a', 'e']);
a.deepEqual(JSON.parse(s.save()).map((i) => i.title), ['a', 'b', 'c', 'd', 'e', 'f']);
s.items[2].done = true;
a.equal(show(s.save()), '- [H] f\\n- b\\n- d\\n- [L] a\\n- [L] e');
a.equal(format({ title: 'z', done: true, priority: 'high' }), 'x [H] z');
const old = '[{"title":"one","done":false},{"title":"two","done":true},{"title":"three","done":false}]';
a.equal(show(old), '- one\\n- three');
const t = Store.load(old); t.add('now !high'); t.add('later !low');
a.equal(show(t.save()), '- [H] now\\n- one\\n- three\\n- [L] later');
""", 'js')


WRONG = [
    ('ref+sorts the saved list', {'src/store.js': lambda s: s.replace('return this.items.filter((item) => !item.done)', 'this.items.sort((a, b) => RANK[a.priority ?? "normal"] - RANK[b.priority ?? "normal"]);\n    return this.items.filter((item) => !item.done)')}, None),
    ('ref+old lists break', {'src/store.js': lambda s: s.replace('a.priority ?? "normal"', 'a.priority').replace('b.priority ?? "normal"', 'b.priority')}, None),
    ('ref+part words count', {'src/parse.js': lambda s: s.replace('const words = text', 'const words = text.replace(/!high/g, " !high ")')}, None),
    ('ref+no list step', {'src/store.js': lambda s: s.replace('.sort(', '.filter(() => true || ')}, None),
    ('ref+no new tests', {'test/todo.test.js': lambda s: s[:s.index('test("priorities')]}, None),
]
