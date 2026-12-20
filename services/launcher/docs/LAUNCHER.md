# Private client launch

## Current implementation

`services/launcher/src/Start-NwPrivate.ps1` uses the runtime selected by
`AZOTH_PRIVATE_ROOT` or `.azoth/private-install.json` (falling back to the
ignored repo-local `private-client/runtime/`). On this checkout the portable
root is `D:\Games\New World Private`: `runtime/` holds the independent copy
of `NewWorld.exe`, configs and the full `assets/` tree (no links/hardlinks),
while `config/`, `profile/`, `cache/`, `logs/` and `state/` are separate
directories. It uses the Azoth Steam API stub. See
[`portable-private-install.md`](../../docs/runbooks/portable-private-install.md).

The game does not honour the launcher's `$env:LOCALAPPDATA` override: it
resolves its profile through the Windows known-folder API, so `Game.log` and
`savedata` land under the real `%LOCALAPPDATA%\AGS\New World` and
`%APPDATA%\AGS\New World\savedata`. See
[`PRIVATE-CLIENT-RUNBOOK.md`](../../../docs/archive/1.400/PRIVATE-CLIENT-RUNBOOK.md)
for the full path table and the Caddy CA trust step a cold setup needs.

`python ef.py game` starts a hidden supervisor and stores its output in
`.azoth/logs/`. `python ef.py game status|stop|restart` manages the same process.
The `-Watch` flow applies build-specific memory probes only after checking that
the target PID is the project-local executable and no EAC process is active.
Treat these as client experiments and re-derive every address when the client
build changes.

## Not implemented yet

There is no desktop updater, patch CDN, launcher UI, or content distribution
service. Keep those ideas out of startup code until there is a concrete update
need.
