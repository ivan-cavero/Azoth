# research/generated

Artifacts generated from `research/atlas/ontology/schema.json` and the Atlas
concept cards. Do not edit by hand: everything here is overwritten by the
generator.

Single command:

```text
tools\blood.ps1 ontology-gen
```

`tools\blood.ps1 ontology-gen --check` verifies the committed outputs without
writing.

## Outputs

| file | what it is |
| --- | --- |
| `wire.rs` | The compiling Rust codec: one typed struct per codegen-ready card, with `decode`/`encode` and the nested-record entry points `read_from`/`write_to`. A presence-masked card gets a group struct plus a member enum instead of a flat struct. The generator writes the exact same text into `server/crates/everfall-wire/src/generated/mod.rs`, so the reviewed artifact and the crate cannot drift. Formatted in place with the project's `rustfmt`. |
| `meanings-table.md` | One section per card, one row per field (name, type, offset, evidence, note). The generated replacement for the prose tables in `meanings.md`. |

The generator refuses wire code for any card that is not codegen-ready (an
`opaque(...)` field, a `where: memory` field, an unknown field evidence, an
unknown card status, a type outside the closed vocabulary, a `nested(<uid>)`
that names no emitted codec card, or a masked member whose codec has no member
layout) while still emitting its markdown. A card with no `fields[]` is reported
as field-less.

A raw byte run (`bytes(n)`, `prefixed_bytes`, `guid16`) is emitted as an
`Opaque` newtype that carries its Atlas id, never a bare `Vec<u8>`; the crate
therefore cannot shuttle an unnamed field. The library also never reads a file:
a fixture is evidence for a test, not an input to the codec.

The generator no longer emits a Python codec; the Rust codec and the meanings
table are the two artifacts. Output is deterministic: two consecutive runs
produce byte-identical artifacts.
