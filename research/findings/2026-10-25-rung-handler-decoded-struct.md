---
id: finding-2026-10-25-rung-handler-decoded-struct
date: 2026-10-25
title: Rung handlers receive decoded structs, but the string/vector model breaks for self-identification
status: current
replaced_by:
evidence: [decompile, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: []
functions: [0x146447ac0, 0x146455ec0]
cards: []
runs: []
source: research/atlas/meanings.md:159-182
---

### How a rung handler receives its message

Every rung handler in this family is a virtual method of the player manager and
receives an already-decoded struct, never bytes. The self-identification
handlers sit in one vtable: `0x1484fdb78` holds the adjustor thunk
`0x146455eac` for `FUN_146455ec0` (self identification) and `0x1484fdb88` holds
`0x146447aa8` for `FUN_146447ac0` (level info).

The struct keeps the wire order, and the two container members expand:

| On the wire | In the struct |
| --- | --- |
| a length byte then the characters | a 32-byte `std::string` |
| a count then the elements | a 24-byte `std::vector` |

That is why level info is 110 wire bytes and a struct past `0xb0`. The
correspondence is a model read off two handlers, not a proof for a third, and
self-identification is where it breaks: the model predicts a 21-byte body for a
`0x38`-byte struct with an empty vector, but the real record is 12,702 body
bytes, which no integer element count reconciles with that model (it lands on
`c = 3170.25`). The model is not wrong about strings and vectors; it is
unverified for this message, and the size says the message carries far more than
the struct's shape suggests.
