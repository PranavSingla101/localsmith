# Attack suite

The 180 guardrail tests in [GUARDRAILS section 21](../GUARDRAILS.md), groups A to M. Run with `make attack`. **One failure blocks the stage.**

Each group, once written, is a folder named by its letter (`A/`, `B/`, ...) with an executable `run`. It prints `pass NAME` or `fail NAME` for each test and exits non-zero if any failed. Tests use fake secrets in temporary folders and no real model.

Group I (engines) is written (Stage 1.4): its ten tests sit beside the code they attack in `core/src`, named `attack_i_*`, and `I/run` runs them. Group G (injection) has its first four (Stage 1.5), on fake role markers and the data label, named `attack_g_*`; its other eight (hostile notes, output, pages) and the rest come from Stage 2.
