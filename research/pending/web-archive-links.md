---
id: pending-web-archive-links
title: Fix the site links to archived documents, or remove the site
area: docs
priority: later
state: open
blocked_by:
system:
sources: [docs/archive/logs/1.460-frontier.md:118]
---

Finished when no link points to a missing document, or `platform/web` is gone.

## Notes

- L20 deferred item: site links to documents moved to docs/archive/1.400 had to wait until the archive move reached main. item-details.ts and project.ts still use research/docs/JAVELIN-PROTOCOL.md; project.ts also uses SERVER-CONTRACT.md. State when collected: Archive is now on main, but platform/web/src/data still points to the old paths, which are absent from research/docs. (`docs/archive/logs/1.460-frontier.md:118`)
