---
id: finding-2026-12-28-input-velocity-field-and-root-motion
date: 2026-12-28
title: The client sends a 3 x f16 body-velocity vector in some attack-lunge input frames and no feet position; dodges follow the CAF root-motion path
status: current
replaced_by:
evidence: [decompile, live, static-data, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033, 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: [0x635]
functions: [0x142a24660, 0x142a26320, 0x1408774e0, 0x142a1e3a0, 0x144870090, 0x142a230b0]
cards: [field.input.velocity, msg.action-list-receive-input-from-client]
runs: [run-20261228-weapon-observer-live2]
source: Zword decompile of stock 30fe6461 on 2026-12-28; offline reading of run-20261228-weapon-observer-live2 actor.json and world logs; CAF root motion in .azoth/tmp/carga
---

## Answer

Yes for one kind of move: an input frame carries an unnamed 3 x f16 body-velocity vector at element 0x100 (wire: 6 bytes, presence-masked). It is present only in frames where the client's attack lunge is moving the body, and not in a dodge or a sprint. The client still never sends its feet position. Dodges must be simulated by the server from the action list and CAF root motion; ordinary (standing) melee lunges are in the animation's CAF root motion too, not in the input.

**Corrected the same day** ([owner's path](2026-12-28-owner-path-in-moves.md)): the vector is what is left of a run when the attack begins, not
the speed of the lunge. The clip's own path comes on top, which explains the "remaining jump" below: all 27 frames that carry it fit path plus
velocity times 0.05 s within 2 mm. The server now reads it.

## Measured: the velocity field

Stock build 30fe6461, Zword:

- Producer 0x142a24660 writes element+0x100 with the 16-byte result of context vtable+0x660 (three floats) at its last block, next to the flag checks.
- Serializer 0x142a26320 writes element+0x100 when it differs from the reference: sub_1408774e0 is f32 to IEEE half (bias 0x70, 10-bit mantissa, 0x7c00/0xfe00) and writes 2 big-endian bytes through the stream, called three times -> 6 bytes. It sits after the three hit lists and the option-15 position, on one presence bit (the server's input_frame.rs already skips it as "6 bytes" and drops it).
- Default element (0x142a1e3a0) has 0x100 = 0, so the vector is absent when zero.

Live, private build 97f17df3, run-20261228-weapon-observer-live2 scenes. actor.json reads element+0x100 as three f32 (probe's "speed"), feet from the owner's actor matrix (actor+0x4b0), every ~50 ms:

- Nonzero in 23 moving frames: greatsword-melee 12 (sequence 4509 attack_primary after 4119 attack_start_charge), spear-melee 11 (4293 attack_primary after 3930), greataxe-melee 2 (one is 0.03; the real one is 5055 attack_start_charge). All are key W held plus attack, layer 0 state 9.
- Direction is the facing vector (greatsword 416: facing (-0.976,-0.216), speed (-4.93,-1.09)); the vector is the displacement per step / dt in u/s. While the lunge runs (greatsword 416-423, spear 417-422) feet[i]-feet[i-1] equals speed[i] * dt within 0.000-0.016 m (median 0.002 m). In the last 2-4 frames of the clip the animation adds a remaining jump the field does not predict (error up to 0.62 m at spear 424), so integrate only while the lunge clip plays.
- Coverage by state (moving feet frames, any script layer 0): state 9 (attack) 23 of 233; state 6 (dodge) 0 of 481; state 25 (sprint) 0 of 54; other 0 of 113. Standing attacks with the same sequence 4509 move 1.3 m with field zero. So the field covers the moving-attack lunge only, not dodge or sprint.
- Raw 0x635 payload decode check: 256 payloads in the live2 session log and 176 in the bow-dodge scene log parse to the end with the measured reader (extended by the 6-byte vector); none carries the vector, and no 0x110 subobject or box is non-empty in the 176 bow-dodge payloads. The live wire bytes of a nonzero vector were not captured (the session's payload log stops at 13:55-14:00 before the melee scenes).

Other 0x635 frame fields (measured from the writer, plus run-20261224-camera-position): flags u64 (options), u16 id, u8 0x08, u8 0x0c, u8 0x28, f32 0x2c (dt, 0.025..0.05), action words at 0x30 (19 u32) and four axes, f32 0xc0 = 0.05, camera yaw/pitch (0xd0 quaternion reduced), camera x/y/height (0xe0, 10 B), 0x110 subobject (always empty 0x03), 0x140 subobject (mask bit 8; absent in all observed payloads), three hit lists (0x400 104 B, 0x420 192 B shot, 0x440 96 B), optional 0xf0 position (option bit 15), the 6-byte velocity, u64 0x468 (bit 16), u8 0x35c (bit 18), u8 0x470, u32 0x474, f32 0x478. 0x140 and 0x110 were not recorded by the input-timeline probe in the melee/dodge scenes, so a feet/root-motion value in them is not ruled out by this run.

## Where dodge and lunge paths come from

- Equip load picks the actionlist fragment (playeractions_dodge.actionlist): Fast -> Dodge_Roll_Fast, Normal -> Dodge_Roll, Slow -> Dodge_Roll_Slow; Overburdened cannot dodge. Its AnimationDrivenMotion branches multiply the clip's root motion: Fast 1.15 (0.92 sprint delay, 0.5 in air), Normal 1.28 front/back and 1.1 side (1.024/0.88 with delay), Slow 1.43
- The clip per weapon/direction is named in .azoth/animations/sequences.tsv (the server's table: clip column; e.g. unarmed_quickstep_f/b/l/r, grtswrd_quickstep_f). The root motion is in the CAF file from SharedDataStrm.pak (chunk 1 starts at file 0x4c8; the root-motion vector is at chunk1+0x58 = file 0x520). Re-read of the extracted CAFs confirms file 0x520: unarmed_quickstep_f 2.854, unarmed_dodgeroll_f_light_to_crch 4.500, unarmed_quickstep_hvy_f 3.000; the CAF also holds a sampled curve after it (2.866..2.854 etc), not only one constant. The document's +0x58 is chunk-relative, not file-relative.
- Measured live distances are lower than the static product (Fast ~4.0 m, Slow ~2.3-2.4 m, Normal ~3.5 m in 10 frames, run-20261225-weight-and-fast-slow-dodge-live; roll.rs already uses 0.28/0.414 Fast and 0.24/0.358 Normal per step). Use the live path constants, or read the CAF per weapon; do not encode the unverified static totals.
- Melee lunge: the attack clips are in the same table (e.g. grtswrd_prim_c1 = Attack_Primary, grtswrd_charge_c1 = Attack_Start_Charge; the greataxe and spear equivalents) and their CAF root motion is the same data source; per-attack CAF values were not read in this task. Measured owner totals in actor.json for the scenes: greatsword 4509 standing 1.32 m, running lunge 2.60 m (batched velocity); 485 1.41 m; 493 2.99 m; spear 4293 running lunge 2.60 m; these are the replay reference in the run.

## Client reaction to a server disagreement

Official design (cards codec.alc-replicated-state, sys.movement-authority; cvars measured from the exe): the client predicts its locomotion; the server validates and sends the authoritative ALCReplicatedState (worldPosAbs feet position, rotation, time). Client-side reconciliation exists: stock 0x144870090 ("ApplyCorrection" through 0x142a230b0; "ApplyCorrectionSlowDownEnd") runs after the action update, computes an error vector and writes a correction onto the ALC component; its thresholds/rates come from a config object (+0x2f0..+0x304) and the cvars javelin.alc-correct-position-desync-during-attack-slow-down and javelin.alc-correct-lateral-desyncs-during-attack-slow-down; the description "If we can't resolve this fraction of the error using physics alone, a snap is required..." confirms smoothing then snap. The exact blend/snap curve is not decoded and the local player's ALC update path is still pending. The server's input authority levers are input combine/throttle/wipe (javelin-server.alc-speed-hack-fix-v2-wipe-inputs etc), not a direct position push.

## Server consequence

- Remove the camera-distance guess from the feet: decode element 0x100 (3 x f16 BE) in everfall-wire InputFrame; when present and the pose is an attack lunge, advance the body by velocity * dt (dt from the frame's 0x2c or the server tick; dt is ~50 ms in the capture) for as long as the lunge clip plays, then stop (the field is zero after). This removes the up-to-5 m guess error in W-held melee lunge frames.
- For dodges (no velocity in the input in all 481 moving frames) and standing attacks (field zero), simulate the deterministic path: load class + direction + dodge path per step (already in body/roll.rs for straight back; extend to the four directions with the measured per-load path), and the attack lunge CAF/measured path per weapon+attack. Keep the feet invariant to camera position/idle/aim, since the input still carries only camera x/y/height and yaw/pitch.
- Send the authoritative feet in the owner's ALCReplicatedState worldPosAbs (and remote state) so the client can apply ApplyCorrection; today the owner's local state is still captured variants (pending-local-player-state), so the official reconciliation has nothing to correct to.
- Invariants: owner and remote feet within 0.1 u while the camera is pushed by a wall, during aim, dodge, lunge and at rest; feet never move when only the camera moves. Smallest regression: replay the existing actor.json dodge/lunge scenes offline through Body with the velocity field added and a 0.1 u bound; and a live two-client scene with the camera against a wall during a dodge and a W-held greatsword attack.
- Limits: no live bytes of a nonzero velocity field yet; 0x140/0x110 unobserved in dodge/attack; per-weapon attack CAF root motion unread; correction blend not decoded.

## Entries to merge into existing files (not edited here)

- research/atlas/client-functions.json: update 0x142a24660 (writes 0x100 from context vtable+0x660), 0x142a26320 (0x100 is 3 x f16 BE presence bit; writer of 6 bytes), add 0x1408774e0 (f32->f16), add 0x142a230b0 (ApplyCorrection), add 0x144870090 (ApplyCorrection / ApplyCorrectionSlowDownEnd).
- research/atlas/ontology/concepts/msg.action-list-receive-input-from-client.json: name the 6-byte 0x100 member as field.input.velocity; add that the server currently skips it in input_frame.rs; note 0x140/0x110 remain unexercised.
- research/pending/camera-distance.md: camera-only capture is answered; remaining is root-motion simulation and the velocity field; link pending-root-motion-dodge-lunge-path and the live capture of a W-held lunge.
- server/crates/everfall-wire/src/input_frame.rs: return the 3 halved floats as velocity when present; everfall-world body.rs use it for lunge and stop using CameraToFeet during dodge/lunge.
