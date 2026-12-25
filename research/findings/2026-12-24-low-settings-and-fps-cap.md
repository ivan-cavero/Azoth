---
id: finding-2026-12-24-low-settings-and-fps-cap
date: 2026-12-24
title: Client low settings and the 20 fps cap live in each usersettings profile and efm shrinks bot windows only after entry
status: current
replaced_by:
evidence: [live, static-data]
builds: [97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: []
functions: []
cards: []
runs: [run-20261224-two-clients-low]
source: run-20261224-two-clients-low
---

## What was measured

- The frame cap is `SerializedOptionsData.m_maxFps` in the per-profile
  `%APPDATA%\AGS\New World\savedata\usersettings_*.javsave` XML. Client A loads
  `usersettings_e02d01d81483a0ff.javsave` and client B loads
  `usersettings_31587e83e84c3084.javsave`. With `m_maxFps=30`, `efm metrics` measured 29.26 fps;
  with `m_maxFps=20`, 19.49–20.21 fps; with `m_maxFps=-1` and vSync true, B measured 155.26 fps.
- Quality values `m_graphicsQuality=1`, `m_effectsQuality=1`, `m_lightingQuality=1`,
  `m_objectsQuality=1`, `m_postProcessingQuality=1`, `m_shadowsQuality=1`,
  `m_terrainQuality=1`, `m_texturesQuality=1` and `m_waterQuality=1` are accepted as Low.
  The client binary contains the ordered label sequence `Undefined Low Medium High Very High`;
  reading index 1 as Low is inferred from that order (the in-game quality screen was not opened).
- Resolution is saved per profile in `m_windowWidth` / `m_windowHeight=1920` / `1080`
  (`m_windowMode=1`, `m_fullscreenWidth/Height=1920/1080`) and mirrored in
  `user_preload_settings.cfg` as `r_Width=1920`, `r_Height=1080`, `r_GraphicsQuality=1`.
  The entry capture was 1920x1061 client pixels; `efm enter` then calls `fit`, which resizes the
  bot window to 1280x720 asynchronously without writing the saved settings.
- Both profiles must be edited: they are separate files and the last closed client rewrites
  `user_preload_settings.cfg` from its own window settings. Editing the javsave XML while the
  clients were closed persisted through launch.
- Cost at idle in world with all low and 20 fps: two clients used about 5.45 GiB and 5.77 GiB RAM;
  combined GPU engine usage reached 98–99.6% on the integrated Radeon 780M. No movement load was
  measured.

## Correction

- 2026-12-24: saved window and preload resolution in both profiles was lowered again from
  1920x1080 to **1280x720** at Ivan's request (the same size `efm fit` gives bot windows),
  keeping all graphics quality at 1 (Low), `m_maxFps=20` and vSync off. Both clients then ran
  at 20 fps at that size, GPU 43 % (`run-20261224-input-timeline`); the previous 1920 files are backed up under
  `.azoth/logs/runs/run-20261224-two-clients-low/`.

## Limits

- In-game confirmation of the quality-preset label and stock-client behaviour were not tested.
- `efm` has no command that writes these settings; the values were edited by hand.
