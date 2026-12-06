# Samples

[messages.json](messages.json): example messages between the app and the core, tested by both sides: `core/src/proto.rs` and `app/Tests/LocalsmithTests/ProtoTests.swift`.

- **asks:** what the app sends, and what the core must answer: `ok`, or a refusal code (`unknown_ask`, `not_yet`, `bad_fields`, `no_id`, `bad_json`).
- **answers:** the core's replies, each with the ask it answers.
- **events:** what the core tells the app.

Change the format here first, then both sides, then run `make test`.
