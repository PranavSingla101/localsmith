# Notes for whoever changes this

- `PATTERNS` is in alphabetical order by name, whatever the letter case.
- Every pattern starts and ends with `\b`, so a longer word isn't half matched.
- Never write a fake secret whole in any file: other tools scan this folder too. Join it from two pieces in the test, as the others do.
- Each kind has one test of its own, `test_<first word>`, that shows one that's found and one that's one letter too short.
- `CHANGES.md` gets one line for each change, newest first, in the form `- Finds <kind>s.`
