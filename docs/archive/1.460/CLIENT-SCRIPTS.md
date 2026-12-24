# Client scripts replaced by `efm`

These Python scripts started the private client, sent it keys and took its pictures. They
were deleted on 2026-12-24. The code is in git: `git show dddb95c9:<path>`. The memory
patches of the same launch path are in [RUNTIME-PATCHES.md](RUNTIME-PATCHES.md).

This file keeps what they measured and what went wrong with them.

## Starting and entering the world

- 2026-10-27: the Python replay world needed the local player's id to be the character's id.
  Otherwise the client stayed on a black loading screen.
- `[WARNING] Slice:` lines are not a sign that the world is drawn. They stayed at 0 with the
  town, the HUD and the player on screen, so `private-run.py` reported a failure that was
  not one.
- The title screen waits for Space (scan code `0x39`), not Enter.
- Two clients of one Windows user share `Game.log` and `savedata`, and the second launch
  empties the log. On the server, tell them apart by address and port. The source port
  starts at 27000 and skips ports in use.
- `Game.log` uses UTC. The computer's clock was at +02:00 when this caused a wrong reading.
- Two minutes is too long between checks: one disconnection came about 44 s after entering.
- 2026-11-09: with the Python gateway, port 8080 took about 74 s to open and the client asks
  for its login about 50 s after launch. Starting both at once failed with
  `Auth manager does not exist`.

## Keys and mouse

- The game reads Raw Input, so a key needs its real scan code. 2026-10-19: sending only the
  virtual key for TAB and I did nothing, and was first read as a game fault.
- Scan codes: ESC `0x01`, TAB `0x0F`, W `0x11`, I `0x17`, Enter `0x1C`, Space `0x39`.
- The inventory needed TAB held for about 0.6 s.
- `SendInput` needs the window in front. Windows can refuse `SetForegroundWindow`.
- Without DPI awareness the window measured 1022x569 and clicks landed in the wrong place.
- 2026-10-10: choosing the window by its title clicked a browser tab, and Frida attached to
  the browser. Choose it by the process's executable and its window handle.

## Pictures

- 2026-09-19: a picture was a BMP saved with a `.png` name, and it was upside down.
- `bmp-diff.py` counted samples that changed by more than 8 and by more than 40. Pictures
  that differ do not prove that the character moved: a claim of 2026-10-11 based on that was
  withdrawn. Compare positions instead.

## The connection icon

`Game.log` does not record the red cable icon of the HUD. `watch-indicator.py`,
`measure-cable.py` and `icon-timeline.py` read it from pictures. It appears at the left edge,
about x 34 to 130 and y 350 to 470 in a 1382x807 picture, and goes from absent to yellow to
red. Three mistakes gave confident wrong answers on 2026-10-13:

1. Applying the box to a picture of the whole desktop, not of the game window.
2. Using a picture older than the moment being asked about.
3. Trusting the color name. Golden walls counted as yellow, and poppies count as red. Keep
   the crop and look at it.

## Input plans

`capture-segments.py` is now `efm segments`. Each plan starts and ends with an idle segment,
because a difference between segments means nothing without a quiet one to compare. Panels
that need state from the server cannot be opened by keys alone.
