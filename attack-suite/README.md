# Attack suite

The 180 guardrail tests in [GUARDRAILS section 21](../GUARDRAILS.md), groups A to M. Run with `make attack`. **One failure blocks the stage.**

Each group, once written, is a folder named by its letter (`A/`, `B/`, ...) with an executable `run`. It prints `pass NAME` or `fail NAME` for each test and exits non-zero if any failed. Tests use fake secrets in temporary folders and no real model.

None are written yet (Stage 1.1). Group I (engines) comes in Stage 1.4; the rest from Stage 2.
