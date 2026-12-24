# Data capture — what, why, and what not to touch

The official servers shut down on January 31, 2027. Every session you play **now** is protocol that later does not exist. This kit records that session without putting hands on the game process.

## What we will NOT do (ban)

Easy Anti-Cheat EOS is active on the live client. These things are exactly what EAC detects and reports to Amazon/Epic **while EAC is active in the target process** — which is always the case for the official launch, and only ever differs for a private launch whose target process was confirmed EAC-free (see [LESSONS.md](LESSONS.md) §6 and the current process status in [STATUS.md](../../STATUS.md)):

| Action | Risk |
| --- | --- |
| `ReadProcessMemory` / RAM dump | Ban |
| Frida, DLL inject, API hook | Ban |
| Debugger (x64dbg, Cheat Engine, ReClass) over `NewWorld.exe` | Ban |
| Patching the exe on disk and launching it | Ban / EAC won't start |
| Drivers to "hide" from EAC | Ban + worse |

There is no reliable "undetected" mode against EAC while the client talks to Amazon. We are not building one. An emulator does not need it: the client **already writes** the login map to `Game.log`, and network traffic is visible at the NIC.

Once we have **our** REP and the client no longer talks to Amazon, protocol reverse engineering is done against our own packets and static analysis of the exe (file). That is another moment.

## What the kit DOES capture (passive)

| Source | What you get | Does EAC see it? |
| --- | --- | --- |
| Official client: `%LOCALAPPDATA%\AGS\New World\Game.log` | The whole state machine, URLs, Omni, REP IP:port, spawn | No. The game itself writes it |
| `pktmon` at the NIC (`--comp nics`) | Encrypted UDP/DTLS + TCP 443. IPs, ports, sizes, handshake timing | It does not inject into the process. It is Windows' packet monitor |
| `netstat -ano` filtered by PID | Launcher/client connections | An OS query, does not open the process with `VM_READ` |
| DNS cache | CloudFront / API Gateway / Vivox resolution | Same |
| Files on disk | channel config, local EAC logs, settings, Steam `runprocess_log` | File reads |

The REP's UDP is encrypted (DTLS). The pcap does **not** give you the protocol in the clear. It gives you:

- the REP's real IP and port (changes per session)
- how many packets, of what size, in what order
- how long the handshake takes

The **clear** part of auth is in `Game.log` (the client prints it). That is worth more than an HTTPS MITM against Amazon, and it does not break the official login.

## How to use it

1. Close weird overlays (not the Steam overlay; that one is already in). Do not have Cheat Engine open "just in case".
2. Build it once: `cargo build --release` in `reverse/everfall-capture`.
3. In an administrator PowerShell at the repository root (pktmon needs it), run
   `reverse\everfall-capture\target\release\everfall-capture.exe start`. Check that it prints
   that it is running as administrator and that pktmon started.
4. Open Steam, launch New World **as always**, log in, enter the world.
5. Play **5-15 minutes** for real: walk, hit a mob, open inventory, swap weapon, talk if you can. The more systems you touch, the more RMI names show up in the log.
6. Press **Q** or Enter in that window, or run `everfall-capture.exe stop` in another one. Wait for `REPORT.md`.
   Do not close the window instead: the packets would stay unconverted.

Real pktmon recording and its conversion have not been tested with this version. Make a short
trial session first. For the private client, use `efm snapshot`.

Output:

```
sessions/YYYYMMDD_HHMMSS/
  REPORT.md                      ← start here
  logs/Game.log.raw              ← do NOT upload (Steam tickets)
  logs/Game.log.redacted
  logs/events.jsonl              ← structured sequence
  network/pktmon.pcapng
  network/connections.jsonl
  extracted/identities.json      ← player, world, REP
  extracted/urls.txt
  extracted/state_machine.jsonl
```

## What to record in each session (priority)

While Amazon lives, the order of value is:

1. **Full login up to InGame** (you already did it once; repeating it with the kit gives pcap + aligned events).
2. **Movement + one combat** (`ActorMover` RMI, abilities).
3. **Inventory / storage** (today the log already fired `GlobalStorageComponentClientFacet_*`).
4. **Territory change / fast travel**.
5. **Entering an expedition** (another `level.pak`, another REP or instance).
6. **War / crafting / trading** — once 1–5 are in the box.

Four hours are not needed. **System coverage** is needed: short, well-labeled sessions.

Rename the folder if you want: `sessions/20260906_ingame_combate`.

## Flags

```text
everfall-capture start
  --skip-pktmon      logs only (if you can't get admin)
  --hash-exe         SHA-256 of NewWorld.exe (~179 MB)
  --session-name X   fixed folder name
  --seconds N        stop by itself
```

## After the capture

`REPORT.md` has a checklist: Steam → Omni → Campfire → queue → REP → V3 → InGame. If a box is missing, that session is no good for that layer.

The HTTP gateway was built from such sessions. After 2027-01-31 no new official session can be
recorded. Pending items that still need one say so (for example
`research/pending/region-http-bodies.md`).
