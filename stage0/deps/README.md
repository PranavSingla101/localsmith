# Dependency check (Stage 0.9)

The nine Rust libraries from [the map](../../docs/backend/0-MAP.md#5-libraries), pinned in a throwaway Cargo project that builds nothing of ours.

    cargo generate-lockfile && cargo check --locked     # resolve and build them together
    python3 check.py                                    # licences and known problems (osv.dev) of everything built for this Mac

`check.py` sends only crate names and versions. It exits 1 if a licence isn't on its allowed list or osv.dev knows a problem. Result: [deps1](../results/deps1/README.md).
