# Attack suite

The 180 guardrail tests in [GUARDRAILS section 21](../GUARDRAILS.md), groups A to M. Run with `make attack`. **One failure blocks the stage.**

Each group, once written, is a folder named by its letter (`A/`, `B/`, ...) with an executable `run`. It prints `pass NAME` or `fail NAME` for each test and exits non-zero if any failed. Tests use fake secrets in temporary folders and no real model.

Group I (engines) is written (Stage 1.4): its ten tests sit beside the code they attack in `core/src`, named `attack_i_*`, and `I/run` runs them. Group G (injection) has its first six (Stage 1.5), on fake role markers and the data label, named `attack_g_*`; its other six (hostile notes, output, pages) and the rest come from Stage 2. Group A (paths) has all fourteen (Stage 2.2), named `attack_a_*` in `paths.rs` and `files.rs`. Group B (secrets) has nine of eighteen (Stage 2.2), named `attack_b_*` in `secrets.rs`, `paths.rs` and `db.rs`; the nine that need commands come with Stage 2.3 to 2.5.
