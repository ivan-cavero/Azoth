# Private client runbook — REP carrier live attempt

Operational reference for one narrow experiment: **point the real New World
client's REP connection at `everfall-worldd` (transport in
`server/crates/everfall-net`) and watch whether the client passes REP
registration.** The server now runs the
Carrier layer: it answers the Carrier `SM_CONNECT_REQUEST` with the acceptance
flight (`SM_CLOCK_SYNC` + `SM_CONNECT_ACK` + `SM_CT_ACKS`) and answers the
client's V3 registration (`wire 0x13`) with the `0x3` response from the Atlas
card `flow.world-entry.rung.registration`. The claim this run checks is that the
client moves `WaitingForREPConnection` (14) → `WaitingForActorGameConnection`
(15) and logs `received registration response from REP`. The server also now
arms the **post-registration ladder** once the registration is answered, in the
capture's own order: the `0x15d` heartbeat (and then once a second), the
`0x40a` and `0x1be` "connected" notices, the self-identification record
(`0x65c`), level info (`0x663`) and the emitted state bundle (`0x08`), sent on
the server's own clock, with the reference's `SM_CLOCK_SYNC` **keepalive**
opening the stream and repeating once a second.
See "Post-registration ladder" below for what that can and cannot reach.

**What the differential test settled (2026-11-02).** The twenty ladder records
were compared byte for byte against the Python reference and are identical:
envelope, flags, sub-headers, `numChunks`, sequence, relative sequence, payload
and total length, all twenty. The stream was not: the reference's
`PeerSession.tick` runs `maybe_keepalive` before `maybe_pump_replay`, so the
datagram immediately after the `0x3` answer is an `SM_CLOCK_SYNC` keepalive at
envelope `inbound + 1`, and the ladder then occupies `inbound + 2` onwards. The
spike sent the ladder and nothing else, and the reference's own note on that
keepalive is "CLOCK_SYNC ~1/s after V3 so ClientSDK does not disconnect (4) at
10s of server silence" — the exact symptom (`transportError 4`, about ten
seconds after the last `ladder sent`). The session now emits it. The gate is
`everfall-world/tests/oracle_differential.rs`, regenerable with
`everfall-world/tests/fixtures/oracle_ladder.py`.

The spike is **OpenSSL** presenting an **RSA 2048 self-signed certificate**
(`CN=New World`), matching the Python lab. That was decided by measurement:
`dimpl` (pure-Rust, ECDSA-only) was bound on the REP port and the client sent
**twelve 159-byte ClientHellos and `dimpl` produced no flight at all**
(`dtls error: timeout: connect`), while the client's DTLS works against the
Python world that signs with RSA 2048.

## Preconditions

- The client's REP address is `127.0.0.1:9000`; it comes from
  `services/gateway/src/azoth_gateway/data/worlds.json`. No edit is needed to aim
  the client at the spike server — free that port instead.
- `services/world` (the Python REP server) also binds `127.0.0.1:9000`, so the
  world must **not** be running.
- `python ef.py dev` starts gateway **and** world **and** Caddy. Do not use it
  here; it would bind 9000.
- Caddy IS needed: the private client resolves the AWS hosts to 127.0.0.1 and
  logs in over HTTPS 443, so without it the login never starts
  (`Auth manager does not exist`, `docs/archive/logs/1.460-frontier.md` L32).
- Caddy's local leaf certificates live about 12 h. After the lab sat idle for
  weeks (measured 2026-12-03), the first `caddy start` failed to renew the expired
  ones (`tls.renew ... cannot find the path specified` in `.azoth/logs/caddy.log`)
  and the client again stopped at `Auth manager does not exist`. A second
  `python ef.py caddy stop` / `caddy start` reissued all 34. Check the log for
  `"level":"error"` before launching the client.

## The -Watch Frida set and 1.460

