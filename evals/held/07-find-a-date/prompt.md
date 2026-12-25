Add this to src/lib.rs:

    pub fn date(text: &str, now: u64) -> Option<String>

It finds the first date written in some lower-case text and returns it as YYYY-MM-DD. now is the time in seconds since 1970, UTC.

- It knows "2026-12-14", "14 dec", "14 december 2026", "dec 14" and "dec 14, 2026". Anything but letters, digits and "-" parts words.
- A month is any word of only letters that starts with a month's first three letters, so "sept" works (and "marked" counts as March; that's fine).
  A month without a day from 1 to 31 beside it isn't a date. If there's a number on both sides, the one before is the day.
- Years are 1970 to 2999. Without a year, it's the latest such date that isn't after now; tomorrow still counts as this year, because of time zones.
- It doesn't check that the month has that many days.

It never panics, whatever the text. No libraries. Add tests.
