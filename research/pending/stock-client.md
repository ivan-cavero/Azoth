---
id: pending-stock-client
title: Repeat the main results on an unmodified client
area: world-entry
priority: next
state: open
blocked_by:
system:
sources: [docs/archive/logs/status.md:63, research/docs/state-application.md:151]
---

Finished when entry, movement and state changes are recorded with the stock executable.

## Notes

- All live evidence uses the private DTLS-patched copy 97f17df3..., not the installed stock build 30fe6461.... Repeat without world patches or the private DTLS copy. State when collected: Next (e) and repeated Limits (lines 27, 29, 33, 41, 45); no stock run recorded. (`docs/archive/logs/status.md:63`)
- All UI, movement and authority results use the DTLS-patched private copy 97f17df3. Repeat without world patches or the private DTLS copy. State when collected: STATUS Next (e) still lists the stock client. (`research/docs/state-application.md:151`)
