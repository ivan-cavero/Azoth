# Portable private install (Everfall)

Prepared 2026-12-20 for this checkout. The private New World copy lives at
`D:\Games\New World Private` on the D: volume (1 TB, free before copy
~673 GB). The original `D:\Games\New World` is only a read-only source and
was not modified.

## Layout and selection

```text
D:\Games\New World Private\
  runtime\                 independent game copy
    Bin64\                 private NewWorld.exe (DTLS disk patch), vendor DLLs, steam_api64 stub
    assets\                130 .pak files, independent copy of the source assets
    bootstrap.cfg engine.json PaksList.lst system_windows_pc.cfg typeindex.json
    steam_appid.txt
  config\install.json      machine-local install metadata (source, hashes, layout)
  profile\Local, Roaming   launcher-provided profile override roots
  cache\tmp                launcher TEMP/TMP, per client instance
  logs\                    client copy/launcher logs
  state\                   pids, client-source.json, source-snapshot.json
```

The checkout selects this tree through the ignored pointer
`.azoth/private-install.json`:

```json
{
  "format": 1,
  "source": "D:\\Games\\New World",
  "root": "D:\\Games\\New World Private",
  "runtime": "D:\\Games\\New World Private\\runtime"
}
```

`AZOTH_PRIVATE_ROOT` overrides the pointer for one process. There is no
fallback: without either, commands that need the client stop and say how to set
it. `efm` resolves it itself. For Python, resolution lives in `lab/paths.py` and `services/launcher/runtime-tools/private_paths.py`;
`Start-NwPrivate.ps1`, `Test-NwInstall.ps1`,
`private-run.py`, `run-second-client.py`, `capture-world-run.py`,
`build-audit.py` and the runtime patch tools use it. Game launch logs and
private-run launcher/snapshot logs go to the portable `logs\` directory;
gateway/world/Caddy logs stay under the checkout's `.azoth/logs/`.

## Preparation and integrity

- Source snapshot: 194 files, 76,574,899,995 bytes; source executable SHA-256
  `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`
  (atlas `installed` role, build 1.460.6033.6024067).
- Copy: robocopy `/E /COPY:DAT /DCOPY:DAT /MT:16` copied 194 files / 71.315 GiB
  with 0 failed; runtime tree after copy: 194 files, 76,574,899,995 bytes.
- DTLS disk patch: `efm install patch` writes it. It was applied:
  `e91a01000090` at VA `0x145DCF9F5` to the private copy only. Private
  executable SHA-256 `97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c`
  (atlas `runtime_copy` role); source executable hash stayed `30fe6461...`.
- Independent copy: `Test-NwInstall.ps1` reports the private executable is
  physically independent, 130 `.pak` files match source paths and sizes and
  are physically independent, and the diagnostic passes.
- Source-still-intact baseline: `state/source-snapshot.json` records file
  count/bytes and source exe hash. `efm install check` compares the private assets
  with the source by name and size; it does not read that baseline.

## Separation: configs, profiles, caches and logs

- **Configurations**: the five runtime config files are independent copies in
  `runtime\` (never links/hardlinks); install metadata is in
  `config\install.json`. The launcher refuses a private root that is a
  reparse point and checks its subdirectories.
- **Profiles**: the launcher points `LOCALAPPDATA`/`APPDATA` at
  `profile\Local` and `profile\Roaming` when the checkout and current user
  accounts match. **Measured limitation (2026-10-07):** New World resolves its
  known folders through the Windows known-folder API and ignores those
  environment overrides, so the client's own `Game.log` and `savedata` still
  land under the current Windows user's `%LOCALAPPDATA%\AGS\New World` and
  `%APPDATA%\AGS\New World\savedata`. Those two OS-level paths are not
  separated per install by this portable layout. For strict per-install
  profile isolation run the client under a dedicated Windows account (its
  known folders are then per-user) or an OS container; the launcher already
  clears inherited profile variables when it runs under another account.
- **Caches/scratch**: launcher TEMP/TMP go to `cache\tmp` (instance N uses
  `cache\tmp\instance-N`); the game's GPU/shader caches remain in its own
  known-folder profile.
- **Logs**: private client launcher/copy logs and `private-run` snapshots go
  to portable `logs\`; lab service logs remain `.azoth/logs/`. The client's
  real `Game.log` is still the known-folder path above; `private-run.py --log`
  can read an explicit copy.

## Dependencies to check on each computer

Run from the checkout:

```powershell
python ef.py setup --core          # once: pinned Python 3.15.3 venv + pyOpenSSL + Caddy
python ef.py doctor                # generic contributor checklist
efm install check                  # private copy, assets, gateway, world server and Caddy
powershell.exe -NoProfile -ExecutionPolicy Bypass -File services\launcher\src\Test-NwInstall.ps1
```

`efm install check` changes nothing. `AZOTH_PRIVATE_ROOT` and `AZOTH_GAME_INSTALL`
select another copy or source. Observed on this computer (2026-12-20):

| Dependency | Observed |
| --- | --- |
| Project venv Python | Python 3.15.3 |
| pyOpenSSL (world DTLS) | 26.5.1 |
| Caddy | v2.11.9 (deploy/bin/caddy.exe) |
| everfall-worldd | server/target/debug/everfall-worldd.exe present and live-tested |
| Rust toolchain | cargo 1.100.1, rustc host x86_64-pc-windows-msvc |
| MSVC linker | present at VS 18 Community path but not on bare PATH; initialize VsDevCmd.bat to build/test |
| OpenSSL runtime DLLs | libssl-4-x64.dll / libcrypto-4-x64.dll on PATH |
| Host routing | mode=status allowlist=34 blocked=34, in-sync (admin needed only to change hosts) |
| Network | gateway 127.0.0.1:8080, Caddy 127.0.0.1/::1:443, worldd UDP 127.0.0.1:9000 |
| Private client tree | 194 files / 76,574,899,995 B, 130 .pak, DTLS disk patch active |
| Caddy CA trust | `efm services status` -> certificate `trusted: true`, `old: 0` |

On another computer, install Python 3.11+, run `python ef.py setup` (pinned
Python, venv, pyOpenSSL, Caddy), provide the game source from Steam or a local
copy, and prepare the same independent runtime/assets copy (or copy the
portable root) before setting the pointer. Rust and the VS Build Tools/OpenSSL
development package are only needed to rebuild `everfall-worldd`; the
prebuilt binary runs without them if the OpenSSL runtime DLLs are on PATH.
PowerShell 5.1 and 7 are both present; `ef.py` uses PowerShell for host
routing and `pwsh` for CA trust/launcher helpers.

## Trusted-certificate compatibility investigation

Findings (observed in source/tests and local experiments, 2026-12-20):

1. The stock New World client does **not** use the Windows trust store for
   REP DTLS: it pins an embedded self-signed `CN=New World` certificate.
   `research/atlas/levers.md` (DTLS verify bypass) and
   `services/world/src/azoth_world/rep.py` record that no CA we control can
   validate against that pin; the private client therefore relies on the
   DTLS verify-bypass jump at `0x145DCF9F5` (`0f 84 19 01 00 00` ->
   `e9 1a 01 00 00 90`, now on disk in the portable `NewWorld.exe`).
2. `everfall-worldd` mints a fresh RSA-2048 self-signed cert (`CN=New World`)
   in memory per start; the Python lab's `services/world/certs/rep.crt` is the
   same self-signed shape. The RSA requirement is real: a pure-ECDSA DTLS
   stack produced no flight from the client.
3. A normal OpenSSL verifier accepts a CA-signed `CN=New World` leaf only when
   that CA is its trust anchor. Evidence in
   `.azoth/logs/runs/run-20261220-portable-install/cert-investigation.txt`:
   - temporary CA-signed leaf vs its own CA: exit 0 (`OK`);
   - same leaf vs Caddy root: exit 2 (`unable to get local issuer`);
   - existing self-signed REP cert vs Caddy root: exit 2 (`self-signed certificate`);
   - existing self-signed REP cert as its own trust anchor: exit 0 (`OK`).
4. The live `everfall-worldd` handshake showed the same normal-verifier
   result: OpenSSL reached `CONNECTION ESTABLISHED`, DTLSv1.2,
   `ECDHE-RSA-AES256-GCM-SHA384`, peer certificate `CN=New World`, and
   reported `verify error:num=18:self-signed certificate`.
5. The `everfall-net` test `a_different_server_certificate_with_the_same_name_is_rejected`
   (part of the Rust workspace 352-test pass) proves a verifying client rejects
   a different certificate with the same `CN=New World`; name matching alone is
   insufficient.

Conclusion: a publicly/CA-trusted certificate does **not** remove the need for
the private client's DTLS verify patch on this build, because the stock client
checks its embedded pin, not Windows/Caddy's trust store. With the patch active
the client uses the permissive verify path, so it accepts the existing
self-signed `CN=New World` RSA-2048 certificate (and would also accept a
CA-signed RSA cert if the server loaded one). Neither `everfall-worldd` nor
the Python lab needs a CA-signed certificate for the private path, and the
Rust server currently has no PEM-loading path; adding one would not enable the
stock client. Keep Caddy's local root trusted in Windows only for HTTPS login
(Schannel), separate from REP DTLS trust.

## Service verification (2026-12-20)

Evidence directory:
`.azoth/logs/runs/run-20261220-portable-install/`.

- **Gateway**: started on `127.0.0.1:8080`; `GET /ping` -> 200
  `healthy: dynamodb.eu-central-1.amazonaws.com`; `GET /health` -> 200
  `{"ok":true}`. Note: default startup with traffic capture enabled scans
  40,885 records in `services/gateway/traffic.jsonl` and rewrote the atlas on
  each record; that default start did not finish promptly on this D: volume
  and was stopped. Live verification used `AZOTH_NO_TRAFFIC=1` (routing and
  handlers unchanged; `observed-endpoints.json` restored to its pre-run
  state after the stopped default start).
- **Caddy**: running on `127.0.0.1:443` and `[::1]:443`.
  `mode status`: 34/34 hosts in sync. Python TLS with the current Caddy root
  (`.azoth/caddy/data/caddy/pki/authorities/local/root.crt`) verified:
  `https://tokenservice.amazongames.com/ping` -> 200 (44 B);
  `POST https://d1w0bfy6smo4d1.cloudfront.net/games/new-world/tokens` -> 200
  (999 B); CMS news/tiles metadata -> 200 (14,329 B / 8,718 B); recent Caddy
  log errors: 0. (`curl.exe` on this Windows host is Schannel and failed only
  with `schannel: the revocation status is unknown`; Python/OpenSSL with the
  Caddy root verified instead.)
