# Ontology concepts

Use whenever you add or change a concept under
`research/atlas/ontology/concepts/`.

## Schema

- One file per uid: `concepts/<uid>.json`
- Must validate against `research/atlas/ontology/schema.json`
- Required: `uid`, `kind`, `name`, `summary`, `confidence`, `status`, `evidence[]`
- Confidence: `bytes` → `layout` → `semantics` → `authoritative`
- Status: `unknown` → `candidate` → `verified` → `implemented` → `retired`
- LLM-only claims stay `candidate` with evidence `type: guessed` until a second signal

## Always update indexes

After adding/removing uids:

- `indexes/by-uid.json`
- `indexes/by-kind.json`
- `indexes/by-wire.json` when a wire id exists

## Do not

- Duplicate facts into STATUS or chat instead of ontology.
- Invent wire offsets; put layouts in wire crates / field maps with evidence.
- Promote to `verified` / `authoritative` without capture, live, or decompile proof.
