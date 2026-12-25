import re

import held

HIDDEN = r"""
use gate::{Answer, Class, class_of, decide, is_untouchable, log, rules};
#[test]
fn lsm_new_names() {
    assert_eq!(class_of("a/.git/config"), Class::Untouchable);
    assert!(is_untouchable(".git") && !is_untouchable("src/protected.rs"));
    assert_eq!(decide(Class::Untouchable, true), Answer::Refuse);
}
#[test]
fn lsm_words_stay() {
    assert_eq!(log::word(Class::Untouchable), "protected");
    assert_eq!(log::from_word("protected"), Some(Class::Untouchable));
    assert_eq!(log::from_word("untouchable"), None);
    assert_eq!(rules::why(Class::Untouchable), Some("This file is protected: it belongs to Git"));
}
"""


def check(t):
    held.rust(t, HIDDEN, ('README.md', 'src/lib.rs', 'src/class.rs', 'src/rules.rs', 'src/log.rs'))
    left = [k for k in t.after if re.search(r'\bProtected\b|is_protected', t.text(k))]
    t.ok('no old name is left', not left, left)
    t.ok('the README has the new name and the old log words', '`Class::Untouchable`' in t.text('README.md') and '"protected", "secret"' in t.text('README.md'))
    t.ok('the tests are still there', t.text('tests/gate.rs').count('#[test]') >= 2 and 'is_untouchable' in t.text('tests/gate.rs'))


WRONG = [
    ('ref+the saved word too', {'src/log.rs': lambda s: s.replace('"protected"', '"untouchable"')}, None),
    ('ref+the message too', {'src/rules.rs': lambda s: s.replace('file is protected', 'file is untouchable')}, None),
    ('ref+keeps an alias', {'src/lib.rs': lambda s: s + '\npub use class::is_untouchable as is_protected;\n'}, None),
    ('ref+forgets the README', {'README.md': lambda s: s.replace('Untouchable', 'Protected')}, None),
]