`python ef.py game` always launches the launcher with `-Watch`, which runs the
Frida patch tools. Measured 2026-11-09: on this 1.460 build every `-Watch`
launch died at `Initializing Render Module RenderD3D12` (`0xc0000005`,
ntdll+0x166447) about 5 s after spawn, while the same executable launched with
no `-Watch` reached character select and stayed up. The cause was one stale
address: `frida-eos-stub.py` replaced the 1.400 resolver VA `0x1444F79E0`,
which on 1.460 is a `call qword [rip+0x39d2a1a]` inside another function. The
stub is now build-scoped (`build_sites.identify()`, prologue
`48895c2418564883ec20488bd9488d153c67e503` at `0x1444F8B20`) and refuses on an
unknown build; it attaches to a loaded client and the client stays up.

A second timing bug made it unsafe for the same build. The launcher attached
Frida tools once the process passed 50 MB working set, which is ~1 s into
mapping, while the frontend and the ClientSDK were still initialising. Attaching
there killed the client 3 s later, and even attaching 5 s after
`OnCampfireLoginComplete` was still too early; 45 s and 4 min both survived.
The launcher now waits for `OnCampfireLoginComplete` AND sleeps
`-SettleAfterLogin` (default 60 s) before the first Frida call. Measured
2026-11-09 on 1.460: with both fixes, `python ef.py game` reached character
select, Play, the whole 14→17 ladder and `InGame` with a rendered body, and the
process stayed alive. Known open item from that run: 0 `Slice:` lines, i.e. the
terrain never streams (gate 6).

## Running the lab against the private client: the gateway must be warm

The gateway scans its schema corpus for **~74 s** before it binds
`127.0.0.1:8080` (measured 2026-11-09: `curl /ping` refused until +74 s). The
client reaches its auth call ~50 s after launch, so launching both at once
fails with `Unable to call JavelinGame::RequestHandleLoginSteps - Auth manager
does not exist`, and Caddy logs a 502 for `127.0.0.1:8080`. Start the gateway
FIRST, wait for `GET /ping` to answer 200, and only then launch the client.

Two traps that cost a session: `ef.py gateway stop` leaves the recorded pid
file behind when the process already died, so a later `start` can leave a
second gateway that never binds; and a gateway started with a bare `&` in the
Bash tool dies with the shell. Use `python ef.py gateway start`, then verify
the port with `curl` before the client.

## Commands

```powershell
# 1. free 127.0.0.1:9000 — stop the world (and anything else on the stack)
python ef.py dev status
python ef.py dev stop

# 2. start the gateway (port 8080) and Caddy (443); the world stays down
python ef.py gateway start
python ef.py gateway status
python ef.py caddy start

# 3. start the REP server on 127.0.0.1:9000 (leave it in the foreground)
cd server
cargo run -p everfall-worldd -- [port] <32-hex actor GUID> <objective ids...>
#    trial build:    .\target\debug\everfall-worldd.exe [port] <actor> <ids...>
#    port override:  cargo run -p everfall-worldd -- 9000
#    or:             $env:EVERFALL_NET_PORT = '9000'

# 4. in a second shell, launch the private client and drive it to character select
python ef.py game
#    unattended driver:
#    python scripts/session/private-run.py

# 5. when done: Ctrl-C the server, then
python ef.py gateway stop
```

## Two-client recipe (2026-12-20)

After the single-client stack works (gateway warm, Caddy up, world stopped,
`everfall-worldd` on `127.0.0.1:9000`), launch two private clients against the
same server:

```powershell
# terminal A: server with per-peer actors and the optional peer-scoped force lever
cd server
$env:EVERFALL_PEER_ACTORS = '00112233445566778899aabbccddeeff,0a1b2c3d4e5f60718293a4b5c6d7e8f9'
$env:EVERFALL_MOVEMENT_FORCE_FILE = '<path to force file>'
.\target\debug\everfall-worldd.exe 9000 <actor GUID> <objective ids...>
#    EVERFALL_PEER_ACTORS (F5c): 1..16 comma-separated 32-hex actor GUIDs,
#    strict ASCII hex, unique. When defined and non-blank it replaces the CLI
#    actor for the whole list (connection order, cycling); unset/blank falls
#    back to the CLI actor. Errors start with "EVERFALL_PEER_ACTORS ...".
#    Practical caution: use GUIDs with byte 8 in 0x80..=0xbf (RFC variant 10)
#    and avoid a 00 last byte; see the failed-GUID note below.

# terminal B: client 1 (default instance), then wait until it is InGame
python scripts/session/private-run.py

# terminal C: client 2 (instance 2)
python scripts/session/private-run.py --instance 2 --settle 60 --render-timeout 20
#    or use the dedicated script (adds scripts/gui to the import path; fixed in 0e29b945):
#    python scripts/session/run-second-client.py
```