- **everfall-worldd**: `server/target/debug/everfall-worldd.exe 9000
  00112233445566778899aabbccddeeff` bound UDP `127.0.0.1:9000`, logged the
  listening banner, and completed a real OpenSSL DTLS 1.2 handshake
  (`worldd-handshake.txt`); server log shows
  `Connected (peer 127.0.0.1:61341)`, `session actor=00112233445566778899aabbccddeeff`,
  and `close_notify`, with 0 bytes stderr. Summary in
  `worldd-verification.json`; raw output in `worldd-verify.out.log`.

## Tests and checks run

| Check | Result | Notes |
| --- | --- | --- |
| `cargo test --workspace` (under VsDevCmd.bat) | **352 passed, 0 failed, 0 ignored** | log `cargo-test.log` |
| `python ef.py world test` | **375 passed, 1 skipped** | Python lab world tests |
| `python ef.py gateway test` | **8 passed / 12 failures / 8 errors (failed)** | environment blocker: a pre-existing `wslrelay.exe` (pid 12560) listens on 127.0.0.1:18080; gateway tests hard-code port 18080 and requests hit the relay/Kiri 404 page. Gateway live routes were verified separately on 8080. |
| `Test-NwInstall.Tests.ps1` | **15 passed, 0 failed** | isolated fixtures; tests unchanged |
| `Test-NwInstall.ps1` explicit root and pointer default | **passed** | source/private roles, physical independence, 130 .pak assets match |
| `python ef.py run private-install` | **28 passed, 0 failed** | layout, DTLS patch, isolation baseline, dependencies |
| `check-paths.py`, `check-docs.py`, `check-launcher-paths.py` | **passed** | launcher paths 21 tools / 23 paths |
| `check-scripts.py` | **failed (pre-existing)** | two untracked pre-existing files not in catalog: `check/check-rust-boundaries.py`, `check/check-tracked.py` |
| `python ef.py test e2e entry` | **failed (pre-existing)** | `scripts/test/_server_gate.py`/stub import raises `SyntaxError: source code string cannot contain null bytes` |
| `trust-caddy-ca.py --check` | **ok** | after changing its PowerShell selector to prefer `pwsh` (5.1 in this shell failed to load `Microsoft.PowerShell.Security`) |
| `py_compile` changed Python files + PowerShell parser | **passed** | `Start-NwPrivate.ps1` and `Test-NwInstall.ps1` parse cleanly |

Not run: launching the private New World client or reaching InGame (no live
session requested; EAC uncertain), stock-client certificate acceptance, and a
long soak. The client executable is still the private DTLS-patched copy, not
stock. Service processes used for verification were stopped afterwards unless
left explicitly running.
