# Project notes
- Money is always whole cents in an int. Never use float, `/` or `round`.
- Every public function has type hints on every argument and on what it returns, and a one-line description.
- Anything wrong with the input raises LedgerError. Nothing else.
- Every change adds one line under "## Unreleased" in CHANGELOG.md, starting with "- ".
- No new files.
