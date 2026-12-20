# Launcher

The current private launcher is
[`src/Start-NwPrivate.ps1`](src/Start-NwPrivate.ps1). It uses the private root
selected by `AZOTH_PRIVATE_ROOT` or `.azoth/private-install.json` (falling
back to ignored `private-client/runtime/`). On this checkout that is
`D:\Games\New World Private\runtime\`; it copies the executable and
writable configuration files from the operator's install and requires a
separate copy of the installation's entire `assets` directory under the
selected runtime. `config/`, `profile/`, `cache/`, `logs/` and `state/` are
separate directories under the selected root. See
[`portable-private-install.md`](../../docs/runbooks/portable-private-install.md).
Prepare that copy before launch. The launcher refuses a missing or linked
assets root. Discovery includes Steam libraries and `Games\New World` on
mounted local drives. Use `-InstallRoot` to resolve multiple installations.
Run `./services/launcher/src/Test-NwInstall.ps1` from the repository root
for a read-only check. Its automatic search covers `Games\New World`; pass
`-InstallRoot` for a Steam library or a custom path. It checks executable
hashes against the atlas, file identities and asset paths and sizes.
It does not rehash every package or launch the client.

The `python ef.py game` supervisor hides the launcher console and records
lifecycle state under `.azoth/state/` and launcher output under the selected
private root's `logs/` directory.

Two environment facts measured 2026-10-07, both in
[`PRIVATE-CLIENT-RUNBOOK.md`](../../docs/archive/1.400/PRIVATE-CLIENT-RUNBOOK.md):

- The launcher sets `$env:LOCALAPPDATA` to `private-client/profile/Local`, but
  **the game ignores it** and resolves its profile through the Windows
  known-folder API. `Game.log` and `savedata` land under the real
  `%LOCALAPPDATA%\AGS\New World` and `%APPDATA%\AGS\New World\savedata`.
- The client validates gateway TLS through Schannel, so Windows must trust
  Caddy's current local CA before a private run. Run
  `python scripts/trust-caddy-ca.py` once after Caddy has created its PKI.

`python ef.py migrate` moves the previous per-user runtime/profile into those
project-local paths. Run it once after closing the game and any Ghidra process
using the old analysis workspace. Existing private executables are preserved;
pass `-RefreshExe` to the PowerShell launcher only when you want a fresh copy
from Steam.

The seven instrumentation and build-bound patch helpers used during private
startup live in [`runtime-tools/`](runtime-tools/). General operator scripts
stay in the root `scripts/` directory; one-off client probes live under
`reverse/probes/client/`.

**`-Watch` timing.** The watch flow applies the world-phase memory patches once
the process has mapped. Applying them during load hung the client
(`WaitingForQueuedLogin`, `Not Responding`) in the 2026-10-07 A/B; the same
build reached the world without them. The DTLS bypass now runs as a pre-launch
disk patch (the Frida trust-patch crashed the client during startup mapping),
but the world-phase patches still need the client to be at character select.
For a controlled attempt, launch without `-Watch` and apply the patches
manually at char select; see the runbook.

The fuller launcher/update client is a future product direction, not an
implemented service. See [launcher notes](docs/LAUNCHER.md).
