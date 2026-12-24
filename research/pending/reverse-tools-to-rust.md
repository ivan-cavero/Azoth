---
id: pending-reverse-tools-to-rust
title: Move the analysis tools and Frida probes from Python to Rust
area: reverse
priority: later
state: open
blocked_by:
system:
sources: [user request 2026-12-22, docs/adr/0012-rust-only.md]
---

Finished when `reverse/` has no Python, and what each deleted tool measured is recorded.

## Notes

- Last group of ADR 0012. Move only what is still used. Many probes answered one question, so recording the answer and deleting them is enough.
- 2026-12-24: the scanners, the Ghidra driver, the PAK readers and the capture kit are Rust. Left in `reverse/`: the Frida probes, and `common.py` and `corpus/catalog.py`, which they import.
- A Rust driver for Frida is a new dependency and needs its own decision.
