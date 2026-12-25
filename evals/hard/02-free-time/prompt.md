free_slots in src/free.rs only works when the busy ranges are neat. Make it work for real calendars, and add two things to it:

    pub fn free_slots(day: (u32, u32), busy: &[(u32, u32)], gap: u32, at_least: u32) -> Result<Vec<(u32, u32)>, String>

- The busy ranges can come in any order, overlap, touch, repeat, lie inside each other, and lie partly or wholly outside the day.
- A busy range with the same start and end takes no time, so it's ignored, and has no gap around it.
- `gap` is how many minutes to keep clear before and after each busy range. The day's own start and end need no gap. A busy range outside the day still needs its gap, which may reach into the day.
- Only free slots of at least `at_least` minutes are returned, in order. A slot of 0 minutes is never returned, even if `at_least` is 0.
- A range that ends before it starts, the day included, is an error.
- Any u32 values may be given. It must never panic or wrap around.

Update the test that's there for the new signature, and add more.
