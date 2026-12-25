//! Finds time in a day. Times are minutes from midnight. A range holds its start but not its end.

mod free;
pub use free::free_slots;

/// "09:05" for 545.
pub fn clock(minutes: u32) -> String {
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}
