---
name: everfall-meaning
description: >-
  Record what one Everfall message or field means, before any code encodes it:
  its concept card and the finding that proves it. Use when naming protocol
  fields, classifying a capture, or correcting an earlier finding.
---

# Meaning card

Also load `protocols`.

Read `research/KNOWLEDGE.md` first: it has the formats and the states.

1. Run `tools/blood.ps1 records search <wire id, name or address>`. Someone may have answered it.
2. Write one finding per discovery in `research/findings/YYYY-MM-DD-slug.md`: what was seen, how, the client SHA-256, and what is still unknown.
3. Update the card in `research/atlas/ontology/concepts/`: the plain name, why the server sends it, each named field, and the evidence word: measured, partial, or unknown. Its provenance points at the finding.
4. A slice with no meaning yet gets an id in `research/UNNAMED.md`.
5. When a finding proves an older one wrong, set the older one to `corrected` or `superseded` and link the new one. Never rewrite its text.
6. Update the capability it changes in `research/progress/systems/`, or add the capability or system if it is new. The rules are in "The dictionary grows". Never set `reviewed: true`.
7. Run `tools/blood.ps1 records check`. The coordinating session runs `checks all` then `records record <today>` once after merging results.

A model guess stays a candidate until a second signal agrees. Do not paste a byte string in place of a name. If a field is still unknown, Rust does not encode it. Say that in the card.

The card rules are in `references/ONTOLOGY.md`.
