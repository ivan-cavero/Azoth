---
id: pending-replay-world-removal
title: Remove the Python replay world
area: server-core
priority: later
state: open
blocked_by:
system:
sources: [user request 2026-12-22, docs/adr/0010-rust-authoritative-python-oracle.md, docs/adr/0012-rust-only.md]
---

Finished when the Rust server passes every experiment the replay served as control for, its remaining knowledge is recorded, and `services/world` is deleted.

## Notes

- It is frozen (ADR 0010) and only serves as a control. List the facts that exist only in its code before deleting it.
