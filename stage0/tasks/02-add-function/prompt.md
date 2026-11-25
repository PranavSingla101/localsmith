Add a public function to src/lib.rs:

    pub fn parse_duration(text: &str) -> Result<u64, String>

It turns text like "1h30m" into seconds.
- Units are d, h, m and s (days, hours, minutes, seconds). They must appear in that order, each at most once.
- At least one unit is needed, and each unit needs a whole number before it: "90m" is 5400, "2d5s" is 172805.
- No spaces, signs, decimals or anything else.
- If the result doesn't fit in a u64, that's an error. It must never panic.

Add a few tests for it beside the existing ones.