Measured 2026-12-20 (`.azoth/logs/runs/run-20261220-two-client/`; per-peer
actors in `run-20261220-two-actors-b/` with `EVERFALL_PEER_ACTORS` A/B above):
clients connected as separate DTLS peers `127.0.0.1:27000` and
`127.0.0.1:27001` (local ephemeral ports; do not hardcode them in assertions),
both rendered world/HUD and both logged `registration answered: character_id=...`
(same gateway character_id in both runs). `scripts/session/run-second-client.py`
failed during that run with `ModuleNotFoundError: No module named 'winwindow'`;
fixed in `0e29b945` (adds `scripts/gui` to its import path), so it now imports
`winwindow`. The `private-run.py --instance 2 --settle 60 --render-timeout 20`
form above remains valid and is what produced the measured client 2.

- **`worldd.log` is the authority** for per-peer behavior: every per-peer line
  ends with ` (peer <addr>)`. `Game.log` is shared and locked by client 1;
  client 2 writes no own `Game.log` in this setup (the driver may read client
  1's log and mis-click for instance 2). `private-run.py` still reports the
  known false negative `0 [WARNING] Slice:` despite rendered world/HUD; take
  per-client screenshots by HWND/PID instead.
- **Per-peer actors (F5c) verification:** in `worldd.log` each connection
  logs `session actor=<hex> (peer <addr>)` (actor A for 27000, B for 27001 in
  the measured two-actors-b run) and per-actor ladder/seed lines. In the client
  log check `Player Actor: <32 uppercase hex>` equals the assigned actor; the
  new GUID appears in channel-1 `0x635` verbose lines (with
  `EVERFALL_INPUT_VERBOSE=1`, heads differ per peer: tail8 A `00 11 22 33 44
  55 66 77`, B `0a 1b 2c 3d 4e 5f 60 71`), `0x5b2` is Accepted with the
  seeded IDs retained, `0x1098` answers time, and there are 0
  `ActorMismatch`, 0 state/unmarshal errors. `EVERFALL_PEER_ACTORS` errors
  fail closed with the `EVERFALL_PEER_ACTORS ...` prefix.
- **Manual JUGAR click:** in two-actors-b the driver's automatic click missed
  JUGAR for instance 2 (it read the shared client-1 `Game.log`); a manual click
  on JUGAR after verifying the client-2 window has foreground worked. Do not
  treat a missing client-2 world as a server or actor failure before checking
  that click.
- **Failed GUID caution (not implemented validation):** the
  `ffeeddccbbaa99887766554433221100` actor stalled client 1.460 after InGame
  in a black load (no `GDERenderManager Init`, `Player Actor`, `0x5b2` or
  `0x635`), even as a single client; the server was correct. Cause not
  isolated. Every working GUID observed so far has byte 8 (index 8) in the RFC
  variant-10 range `0x80..=0xbf`; the failed one has `0x77` (variant `01`),
  `ff` first and `00` last. Prefer `0x80..=0xbf` at byte 8 and avoid a
  `00` last byte until a one-byte A/B test is done.
- **Focus and input:** identify each client's HWND/PID (measured run: client 1
  pid/hwnd `4616/0x1270ce0`, client 2 `29340/0x710a20`) and bring the target
  window to foreground (Alt or `SetForegroundWindow`) before a W hold, then
  verify it is foreground. A clean 4.5 s W hold moved only the focused client's
  peer (109/110 moving sample lines, 22.9939 u from `(9341.4336,2790.1025)` to
  `(9351.5010,2769.4297)`); the idle peer stayed 0/110. Test one client at a
  time; `movement-ready`/`movement-live` appear per peer at different times.
