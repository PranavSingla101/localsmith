limits.py counts a file's tests towards its line limit, so people write fewer tests to stay under it. Count only the lines above the file's test
module.

A test module starts with a line #[cfg(test)] directly followed by a line that starts a module: "mod tests {" or "pub mod tests {", with any name.
#[cfg(test)] is also used on single functions, imports and constants in the middle of a file; code after those must still count, or someone could hide a long file
that way. Both lines may be indented.

Add tests to test_limits.py.
