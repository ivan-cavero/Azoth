---
id: run-20261225-weapon-sequence-resolution
date: 2026-12-25
title: Resolve real animation sequence numbers for all 16 weapons from the client's own files
result: confirmed
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: stock
server:
folder: .azoth/logs/runs/run-20261225-weapon-sequence-resolution
findings: [finding-2026-12-25-slayer-sequence-id-is-a-table-index, finding-2026-12-25-weapon-mannequin-fragments-and-tags]
---

## Question

Can `everfall-pak weapon-anims`, rewritten to use the live sequence-table dump
(`.azoth/animations/client-sequences.json`) and the client's own longest-tags-wins rule, reproduce the
only two weapons with real measured numbers (Greatsword, Hatchet), and produce usable numbers for the
other 14 weapon kinds plus unarmed?

## Setup

- Installed client (static `.adb`/`.xml` files read from its paks): sha256
  `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`.
- Live sequence-table dump already present at `.azoth/animations/client-sequences.json`: private build
  `97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c`, read 2026-12-25, 5,059 entries
  (not re-dumped this run; read-only, no attach, no process started or closed).
- `reverse/everfall-pak/src/weaponanims.rs` rewritten: 16 `Weapon` entries (unarmed + 15 weapon kinds,
  matching `server/crates/everfall-world/src/weapon.rs`'s `WeaponKind`), 68 `Cell` entries (matching
  `server/crates/everfall-world/src/animation/sequences.rs`'s `Cell` enum), `best_match` = longest
  tag-list wins with an extra-tag-hit tiebreak, two-pass `From_<tag>` candidates for
  `Sheathe_UpperBody`/`Unsheathe_UpperBody`.
- Ran `cargo run --quiet -- weapon-anims` from `reverse/everfall-pak` with
  `CARGO_TARGET_DIR=D:\Dev\Azoth\.azoth\build\everfall-pak`.

## Result

- `1,067 of 1,088` weapon*cell rows (16 weapons incl. unarmed x 68 cells) resolved to a number, written
  to `.azoth/animations/server-sequences.tsv`.
- Self-check against the measured table: **Greatsword 57/67, Hatchet 62/68** (119/135, 88 %) match
  exactly. The 16 mismatches and their reasons are listed in
  `research/findings/2026-12-25-weapon-mannequin-fragments-and-tags.md`'s update.
- `cargo build`/`clippy --all-targets -- -D warnings`/`fmt`/`test` all clean for `reverse/everfall-pak`
  (own target dir `.azoth/build/everfall-pak`; 78 tests passed, none new needed -- the tool has no
  `#[cfg(test)]` module, since its correctness needs the installed client's paks).
- Server side: `cargo build`/`clippy --workspace --all-targets -- -D warnings`/`test --workspace` from
  `server/` (`CARGO_TARGET_DIR=D:\Dev\Azoth\.azoth\build\worn-codec`) stayed clean with the new TSV in
  place (58 tests passed; this plumbing itself was built and tested in an earlier pass this session, not
  changed this run).
- `tools\blood.ps1 records check` and `checks all` (`EVERFALL_BLOOD_DISTRO=Debian`) both pass.

## Not tested

- The server was not started; no live client connected to check a weapon actually plays the resolved
  number instead of the legacy fallback.
- Ranged/magic weapons' real aim/shoot/reload actions are not covered by this table (task left open,
  see `research/pending/remote-motion-actions-gaps.md`).
- Whether a different, still-undiscovered tie-break rule reproduces the 16 remaining mismatches exactly
  was not pursued further; each is reported as a known limitation with its own likely cause instead.