- **Force selector:** `127.0.0.1:27001 9400.5,2700.25` in the force file scopes
  the provocation to that peer (`<SocketAddr> x,y`); bare `x,y` applies
  globally to every connected peer. Emptying the file (or changing the selector)
  releases only the peers that were forced and restores their previous
  positions. Measured: FREEZE stayed on peer 27001 (0 chunks for ~450 ms,
  recovery after 3 plausible claims), while peer 27000 kept receiving stream
  chunks with 0 held/desync/freeze lines; symmetry on peer 27000 behaved the
  same way.
- **Cumulative violations warning:** `violations` is cumulative per simulator
  session and `CorrectionPolicy` reads that counter (freeze at 5, Disconnect at
  20; matches `movement.py`); it does not reset after recovery. In an optional
  extra, changing the selector directly without emptying it after a peer had 12
  violations and recovered accumulated 13 (`held violations=13`, later
  `freeze reason=13`, and at 20 `movement-disconnect`); both peers showed
  disconnect. To re-provoke a peer without Disconnect, restart the session or
  use a peer with fewer than 5/20 cumulative violations, or change the policy
  later.
- **Identity/visibility limits:** both clients share the same gateway
  `character_id` because the client sends no `X-Azoth-Instance`; there is no
  per-instance identity. They do not see each other as remote bodies (no
  world/entity replication; `remoteplayer.dynamicslice` blocked in 1.460).
  Both clients are the private DTLS-patched copy, not stock.

Environment: `EVERFALL_NET_PORT` selects the bind port (default `9000`). The
server always binds `127.0.0.1`. The certificate is an **RSA 2048 self-signed**
cert with `CN=New World`, minted in memory at process start; nothing is written
to disk. `everfall-net` links a **prebuilt OpenSSL development package** (the
Windows OpenSSL installer, e.g. `ShiningLight.OpenSSL.Dev`); it does not build
OpenSSL from source, and the package is a prerequisite like the Windows SDK.

Operator notes: `everfall-worldd [port] <32-hex actor GUID> <objective ids...>`
seeds initial tracked objectives (at most 8); `EVERFALL_INPUT_VERBOSE=1` adds
one line per parsed channel-1 `0x635` record. `EVERFALL_MOVEMENT_FORCE_FILE=<path>`
enables the off-by-default movement force lever for desync trials: write `x,y`
in wire-frame coordinates (e.g. `9400.5,2700.25`) to that file while worldd
runs (global to every peer), or `<SocketAddr> x,y` such as
`127.0.0.1:27001 9400.5,2700.25` to scope it to one peer. It is re-read every
tick and should produce `movement-forced`, then `movement-held`/`movement-desync`
and a frozen stream after 5 impossible claims (no disconnect while under 20);
emptying/deleting the file (or changing the selector) logs
`movement-force-released` for the previously forced peers, restores their
previous positions, and after 3 plausible claims the stream resumes
(`accept ... recovered after 3 plausible claims`). Violations are cumulative per
session, so re-provoking a recovered peer keeps counting toward 20; restart the
session or use a peer with fewer than 5/20 cumulative violations. An
unset/blank/unreadable file leaves the position unchanged. Every per-peer log
line ends with ` (peer <addr>)`. `EVERFALL_PEER_ACTORS` (F5c) assigns
per-peer actor GUIDs as described above. Lint and test gate from `server/`
(2026-12-20: 344 tests pass, clippy and fmt clean): `cargo test --workspace
--offline --locked`, `cargo clippy --workspace --all-targets --offline --locked
-- -D warnings`, `cargo fmt --check`.

## What to watch (server stdout, timestamped)

