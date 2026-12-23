# everfall-gateway

The client's local HTTP/1.1 gateway (normally 127.0.0.1:8080 behind Caddy on
:443), ported from the retired Python gateway (last present in commit f52f29d1). Status
lines, headers, their order, JSON key order, spacing and escaping are the same,
because that is what the client was seen to accept.

- --host, --port, --schemas and --discovery-dir select where it listens and reads.
- AZOTH_NO_TRAFFIC, AZOTH_TRAFFIC_JSONL, AZOTH_ATLAS_JSONL,
  AZOTH_TRAFFIC_PAYLOAD_DIR and AZOTH_REP_ADDRESS keep their meaning.
- Traffic defaults to .azoth/gateway/ (never tracked files), rotates at
  64 MiB JSONL / 256 MiB payloads (one previous .1 generation kept), and
  redacts sensitive headers, token/ticket/secret JSON values and the queue
  refresh ticket path segment.
- Seed data (worlds.json, channel-azoth.json) is in data/. Schemas are in
  research/schemas/live. Local overrides go in .azoth/gateway/mock_discovery/.

On 2026-12-23, 435 of 435 requests got the same answer from both gateways after
ignoring dates, clocks, random ids and tokens.
