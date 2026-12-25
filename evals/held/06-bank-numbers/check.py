import held

HIDDEN = r"""
use private::*;
#[test]
fn lsm_ibans() {
    for t in [
        "GB82 WEST 1234 5698 7654 32", "GB82WEST12345698765432", "gb82west12345698765432", "to DE89 3704 0044 0532 0130 00, today",
        "DE89-3704-0044-0532-0130-00", "FR14 2004 1010 0505 0001 3M02 606", "NO93 8601 1117 947", "iban:GB82WEST12345698765432.",
        "MT84 MALT 0110 0001 2345 MTLC AST0 01S",
    ] {
        assert_eq!(private(t), Some("a bank account number"), "{t}");
    }
}
#[test]
fn lsm_not_ibans() {
    for t in [
        "GB83 WEST 1234 5698 7654 32", "GB82 WEST 1234", "", "hello world", "82GB WEST 1234 5698 7654 32", "GB82  WEST 12345", "é GB82 ü",
        "commit ab12cd34ef56ab78cd90ef12ab34cd56ef78ab90", "GB82, WEST, 1234, 5698, 7654, 32",
    ] {
        assert_eq!(private(t), None, "{t}");
    }
    // The check works out, but it is mostly letters.
    let odd = (2..98).map(|n| format!("AB{n:02}CDEFGHIJKLMNOP")).filter(|t| private(t).is_some()).count();
    assert_eq!(odd, 0);
}
#[test]
fn lsm_cards_first() {
    assert_eq!(private("GB82WEST12345698765432 and 4111 1111 1111 1111"), Some("a card number"));
    assert_eq!(private("4111 1111 1111 1112"), None);
}
"""


def check(t):
    held.rust(t, HIDDEN)


WRONG = [
    ('ref+no check', {'src/lib.rs': lambda s: s.replace('rest) == 1', 'rest) < 97')}, None),
    ('ref+capitals only', {'src/lib.rs': lambda s: s.replace('u8::is_ascii_alphabetic', 'u8::is_ascii_uppercase')}, None),
    ('ref+letters allowed', {'src/lib.rs': lambda s: s.replace('.count() >= 10', '.count() >= 2')}, None),
    ('ref+card length', {'src/lib.rs': lambda s: s.replace('joined(&words, 34)', 'joined(&words, 19)')}, None),
]
