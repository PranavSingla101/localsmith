# asks

The app sends the core one line per ask, such as `chat.rename 3 Fix the cart`. `proto.rs` reads the line, `db.rs` does it, `lib.rs` joins them.

How we add an ask:
- Its name goes in `NAMES` in `proto.rs`, in alphabetical order.
- A line with a missing, extra or wrong field is `bad_fields`, and changes nothing.
- An ask about a chat that isn't there is `no_chat`.
- Each ask that changes something adds one line to the log: the ask's name, a space, and the chat's number.
