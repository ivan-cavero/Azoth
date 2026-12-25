---
id: run-20261224-two-clients-low
date: 2026-12-24
title: Do two private clients enter the world with low settings, a 20 fps cap and 1920x1080, see each other, and close cleanly?
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: ba2c576bb8bfadd88f331bbd10eb46c653a9705c73cb2fb508eb1d61e49d777e
folder: .azoth/logs/runs/run-20261224-two-clients-low
findings: [finding-2026-12-24-low-settings-and-fps-cap]
---

## Question

Do two private clients launch with the low-performance settings, enter the same world at the same
time, see each other, and close cleanly from inside the world?

## Setup

- Windows 11, screen 1920x1080 at 96 DPI, AMD Ryzen 7 7840HS with Radeon 780M graphics.
- `efm.exe` SHA-256 `9B1C84AFDE1DA703915986FA1A84B32446D0F58AE255C23560668A110EBD5115`;
  gateway SHA-256 `04123CABDC93EDF20C0E2CA00E2898AA8C89C137C1F8FEFF81ED0474FFF79C65`;
  world server SHA-256 `BA2C576BB8BFADD88F331BBD10EB46C653A9705C73CB2FB508EB1D61E49D777E`.
  Services were already running and answering on gateway, world and Caddy.
- Settings were edited while both clients were closed, with backups saved in the run folder.
  `user_preload_settings.cfg` and both `%APPDATA%\AGS\New World\savedata\usersettings_*.javsave`
  files were set to 1920x1080 windowed, `m_maxFps=20`, `m_vsyncEnabled=false`, and every
  graphics quality field to 1 (Low). Client A used `usersettings_e02d01d81483a0ff.javsave`;
  client B used `usersettings_31587e83e84c3084.javsave`.
- Commands: `efm start A`, `efm enter A`, `efm start B`, `efm enter B`, `efm metrics`,
  `efm players`, `efm unlock A/B`, `efm close B`, `efm close A`.

## Result

- Before fixing B's saved profile, A ran at 19.49 fps with `m_maxFps=20` (29.26 fps at the previous
  value 30) while B ran at 155.26 fps because its separate `31587...` profile still had
  `m_maxFps=-1`. After editing that profile too, both clients capped at 20 fps.
- Final pair: A PID 15316 entered the world 42.3 s after launch; B PID 10680 entered 44.0 s after
  launch. Both reported stage `in_world` at position `[9343.196, 2787.624]`.
- `efm metrics` reported A 19.99 fps and B 19.98 fps just after entry, and 20.21 / 20.19 fps just
  before closing. Each client used about 5.45 GiB (A) and 5.77 GiB (B) RAM; combined GPU engine
  was 97.96–99.59% on the integrated Radeon 780M at idle in the world. System CPU was about 24–25%.
- `efm players` listed both actors, `Azoth_Dev` (A, actor `0a1b2c3d...`) and `Azoth_Dev_2` (B,
  actor `00112233...`), with `sees: 1` on both. The world log showed `world-state: peers=2`,
  `aoi: radius=50 nearby_actors=1 ready_actors=1 entered=1` for both peers, and a
  `remote-actor enter` for both actors.
- Entry captures were 1920x1061 client pixels; after `efm enter` ran its asynchronous `fit`, both
  windows were 1280x720. Saved settings stayed 1920x1080 / 20 fps. Captures are
  `client-a-in-world.png` and `client-b-in-world.png` in the run folder.
- Both clients closed with `efm close` after unlocking; no `NewWorld` process remained. The
  server kept listing the peers for about 30 s after close and then `efm players` was empty.

## Not tested

- Movement and remote animation during this run; both clients stayed at the spawn position.
- Longer than about one minute in world, or more than two clients.
- The stock client; all measurements used the private patched build.
- Automatic settings enforcement in `efm`: the profiles were edited by hand.
