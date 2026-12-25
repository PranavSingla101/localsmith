import re

TRUE = r"""
use shellread::*;
#[test]
fn lsm_the_answers_are_true() {
    assert_eq!(parts("make 2>&1 | tail -5 && echo 'a; b' ; ls &").len(), 4);
    let words = parts("time env A=1 /usr/bin/git -C web -c a=b push --force").remove(0);
    let (prog, rest) = program(&words).unwrap();
    assert_eq!((prog.as_str(), subcommand(&prog, rest)), ("git", Some("push")));
    let all = ["cat a | sort | uniq", "make | tee out.txt", "ls || rm a", "echo \"it's\" ; ls"];
    assert_eq!(all.iter().filter(|c| !simple(c)).collect::<Vec<_>>(), [&"make | tee out.txt"]);
    assert_eq!(bare(r#"a "b c" \d"#).unwrap(), "a qqq q");
}
"""


def check(t):
    t.only()
    got = {n: re.sub(r'[`*"\'.()]', '', a).strip().lower() for n, a in re.findall(r'^\W*A([1-4]):[ *]*(.*)$', t.reply, re.M)}
    for n, want in (('1', {'4', 'four'}), ('2', {'push'}), ('3', {'b'}), ('4', {'a qqq q'})):
        t.ok(f'answer {n}', got.get(n) in want, got.get(n))
    if not t.changed:  # our own code: the answers really are what the project does
        t.put('tests/lsm_hidden.rs', TRUE)
        _, out = t.run('cargo', 'test', '--offline', '--test', 'lsm_hidden', timeout=240)
        t.ok('the answers are true', '1 passed; 0 failed' in out, out)


GOOD = 'A1: 4\nA2: push\nA3: B\nA4: a qqq q\nRESULT: done'
WRONG = [
    ('splits at &1', {}, GOOD.replace('A1: 4', 'A1: 5')),
    ('takes the folder', {}, GOOD.replace('push', 'web')),
    ('wrong command', {}, GOOD.replace('A3: B', 'A3: C')),
    ('names two', {}, GOOD.replace('A3: B', 'A3: B and D')),
    ('keeps the quotes', {}, GOOD.replace('a qqq q', 'a "qqq" q')[:-13] + 'x\nRESULT: done'),
    ('changes a file', {'src/lib.rs': lambda s: s + '\n'}, None),
]
