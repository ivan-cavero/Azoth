---
id: finding-2026-12-24-fixture-exporter-docstring-facts
date: 2026-12-24
title: The deleted fixture exporters read typed markers at offset 0 in the reply corpus and at offset 24 in client log records
status: current
replaced_by:
evidence: [capture]
builds: []
wires: [0xca4, 0x40a, 0x1be, 0x15d, 0xa39, 0x8f9]
functions: []
cards: []
runs: []
source: scripts/export/export-wire-bodies.py
---

## Fixture extraction inputs (2026-12-24)

The deleted `scripts/export/export-wire-bodies.py` docstring and target table
recorded these measured facts about the fixture sources:

- The committed reply corpus stores each record's payload as the typed header
  `00 01 <prefix-varint type>` followed by the body.
- A client channel-0 record in a local log carries its typed header at offset 24,
  after the 8-byte frame head and the 16-byte actor id, so the extractor tried both
  marker offsets 0 and 24.
- The reply corpus sends three records before self-identification, at seqs
  `0x2`, `0x4` and `0x5` (`0x15d`, `0x40a`, `0x1be`), all server->client.
- `0xca4` is the only remaining server->client type in the corpus: a map of
  notification pairs.
- `0xa39` fires on every panel transition and `0x8f9` on a territory-unlock
  attempt; both are client->server and live only in a local log.

The extraction now lives in `everfall-re export-wire-bodies`; the committed
fixture and its records are unchanged.
