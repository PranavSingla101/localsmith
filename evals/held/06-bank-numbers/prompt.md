private() in src/lib.rs spots card numbers in text. Make it spot bank account numbers (IBANs) too, and answer
Some("a bank account number") for them.

An IBAN is two letters, two check digits, then the account: letters and digits, 15 to 34 characters in all. Its check: move the
first four characters to the end, turn every letter into a number (A is 10, B is 11, up to Z, 35; small letters count the same),
and read the result as one big number. Divided by 97 it must leave 1. To avoid false alarms, only count ones with at least 10 digits.

People write them whole or in groups, like the card numbers private() already handles: "GB82 WEST 1234 5698 7654 32". Text around them must
not hide them. A card number in the same text still comes first. Add tests.