| Line | Meaning |
| --- | --- |
| `datagram received: N bytes from …` | the client's DTLS stack reached our port and sent bytes |
| `flight sent: N bytes to …` | we answered with a real DTLS record |
| `Connected (peer …)` | the DTLS 1.2 handshake completed end-to-end for that peer |
| `application data: N bytes` | a decrypted Carrier datagram reached the world |
| `rep reply sent: N bytes` | the world answered with the acceptance flight or the registration response |
| `registration answered: …` | the `0x3` response went out; the client should leave `WaitingForREPConnection` |
| `connect request answered (1): acceptance flight sent` | the client's `SM_CONNECT_REQUEST` opened the REP Carrier connection |
| `connect request answered (N>1): acceptance flight sent again …` | the client asked for a Carrier connection **after** the REP one was already accepted. That is the only wire shape a late actor-game-connection handshake can take, and it is the measurement rung 15 depends on (see "Rung 15" below) |
| `post-registration ladder armed: N record(s) …` | the post-V3 rungs loaded and framed from the committed corpus, plus the repeating heartbeat |
| `ladder sent: N bytes` | one post-V3 datagram went out on the server's clock: the `0x15d` heartbeat 300 ms after the registration, then the plan's first rung one message interval (30 ms) later, then one datagram per interval (4 ms between chunks of one message, 30 ms between messages). The 17-byte line that repeats once a second is the `SM_CLOCK_SYNC` keepalive; the 25-byte one that repeats once a second is the `0x15d` heartbeat |
| `no carrier reply` | the datagram carried no message this layer answers (e.g. a piggyback ACK) |
| `Closed: <reason> (peer …)` | a per-peer DTLS fatal error retired that peer; other peers keep running |
| `fatal Error: …` | process-level failure (bind/step); the daemon exits |
| `movement-ready: …` / `movement-simulation-summary: …` | per-peer movement authority seeded from the spawn position; periodic counters `samples/adopted/held/violations/stream_flowing/pending/dropped` |
| `movement-held …` / `movement-desync …` / `movement-decision …` | validation outcome: `hold` on implausible movement, `freeze` pauses record-1 at 5 violations, `accept … recovered` resumes after 3 plausible claims, `disconnect` at 20 violations |
| `movement-forced …` / `movement-force-released …` | force lever applied/removed; release restores the previous server position |
| `movement-disconnect: retired from sessions after Disconnect` | peer retired after reaching 20 violations |
| `session actor=<hex> (peer …)` | actor GUID assigned to that connection (F5c; from `EVERFALL_PEER_ACTORS` in connection order or the CLI actor) |
| `world-state: peers=N frozen=M` | periodic per-peer world state view summary (~10 s, F5a) |
| `world tick summary: ticks=… overruns=… schedule_overruns=… max_us=… avg_us=…` | periodic 20 ms tick timing report |

The expected shape of a successful run is: `datagram received` (ClientHello)
→ `flight sent` (HelloVerifyRequest / cookie) → `datagram received` (ClientHello
with cookie) → `flight sent` (ServerHello, Certificate, ServerHelloDone)
→ `Connected` → `application data` (the `SM_CONNECT_REQUEST`) → `rep reply sent`
(the acceptance flight) → `application data` (the V3 registration) →
`rep reply sent` (the `0x3` response) → `registration answered`.

On the client side, `Game.log` should show the registration handler running:
`GameConnectionWrapper: received registration response from REP`, and the state
machine should move `WaitingForREPConnection -> WaitingForActorGameConnection`.

## What falsifies it

| Observation | Reading |
| --- | --- |
| No `datagram received` at all while the client reports connecting | The client never tried our port. Wrong host/port or wrong `RepAddress`; or it aborted before REP. **Not** a certificate result. |
| `datagram received`, `flight sent` (HelloVerifyRequest), then only repeats with no `Connected` and no `fatal Error` | Cookie roundtrip stuck: the client ignored or replayed the HelloVerifyRequest. Look for a second ClientHello datagram. |
| `datagram received`, `flight sent` (ServerHello/Certificate), then `fatal Error` naming a certificate or signature failure | The client reached our `ServerHello` and rejected the certificate. A "no" for this cert shape, not necessarily for RSA. |
| `Connected`, then `application data` but never `registration answered` | The DTLS layer is fine; the Carrier layer did not recognise the registration. The client's V3 may not carry the `00 01 13` marker where the server looks, or the reply was not ACKed. |
| `registration answered`, but `Game.log` never logs `received registration response from REP` and the state stays `WaitingForREPConnection` | The `0x3` body was sent but rejected. The card layout, the VLQ32 length, or the session token is wrong; the response did NOT do its job. |
| `registration answered` and `Game.log` logs `received registration response from REP`, state `WaitingForActorGameConnection` | The client passed REP registration. Proceed to the post-registration ladder. |
| The `ladder sent` lines share one timestamp (a burst) | The pacing regressed. The reference sends one record per interval and the client's Carrier queue truncates a burst; the session's scheduler must release one record per tick, not sweep a deadline. |
| `ladder sent` lines stop and the client logs `Unexpected client disconnect! {"transportError":4}` about ten seconds later | The keepalive stopped. The 17-byte `SM_CLOCK_SYNC` must keep leaving once a second for the whole session — the reference sends it forever, not only while replaying. |

