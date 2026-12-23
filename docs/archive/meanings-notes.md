# Notes from the retired meanings.md

Parts of `research/atlas/meanings.md` that were not findings, kept word for word. They
describe the project as it was in October 2026, not as it is now.

# Meanings

This is the inventory of what a New World server has to mean, taken from the
Rust workspace the day it was deleted (2026-10-25). The code remains in git
history under `server/`. A new server may send a message only after its row
here says the fields are understood.

The Python gateway and world under `services/` are the measuring lab. They may
still emit a captured blob. That blob is not a model of the game.

Client build this inventory was taken against: **1.460.6033.6024067**,
SHA-256 `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`.

Evidence words: **measured** (seen on a live client or capture), **partial**
(we know the role, not the fields), **unknown** (bytes we cannot name).

## Blocks that several messages share

Some byte runs repeat across different message types. A shared run means two
messages are talking about the same object, so it is stronger evidence than a
single record's layout: the same value cannot be coincidence when it appears in
types with different headers.

Three blocks are measured, and each is an unnamed field until someone names it.

## What "official" means here

An official-feeling server decides, then tells the client what happened.

- The client asks to move. The server accepts a new transform or rejects it.
- The client asks to join a world. The server chooses the character, the
  territory, and the spawn because it knows those things.
- Another player enters your interest set. The server says so because the
  simulation moved them there.

A transformer is allowed when a field is still unknown. It lives apart from
the simulation, it names the capture and the client build, and the number of
unnamed fields in it is not allowed to grow. Replacing that transformer with
real values is the work. Changing the client later, so we can speak a clearer
protocol, is a second project and does not replace this one. The stock client
stays the test that preservation works.

### The instrument

| Command | What it answers |
| --- | --- |
| `python ef.py re input-contract --surfaces` | every UI surface the client's own action names imply, with its keys and its message families |
| `python ef.py re input-contract --check` | the measured bindings, as a regression test |
| `python ef.py run capture-segments --plan interact` / `--plan panels` | drives one labelled window per surface, using those keys |
| `python ef.py re segment-types --corpus … --segments …` | per-window wire-type counts, named, with `--offset` to read only the new tail |

Keys are not guesses. `research/derived/input-contract.json` resolves them from
`libs/config/defaultprofile.xml` and its includes inside `SharedDataStrm-part4.pak`, and
joins them to `research/derived/wire-type-names.json`. Measured bindings this rests on:
inventory=`tab`, skills=`k`, map=`m`, journal=`j`, social=`o`, guilds=`f4`, season
rewards=`f9`, tokens=`f11`, emotes=`p`, warboard=`n`, raid=`l`, equipment sets=`,`
interact=`e`, abilities=`q`/`r`/`f`, rune=`g`, sheathe=`tilde`, loadouts=numpad 1-9,
mount=`x`, fishing=`f3`, camp=`y`, PvP flag=`u`, dodge=`lshift`, dialogue=`1`..`9`,`0`.

The action lists say what state a press needs before it means anything:
`playerinput_interact` gates on `IfHasValidInteraction` **and** `IfInput ui_interact`, so a
failed interact with nothing targeted is expected, not a defect. `playerinput_gather`
gates on `IfIsGathering`; `playerinput_craft` on `IfShouldCraft`.
