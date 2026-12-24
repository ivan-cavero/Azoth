# Launcher

The private client is started by `efm`, the client manager in
[`platform/client-manager/`](../../platform/client-manager/README.md). It runs the copy of
the game named by `AZOTH_PRIVATE_ROOT` or `.azoth/private-install.json`, never the Steam
one. [`portable-private-install.md`](../../docs/runbooks/portable-private-install.md) says
how to prepare that copy; `efm install check` checks it.

This folder keeps:

- [`steam_stub/`](steam_stub/README.md): the `steam_api64.dll` the private client loads
  instead of Steam's.
- `runtime-tools/patch-exit-to-menu.py`: the one memory patch not retired yet, because the
  client still left the world after 20 minutes on 2026-12-23
  ([pending](../../research/pending/in-game-timeout.md)). `efm` does not apply it.
- `src/Get-NwPrivateRoot.ps1`: used by the capture kit in `research/tools/capture/`.

Two facts about the client:

- It finds `Game.log` and `savedata` through the Windows known-folder API and ignores
  `LOCALAPPDATA` and `APPDATA` (measured 2026-10-07).
- It checks the gateway's certificate with Windows, so Windows must trust Caddy's current
  root. `efm services status` says if it does; `efm services trust` adds it.

The memory patches and scripts of the old launch path are described in
[`docs/archive/1.460/`](../../docs/archive/1.460/).
