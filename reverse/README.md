# Client reverse engineering

This directory contains the tools and local output for analyzing the New World
client. It does not contain runtime server code.

| Path | Purpose |
| --- | --- |
| `everfall-re/` | Executable, type and message scanners, and log analysis |
| `everfall-ghidra/` | Ghidra driver: one function, a campaign or the whole executable |
| `everfall-pak/` | PAK, table, texture, script and UI readers |
| `everfall-capture/` | Recorder for sessions on the official servers |
| `client-map/` | Make the decompiled client, its map and the item numbers on a new PC |
| `tools/` | The Java that Ghidra runs, and what replaced each old script |
| `everfall-probe/` | Frida probes for the private client while it runs |
| `builds/<full-executable-sha256>/` | Ignored Ghidra project, function corpus, pseudocode, indexes, and logs for one client build |

Start with the [decompilation workflow](../research/docs/DECOMPILATION.md).
Run `tools\setup.ps1 -Re` once to install the current locked Ghidra and JDK under
`.azoth/tools/`. Use `everfall-ghidra decompile --symbol <confirmed-name>` for
a targeted function, or `everfall-ghidra corpus` for full function coverage.
Generated output is local, keyed by the full executable SHA-256, and
regenerable. Which tool answers which question:
[`TOOLS.md`](../.agents/skills/everfall-decompile/references/TOOLS.md).

After a client update, `tools\blood.ps1 checks check-builds` lists the records of an older
build, and `everfall-re <command> --check` compares one with the installed client (`az-types`,
`traits`, `messages`, `wire-names`, `facets`, `rtti`).

Start a probe with `efm probe`. Read [its README](everfall-probe/README.md) first: an
address belongs to one build.

Confirmed names and evidence belong in
[`research/atlas/client-functions.json`](../research/atlas/client-functions.json).
Candidate names and pseudocode are analysis aids. They are not recovered
source; verify the behavior Azoth depends on against independent evidence.

## Equipment catalogue

One command builds everything a player can equip from the installed client:

    reverse\everfall-pak\target\release\everfall-pak.exe equipment

It reads the game folder from `.azoth/private-install.json` (`source`), writes
`.azoth/items/equipment.jsonl` first, then `.azoth/items/server-items.tsv` and
`.azoth/items/server-perks.tsv`, then `.azoth/items/icons/`, then
`.azoth/items/summary.json` (temporary files renamed over the targets), and
prints the totals. If `.azoth/items/client-numbers.json` exists (read only,
never written), item and perk numbers are the place of CRC32 of the lowercase id
in its `items` and `perks` lists: all 34,311 items are found with
`number_certain: true`, and `number`/`perk_details` carry those numbers. Without
that file items fall back to the table-order calculation and only the measured
tables are certain; the offsets are checked every run, a missing id is warned,
and a changed client still writes everything. Each JSONL row carries `number`,
`number_certain`, `perks` (real fixed PerkIDs from `Perk1..Perk5`, not buckets)
and `perk_details` (`number`, `id`, `name_es`, `name_en`).
`server-items.tsv` keeps its columns and adds `perks` as the last column:
`number`, `id`, comma-separated `slots` (Equippable words plus Bag, Ammo,
Consumable), `max_durability`, `weight`, `tier`, `min_gear_score`,
`max_gear_score`, `weight_class` or `-`, `two_handed` 0/1, `perks` (comma
separated), `shown_weight_tenths` (`floor(WeightOverride)` of the case-insensitive
`ItemStatsRef` lookup in armour/weapon definitions, empty when none; JSON also
has `shown_weight` as tenths / 10). `server-perks.tsv` has header `number`, `id`, `name_es`, `name_en`,
1,821 rows sorted by number (names empty when there is none). `--no-icons`
skips decoding while still checking existing PNG files; `equipment OUT
[--no-icons]` writes to another folder; `equipment find FILE [--number N]
[--slot S] [--type T] [--text WORDS] [--weight-below N] [--weight-above N]`
searches a written catalogue and prints the number. The catalogue is game data
and stays in git-ignored `.azoth/`. To rebuild the tool:

    cargo build --release --manifest-path reverse\everfall-pak\Cargo.toml
