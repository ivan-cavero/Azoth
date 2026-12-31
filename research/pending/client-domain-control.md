---
id: pending-client-domain-control
title: Decide from the private client where each domain goes
area: client-tools
priority: later
state: dropped
blocked_by:
system:
sources: [user request 2026-12-22]
---

Finished when a private client sends each domain to the address chosen for that client, with no hosts file change, and every contacted domain is listed as ours, outside or blocked.

## Notes

- Today the hosts file redirects the names in `deploy/hosts-allowlist.json` to loopback for the whole computer, which needs elevation and also affects the normal game.
- First find where the client gets each name (executable, pak or a downloaded configuration) and which function resolves and connects. Then choose between changing the data, patching the private copy or resolving names inside the process, with the evidence for each. None of them has been tried.
- The choice must be per client, so that two clients can use two servers (see pending-several-worlds).
- The client checks certificates, so our own endpoint needs a trusted certificate or a measured change to that check in the private copy only.
- Only the private copy changes. The Steam install is read-only.

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
