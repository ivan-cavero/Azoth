---
id: run-20261224-intranet-stability-server-health
date: 2026-12-24
title: Does the intranet Stability page show server peak players and tick latency from the world logs without failing?
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: ba2c576bb8bfadd88f331bbd10eb46c653a9705c73cb2fb508eb1d61e49d777e
folder: .azoth/logs/runs/run-20261224-intranet-stability-server-health
findings: []
---

## Question

Does the internal intranet Stability page work on port 8095 and show the server data that was
missing: maximum players over time and average server tick latency over time?

## Setup

- Added `platform/intranet/src/bin/server_history.rs`: reads the local uncompressed world server
  logs under `.azoth/logs`, aggregates `world-state: peers=N` and world tick summaries by UTC
  day, and writes `research/progress/server-history.jsonl`. The intranet site itself still reads
  only repository files and never `.azoth/`.
- Extended `platform/intranet/src/stability.rs` with a "Server health over time" section (peak
  players per day and average tick per day charts, summary cards and daily table), server summary
  and history in `/api/stability.json`, and matching method/README/llms text.
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` passed
  (67 tests). Release binary SHA-256
  `67BA5452D1238736A4787CFE7F868471046CFEBBB5F33DF65612A5464C7C6904` rebuilt and restarted on
  127.0.0.1:8095.
- Server binary SHA-256 `BA2C576BB8BFADD88F331BBD10EB46C653A9705C73CB2FB508EB1D61E49D777E`;
  private client SHA-256 `97F17DF315AEF97BED1303BB9D57330BE67E9E0C9E22ACB59DDE68DE837B743C`.

## Result

- `server_history` read 22 world logs and wrote 4 UTC days to
  `research/progress/server-history.jsonl`.
- `GET /api/stability.json` returned 200 with `server_summary`:
  `days=4`, `peak_players=2` on 2026-12-24, `latest_tick_avg_us=36` (0.036 ms) on 2026-12-24,
  `max_tick_us=144327` (144.327 ms) on 2026-12-23, `overruns_max=21`, `tick_summaries=328`,
  `peer_samples=1865`, `log_files=9`. The four daily rows are 2026-12-19/20/23/24 with peak
  players 2/2/1/2 and mean tick averages 4/6/22/36 µs.
- `GET /stability` returned 200 (29,493 bytes), contains "Server health over time",
  "Peak players per day", "Average server tick over time", the method text and the existing
  error-rate sections. All 50 links resolved 200; `/`, `/activity`, `/dictionary`, `/records`,
  `/api/progress.json` and `/llms.txt` returned 200.
- No 4xx/5xx or broken link was found on Stability during this check; the gap was data, not a
  failing route. The page and API now include the server population and tick-latency history.

## Not tested

- Visual rendering in a browser (layout at narrow widths or dark mode) was not inspected here.
- Compressed older world logs (`.gz`) are not included; only plain `.log` files were summed.
- The history file is a snapshot: refresh it with `cargo run --release --bin server_history`
  after new logs arrive; it is not live while the server runs.