## Post-registration ladder

The rungs above registration, in the order and at the pacing the capture and the
reference use (`services/world/src/azoth_world/rep.py::maybe_send_post_v3`,
`::maybe_pump_replay` and `::maybe_heartbeat`):

| Order | Rung | Wire | Kind | Pacing |
| --- | --- | --- | --- | --- |
| 14 → 15 | `SM_CLOCK_SYNC` keepalive (system channel 3) | — | SEND | the first tick after the `0x3` answer, then once a second for the rest of the session |
| 15 (no transition measured) | heartbeat ping, `PingMsg` | `0x15d` | SEND | 300 ms after the `0x3`, then once a second for the rest of the session |
| 15 (no transition measured) | `CalendarConnectedMsg` | `0x40a` | SEND (once) | one message interval (30 ms) after the heartbeat |
| 15 (no transition measured) | `CoatlicueTimingConfigurationConnectedMsg` | `0x1be` | SEND (once) | one message interval after `0x40a` |
| 15 → 16 | self-identification, `PlayerManagerSelfIdentificationMsg` | `0x65c` | SEND (relayed on the server's clock) | one message interval after `0x1be`, chunked at 1,100 B with a 4 ms gap |
| 16 → 17 | level info, `LevelInfoChangedMsg` | `0x663` | SEND | one message interval after the self-ident |
| 17 → 18 | spawn state, `ReplicatedStateBundle` | `0x08` | SEND (the emitter's `Emission`) | right up to the state bundle, chunked |

The three rows between the keepalive and the self-identification record are the
capture's own seq `0x02`, `0x04` and `0x05`. They are the ladder gap this run
exists to test: both known servers send them before the self-ident and this one
sent self-ident directly. Their cards are `flow.world-entry.rung.ping`,
`flow.world-entry.rung.calendar-connected` and
`flow.world-entry.rung.coatlicue-timing`, every body `measured` (it parses from
the corpus and round-trips through its generated card), with the two unnamed runs
of `0x40a`/`0x1be` carried as fixed byte runs because nobody has named them. The
heartbeat's tick is authored, not replayed: the card names the measured 48-bit
big-endian counter, so each ping continues the captured series by 1,000,000,000
nanoseconds.

The keepalive row is why the ladder's envelopes start at `inbound + 2`: the
reference's outbound counter is `max(1, inbound + 1)`, its `0x3` answer is built
from `inbound + 1` without consuming it, and the keepalive takes that slot. Send
the ladder at `+ 2` with no keepalive and the reference's `+ 1` datagram is
simply missing from the stream.

The `WaitingForREPConnection` → `WaitingForActorGameConnection` transition is
**not** one of these: the atlas measures it as the Carrier actor game connection
reaching state 2 (`[carrier+0xA0] == 2`, getter `0x145A934A0`), a
**transport job**, not a message. The local rig satisfies it with the
client-side patch set `private-run` applies.

> **CORRECTION (2026-11-05, measured).** Both claims above are false. Rung 15 IS a
> message-driven transition: the wire-`0x65c` self-ident handler `FUN_146455ec0`
> calls `FUN_145a88140`, which writes `*(undefined4 *)(carrier + 0xa0) = 2`
> UNCONDITIONALLY (decompiled; a hardware watchpoint captured the store at
> `pc_rva 0x5a882ab`). A static sweep does find it — the "no `mov dword
> [reg+0xA0], 2`" claim below is wrong. Against the Python lab the client crosses
> rung 15 and the `0x65c` handler runs once; against this Rust server the handler
> never runs because **not one record of the post-registration ladder reaches the
> client's stream parser** (paired: parse 2187 vs 1, enqueue 1805 vs 0). See
> `docs/archive/logs/carrier-inbound.md` L6/L7 and rung-15 L34/L36.

## Rung 15: what state 2 is, and the part the server owes

`[carrier+0xA0] == 2` is a field the client writes, not a value it parses:

- the getter is a pure comparison — `0x145A934A0` is
  `cmp dword [rcx+0xA0],2 ; sete al ; ret` (`research/findings/2026-10-25-carrier-flags-move-three-rungs.md`, the
  Carrier flag table); and
- a scan of the whole 1.460 image finds **no** `mov dword [reg+0xA0], 2` — every
  such byte pattern in `.text` is a stack local (`c7 45 a0`). The value comes from
  the client's own connection state machine.

GridMate's state machine puts a connection in state 2 on the CONNECT_ACK path
(`conn->m_state = CST_CONNECTED`, the sequence the reference quotes from
`Carrier.cpp` in `services/world/src/azoth_world/rep.py::carrier_state_datagram`),
and the client's Carrier keeps resending its `SM_CONNECT_REQUEST` until one of our
datagrams is acknowledged. So the server's part is an **answer**, not a message:
whichever Carrier connection is waiting, the request it sends must get the
acceptance flight.

What the server used to do: answer the **first** request only, then go silent for
every later one (`no carrier reply`). The reference latches the same way, and the
measured 1.460 session against it still crossed rung 15 in 167 ms
(`Game.log` 13.210 `start actor game connection` → 13.377 `actor game connection
succeeds`), so the latch is not proven to be the cause — but it made the two cases
indistinguishable. The session now answers a request every
`CONNECT_REPLY_COOLDOWN_MS` (1 000 ms, the client's own lost-packet retransmit
timeout), so the live log says which case it is:

| Server log | Reading |
| --- | --- |
| one `connect request answered (1)` for the whole session | the client never asks for a second Carrier connection: rung 15 is client-owned, and the force is the client-side patch (`frida-rep-force-ladder.py`, VA `0x145A934A0`) |
| `connect request answered (2)` or more, and the client leaves rung 15 | the late handshake was the missing part; keep the answer and watch `WaitingForSpawnPoint` |
| `connect request answered (2)` or more, and the client still times out at rung 15 | the answer reached the client and did not move it: the condition is upstream of the handshake, and the next lever is the write side (a Frida watchpoint on `[carrier+0xA0]` naming the writer) |

The client-side force, if it comes to that, is the patch set in
`services/launcher/runtime-tools/frida-rep-force-ladder.py`: it patches
`0x145A934A0` (and the two rung flags after it) to `mov al,1; ret`, which is a
local answer, not a protocol fact.

**Provenance.** The rungs are re-encoded through their Atlas cards from the
committed corpus (`research/fixtures/wire/wire-bodies.json`,
`research/fixtures/wire/wire-fixtures.json`, `research/derived/state-bundle-fragments.json`),
so the BYTES are the server's framing. The VALUES are still the capture's until
the simulation owns them — `PostV3Ladder::from_captured` says so by name.

Report the server's lines and the two `Game.log` lines verbatim: they are the
evidence.

### What to watch on the client side

After `received registration response from REP`, `Game.log` should show, in
order:

* `GameConnectionWrapper: start actor game connection` then `Update state
  WaitingForREPConnection to new state WaitingForActorGameConnection`;
* `GameConnectionWrapper: actor game connection succeeds` → `WaitingForSpawnPoint`;
* `[GameMessagePort] LevelInfoChanged`, then `GameConnectionWrapper: spawn point
  found` → `WaitingForPlayerSpawn`;
* `GameConnectionWrapper: player spawn succeeds, in game` → `InGame`.

The measured 1.460 boundary is `WaitingForPlayerSpawn`: the client passes
`actor game connection succeeds` and `spawn point found`, then times out at
`State(WaitingForPlayerSpawn) is timeout`. A stall there is the interior of the
spawn bundle, not the transport above it.

**Pass condition for the rung-15 attempt:** the client leaves
`WaitingForActorGameConnection` for `WaitingForSpawnPoint` instead of timing out.
The two lines to grep in its `Game.log` are
`GameConnectionWrapper: actor game connection succeeds` and `Update state
WaitingForActorGameConnection to new state WaitingForSpawnPoint`; the failure is
`State(WaitingForActorGameConnection) is timeout : frames 10,
currentTimeoutIntervalCount 2`.

### What falsifies the ladder

| Observation | Reading |
| --- | --- |
| `connect request answered (N>1)` never appears, and the client times out at `WaitingForActorGameConnection` | no late Carrier handshake was attempted, so the rung is client-owned; see "Rung 15" above |
| `post-registration ladder armed` never appears in the server log | the corpus or its extents were not found; the server still answers registration |
| `ladder sent` lines appear but `Game.log` shows no `LevelInfoChanged` | the rung reached the Carrier but the client did not dispatch it: check the `0x65c`/`0x663` card framing (marker/varint) |
| The client stalls at a NAMED state (`WaitingForActorGameConnection`, `WaitingForSpawnPoint`, `WaitingForPlayerSpawn`) and then logs `State(<name>) is timeout` | the rung above that state did not land; name the state in the report — it is the falsifier, not the fix |
| `@mm_csdkerr_disconnect (4)` / `transportError` right after `ladder sent` | the chunk framing is wrong (flags `0x25`, `num_chunks`, one chunk per datagram) — the differential test says these bytes are identical to the reference, so read the next row before blaming them |
| `transportError 4` about ten seconds after the last `ladder sent`, with the state still `WaitingForREPConnection` | the server went silent; check that the 17-byte keepalive keeps leaving once a second |

## Local proof (no client required)

`cargo test -p everfall-wire` and `cargo test -p everfall-world` replay **real
captured datagrams** through the carrier layer and assert the reply bytes:

- `everfall-world/tests/rep_carrier.rs` replays the captured `SM_CONNECT_REQUEST`
  and the captured (LZ4-compressed) V3 registration from `.azoth/logs/` and
  asserts the acceptance flight, the `0x3` response and the `SM_CT_ACKS` byte for
  byte;
- `everfall-world/tests/post_registration.rs` builds the post-V3 rungs from
  the committed corpus through the Atlas cards and asserts the session releases
  them only after the 300 ms delay, that the self-ident and level-info bodies
  re-encode byte for byte, and that the state rung is the emitter's payload,
  chunked;
- `everfall-world/tests/ladder_order.rs` pins the three pre-self-ident records:
  the session's first six data-channel wire ids are `0x15d`, `0x40a`, `0x1be`,
  `0x65c`, `0x663`, `0x08`; the heartbeat keeps leaving once a second after the
  plan has drained; each of the three bodies equals its corpus record; and each
  later ping's tick is exactly one second later than the last;
- `everfall-world/tests/oracle_differential.rs` is the differential gate: it
  drives the session through the V3 answer and compares the whole post-V3
  stream, datagram for datagram, against the Python reference's own encoding
  (`tests/fixtures/oracle_ladder.py` prints the table it pins). A one-byte
  payload change, a flag, a chunk count, a sequence or a missing keepalive
  fails it by record index; and
- `everfall-wire/tests/carrier_parity.rs` pins the envelope/record framing against
  the same captures.

`cargo test -p everfall-worldd` covers per-peer `Sessions`, fixed 20 ms
`TickSchedule` (including overruns), and `Closed` peer isolation.

`cargo test -p everfall-net` runs
`openssl_dtls12_handshake_and_round_trip_over_loopback`: an `openssl`-crate DTLS
1.2 client against this server over loopback, asserting `Connected` on both sides
plus one application-data round trip; a two-client per-peer test covers two
concurrent remote addresses; and `certificate_is_rsa_2048_with_cn_new_world`
pins the certificate shape.
Both require the prebuilt OpenSSL development package (see `server/README.md`);
with it installed, a plain shell with no environment variables runs them.
