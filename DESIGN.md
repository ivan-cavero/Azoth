---
version: alpha
name: Everfall
description: >-
  Design system for every Everfall surface: the native game launcher first, then the
  public site, accounts and tools. A coast at dusk seen from a ruined watchtower: deep
  ink and sea surfaces, parchment text, one brass accent for the action that matters, and
  drawn key art that makes it read as a game. Original work; it takes the mood of the age
  of exploration, never a game's assets.
colors:
  ink-950: "#090B0B"
  ink-900: "#0F1212"
  ink-850: "#151919"
  ink-800: "#1C2121"
  ink-700: "#283030"
  vellum-100: "#EEE7D7"
  vellum-300: "#B9B2A2"
  vellum-500: "#918C80"
  brass-300: "#E4C07F"
  brass-400: "#D4A95F"
  brass-500: "#B78D49"
  verdigris-400: "#62B6A0"
  lacre-400: "#E27D6E"
  sky-900: "#0B1315"
  sky-700: "#213031"
  horizon-500: "#7A5A40"
  ridge-far: "#34403D"
  ridge-mid: "#1F2A28"
  ridge-near: "#101716"
  shore: "#070909"
  sea-900: "#0C1517"
typography:
  display-xl: { fontFamily: Newsreader, fontSize: 52px, fontWeight: 400, lineHeight: 56px }
  display-lg: { fontFamily: Newsreader, fontSize: 36px, fontWeight: 400, lineHeight: 40px }
  headline: { fontFamily: Newsreader, fontSize: 24px, fontWeight: 400, lineHeight: 28px }
  wordmark: { fontFamily: Newsreader, fontSize: 22px, fontWeight: 500, lineHeight: 24px }
  monogram: { fontFamily: Newsreader, fontSize: 20px, fontWeight: 400, lineHeight: 24px }
  play: { fontFamily: Inter, fontSize: 17px, fontWeight: 600, lineHeight: 20px }
  title: { fontFamily: Inter, fontSize: 15px, fontWeight: 600, lineHeight: 20px }
  body: { fontFamily: Inter, fontSize: 15px, fontWeight: 400, lineHeight: 23px }
  nav: { fontFamily: Inter, fontSize: 14px, fontWeight: 500, lineHeight: 20px }
  body-sm: { fontFamily: Inter, fontSize: 13px, fontWeight: 400, lineHeight: 20px }
  label: { fontFamily: Inter, fontSize: 13px, fontWeight: 500, lineHeight: 16px }
  caption: { fontFamily: Inter, fontSize: 12px, fontWeight: 500, lineHeight: 16px }
  meta: { fontFamily: "Cascadia Mono, Consolas, ui-monospace", fontSize: 12px, fontWeight: 400, lineHeight: 16px, fontFeature: "'tnum' 1" }
spacing:
  grid: 4px
  margin: 40px
  margin-narrow: 28px
  top-bar: 56px
  dock: 96px
  card: 20px
  row: 56px
  button: 40px
  button-small: 32px
  play: 216px x 56px
  drawer: 480px
  sheet: 600px
rounded:
  keycap: 4px
  control: 6px
  card: 8px
  sheet: 12px
components:
  play-button: { backgroundColor: "{colors.brass-400}", textColor: "{colors.ink-950}", typography: "{typography.play}", rounded: "{rounded.control}", height: 56px, width: 216px }
  play-button-hover: { backgroundColor: "{colors.brass-300}" }
  play-button-pressed: { backgroundColor: "{colors.brass-500}" }
  button-primary: { backgroundColor: "{colors.brass-400}", textColor: "{colors.ink-950}", typography: "{typography.label}", rounded: "{rounded.control}", height: 40px }
  button-secondary: { backgroundColor: "{colors.ink-850}", textColor: "{colors.vellum-100}", typography: "{typography.label}", rounded: "{rounded.control}", height: 40px }
  button-quiet: { backgroundColor: transparent, textColor: "{colors.vellum-100}", typography: "{typography.label}", rounded: "{rounded.control}", height: 32px }
  card: { backgroundColor: "{colors.ink-850}", rounded: "{rounded.card}", padding: 20px }
  world-row: { backgroundColor: transparent, textColor: "{colors.vellum-100}", rounded: "{rounded.control}", height: 56px }
  world-row-selected: { backgroundColor: "{colors.ink-800}" }
  progress: { backgroundColor: "{colors.ink-700}", height: 4px, rounded: 2px }
---

# Everfall design system

This is the only design guide in the repository. Every surface links here; none keeps its
own copy. The format follows the
[DESIGN.md spec](https://github.com/google-labs-code/design.md/blob/main/docs/spec.md):
YAML tokens are normative, prose explains how to use them. The previous direction (a
sidebar "instrument" with an engraved chart plate, verdigris accent) is retired as of
2026-12-19: it read as an admin panel, not a game.

| Surface | Path | State |
| --- | --- | --- |
| Native launcher: install, updates, worlds, account | `platform/launcher/` | Working prototype on Rune; sample data, simulated install and update |
| Public site | `platform/web/` | Owned separately; adopts these tokens when it moves to this direction |
| Accounts on the web, internal tools | not built | Follow this file when they start |

## Overview

**Product.** Everfall is a fan preservation project: a private server and its launcher, for
people who already own the New World client, after the official service ends. The launcher
installs the Everfall client (by copying from the player's own New World install, read
only, or by downloading it), keeps it updated, lets the player pick a world and starts it.

**Character.** A game launcher with the restraint of a good book jacket. Dark, calm and
exact; it gets out of the way of the Play button. It never shouts, never promises what it
has not measured.

**World.** A storm-cut coast at dusk: a sea going dark, a warm band on the horizon, a cliff
with a ruined watchtower and one lit window. That is the mood New World's setting borrows
from the age of exploration, and it is where Everfall's own identity comes from. We take
the era and the materials (ink, parchment, brass, sea glass); we never take the game's
frames, gold filigree, runes, Azoth glow, logos, fonts, maps or screenshots.

**What makes it a game launcher, not a panel.**

1. **Key art fills the first screen.** The Play page is a full-width scene drawn in code,
   with the season's headline over it, like a game's own front door.
2. **The dock.** A fixed bar at the bottom holds the three things a player decides every
   time: which world, what is happening (download, update, ready), and the Play button.
3. **One brass button.** Play is the largest, warmest control in the window, and it
   changes its word with the state: Install, Pause, Resume, Update, Play, End session.
4. **Worlds are first-class.** A drawer lists every world with status, region, population
   and ping, with favorites and recent worlds on top, and remembers the choice.

**Better than the launchers it learns from.** From Battle.net: the bottom dock with world
and Play. From Riot and Steam: a world picker that shows ping and population before you
commit. What Everfall does better: the dock always says *why* Play is disabled, in words,
next to it; progress shows real figures (GB, MB/s, time left) and pauses without losing
work; the install offers to copy from the copy the player already owns instead of a 61 GB
download, and says in plain words that the original folder is only read; no ads, no store
tiles, no notification badges; everything works from the keyboard.

**Signature.** The **status mark**: one small drawn shape per state (a ring with a filled
centre, a ring with a brass centre, a dashed ring, a ring with a bar, a crossed ring). The
shape carries the meaning, so it reads without colour. It is used for worlds, updates,
requirements and the sample tag; never a coloured pill.

**Frame detail.** Brass corner ticks (1 pt, 14 pt long, 45 % brass) mark the corners of
the key art and the install sheet, like the corners of a framed print. They are the only
ornament.

## Colors

Dark by default; there is no light theme. Surfaces are near-neutral ink with a trace of
sea green. Text is parchment, never pure white. Colour is rationed: brass is the action,
verdigris is "good", lacre is "broken", and the key art carries the rest.

- **Ink (`ink-950` to `ink-700`).** `ink-950` is the chrome: top bar and dock. `ink-900`
  is the page. `ink-850` is a card or an idle control. `ink-800` is a selected row or a
  hovered card. `ink-700` is a track (progress, switch off) and a pressed secondary.
- **Vellum (`vellum-100`, `-300`, `-500`).** Primary text, secondary text, and
  metadata. Hairlines are `vellum-100` at 9 %.
- **Brass (`brass-400`, hover `brass-300`, pressed `brass-500`).** The Play button, the
  primary button, the active tab rule, switches when on, the selected world's marker, the
  focus ring (`brass-300`), kickers over the key art and the one lit window. Never a
  large surface other than Play.
- **Verdigris (`verdigris-400`).** Online, done, verified, read-only and safe. Install
  and verify progress bars.
- **Lacre (`lacre-400`).** Offline, failed, not enough space, and the reason Play is
  disabled. Never decoration.
- **Key art (`sky-900`, `sky-700`, `horizon-500`, `ridge-far`, `ridge-mid`,
  `ridge-near`, `shore`, `sea-900`).** Only inside the key art and news pictures.
  The sky is a vertical gradient `sky-900` → `sky-700` (36 %) → `horizon-500` (60 %, the
  horizon). Ridges get darker as they get nearer; the sea is `sea-900` with faint
  vellum glints.

No purple, no neon, no glow, no gradient text. The only gradients are the sky and the two
scrims that keep text legible over the art (left: `ink-950` 72 % → 0 at 58 % of the
width; bottom: `ink-900` 0 → 94 % over the lower 45 %).

### Measured contrast

WCAG 2.2 ratios, computed from the tokens above (`src/tokens.rs` asserts them):

| Text | ink-950 | ink-900 | ink-850 | ink-800 | sea-900 |
| --- | --- | --- | --- | --- | --- |
| `vellum-100` | 16.0 | 15.3 | 14.4 | 13.2 | 15.0 |
| `vellum-300` | 9.4 | 8.9 | 8.4 | 7.7 | 8.8 |
| `vellum-500` | 5.9 | 5.6 | 5.3 | 4.9 | 5.5 |
| `brass-400` | 9.1 | 8.6 | 8.1 | 7.5 | 8.5 |
| `verdigris-400` | 8.2 | 7.8 | 7.4 | 6.8 | 7.7 |
| `lacre-400` | 6.9 | 6.6 | 6.2 | 5.7 | 6.5 |

`ink-950` text on the Play button: 9.1 at rest, 11.4 on hover, 6.5 pressed. Progress fills
against their `ink-700` track: brass 6.2, verdigris 5.6 (WCAG 1.4.11 needs 3).

## Typography

- **Newsreader** (serif, SIL OFL 1.1, bundled) for the voice of the world: the Play
  headline (`display-xl`), page titles (`display-lg`), sheet and drawer titles and article
  titles (`headline`), the wordmark and monograms. Never below 20 px, never in controls.
- **Inter** (SIL OFL 1.1, bundled) for the interface: tabs (`nav`), buttons (`label`),
  Play (`play`), card titles (`title`), body and settings text.
- **Mono** (Cascadia Mono, then Consolas) with tabular figures for anything measured or
  copied: versions, sizes, speeds, ping, dates, paths, world zones.
- Sentence case everywhere. No all-caps labels, no letter-spacing tricks. Kickers over
  the art are mono in brass; kickers on cards are `caption` in brass.

## Layout

A fixed window: default 1280 × 800 pt, minimum 960 × 640. Everything sits on a 4 pt grid.

- **Margin.** 40 pt at 1200 pt and wider, 28 pt below. The brand, the headline, the news,
  the world button and every page title start on that margin; the Play button and the
  account chip end on it.
- **Top bar (56 pt, `ink-950`).** Emblem and wordmark; then the tabs Play, News, Updates,
  Settings, About (`Ctrl+1` to `Ctrl+5`), the open one with a 2 pt brass rule at the
  bottom; on the right, an activity chip while something installs or updates on another
  page, the sample tag, and the account chip. Below 1200 pt the sample tag keeps only its
  mark and the account chip only its monogram; both keep their names and tooltips.
- **Play page.** Key art fills the space between the top bar and the dock. Headline block
  at the margin, 44 pt from the top, 520 to 540 pt wide (520 keeps the `display-xl`
  headline on one line at the minimum window). News strip pinned 24 pt above
  the dock: a "News" title row and three cards (88 pt high, 16 pt gaps) that share the
  width.
- **Dock (96 pt, `ink-950`, hairline above).** World button (288 × 56) | status block
  (title, figures on the right, 4 pt bar while something runs, one line of detail) | Play
  (216 × 56). 32 pt between the three.
- **Other pages.** One scrolling column on the margin: a `display-lg` title 32 pt from the
  top bar, then content. News is a 340 pt list beside the article (text at most 640 pt
  wide). Updates is a 400 pt column of cards beside the release notes. Settings is one
  column of cards, at most 760 pt. Account is cards beside a 320 pt security card. About is
  text (at most 600 pt) beside a 320 pt shortcuts card.
- **Overlays.** The world list is a 480 pt drawer on the right, under the top bar, over a
  62 % `ink-950` scrim. The install sheet is a centred 600 pt sheet over a 72 % scrim.

## Elevation & Depth

Flat surfaces separated by tone and hairlines. Shadows only where something floats: the
drawer (`ink-950` 60 %, blur 32) and the install sheet (`ink-950` 70 %, y 16, blur 48).
Depth on the Play page comes from the art's own layers (far ridge, headland, cliff, shore),
not from shadows on the interface.

## Shapes

Small radii: 4 keycaps and thumbnails, 6 controls and rows, 8 cards, 12 the sheet.
Monograms and status marks are circles. Ornament is limited to the brass corner ticks.

## Motion & Micro-interaction

One curve family: critically damped springs, no bounce.

| What | Spring |
| --- | --- |
| Hover, press, selection, switch knob, tab rule | 0.14 s |
| Progress fill | 0.3 s |

- Buttons and cards scale to 98 to 99.5 % on press; nothing grows on hover.
- Hover lightens a surface one ink step, or a hairline to 45 % brass on cards and the
  world button.
- A news card's border turns brass while it is hovered (and the state is tested).
- Nothing pulses, shimmers or loops. Progress moves only when work moves.
- Rune follows the system's reduced-motion setting.
- The simulated install and update run on prototype time (a full download in 16 s) while
  the figures on screen use real sizes and speeds.

## Voice & Content Strategy

- **Language.** Every string a player sees is English: launcher, updater, accounts,
  tools, prototypes, sample data, accessible names, tooltips. Project documents and
  maintainer notes may stay in Spanish; the interface never does.
- **Tone.** Calm and exact. No exclamation marks, no hype ("epic", "seamless",
  "revolutionary"), no greeting headlines.
- **Capitalisation.** Sentence case for titles, buttons, tabs and labels. Short strings end
  without a full stop; sentences keep theirs.
- **Terms.** *Everfall* is the project and the client. *New World* is the game the player
  owns; its folder is always "your New World install". *World* is a server. *Azoth* is
  only the in-game resource. Never "official", never "Amazon server", never "bypass".
- **Actions.** Verbs that name the outcome: Play, Install, Update, Pause, Resume, Verify
  files, Check for updates, Check now, Download, Restart now, Sign out. Never "OK" or
  "Submit".
- **States.** Worlds: Online, Maintenance, Offline; population Low, Medium, High, Full or
  "Queue 214". Game: Not installed, Downloading Everfall, Copying from New World,
  Download paused, Verifying the copy, Installing, Update 1.4.3 is available, Applying
  update 1.4.3, Ready to play; while playing, "Update 1.4.3 applies when the game
  closes". Update checks: "Checked this session" or "Not checked yet". Launcher: Not
  checked, Checking…, Update available, Restart to apply, Up to date.
- **Why, not just no.** A disabled action says why beside it: "Emberfen is under
  maintenance · Choose another world to play now", "Choose a folder on a drive with 64 GB
  free to install.", and Verify files and Uninstall stay visible but disabled with
  "Unavailable while you play; end the session first" or "Unavailable while an update is
  under way".
- **Numbers.** Decimal point; a space before units, none before percent: `61.4 GB`,
  `42.6 MB/s`, `38 ms`, `64%`. Thousands with commas: `41,382 files`. Dates
  `YYYY-MM-DD`, times 24 h. Time left: "48 s left", "16 min left", "1 h 4 min left".
- **Sample data.** Anything not measured carries the sample tag in the top bar (a dashed
  status mark and "Sample data", with a tooltip that says what is made up). Prototype
  buttons say what they do not do: "Prototype: Play shows the launch flow; it does not
  start the game".
- **Legal line.** "Unofficial fan project. Not affiliated with Amazon or Amazon Games." on
  Settings and About; the install sheet says "Everfall never writes to your New World
  folder."

## Components

- **Play button.** 216 × 56, `brass-400`, `play` type in `ink-950` with a drawn glyph
  (play triangle, download arrow). Hover `brass-300`, pressed `brass-500` and 98 %
  scale, focus ring 2 pt `brass-300` at 3 pt offset. Running work turns it into a
  secondary "Pause"; disabled it is `ink-800` with `vellum-500` text and the dock says
  why. It is the window's default button (Enter) when it reads Play.
- **World button.** 288 × 56 card in the dock: status mark, world name (`title`), zone ·
  ping · population (mono), chevron. Opens the world list.
- **World list.** Drawer with a `headline` title, "12 worlds · your choice is saved on this
  PC", a region filter (All, Europe, Americas, Asia Pacific) and sections Favorites,
  Recent, All worlds. Rows (56 pt): status mark, name and zone · type, population bars
  (four 3 pt bars) and word, ping right-aligned in a 48 pt column, star. The selected row
  is `ink-800` with a 2 pt brass marker; the star toggles a favorite without choosing.
  Picking a world closes the drawer and saves the choice.
- **Status block.** Title (`title`), figures right (mono), 4 pt progress, one detail line
  (mono, `vellum-500`, or `lacre-400` when it explains a block).
- **Install sheet.** Title and version; two source cards as radio buttons (Copy from New
  World, Download) with time and size; install folder field with Change; a system check
  of four requirements with status marks; a desktop shortcut switch; Cancel and Install.
- **News card.** 88 pt high: 104 × 72 picture drawn in code, kind (brass caption), title
  (two lines at most), date at the bottom (mono). Hover: brass hairline; press opens the
  article.
- **Cards and settings rows.** `ink-850`, 8 radius, hairline, 20 pt padding, `title` row.
  A setting is a label and a description on the left, its control on the right; paths in
  the description are mono.
- **Segmented control.** 32 pt track in `ink-950`; the chosen option on an `ink-700` face.
- **Switch.** 36 × 20, brass when on with an `ink-950` knob.
- **Progress.** 4 pt, `ink-700` track; brass for transfers, verdigris for verify and apply,
  `vellum-500` while paused.
- **Updates.** With "Update the game automatically" on, the launcher checks at start and
  downloads and applies what it finds; off, it only checks on "Check for updates" and an
  update waits for "Update". With "Update the launcher automatically" on, it checks at
  start and downloads the launcher update, ready for "Restart now"; off, the launcher
  card offers "Check now" and then "Download". Turning a switch on catches up at once.
  An update never replaces files while the game runs: a download finished during a
  session applies when it ends, and with "Download while playing" off the download
  itself waits. Paused or waiting work asks for no frames.
- **Status marks.** 12 to 14 pt; the five shapes in "Signature".
- **Monogram.** Initials in Newsreader on `ink-800` with a brass ring; never a photo.

```rust
// The Play button in the dock, from platform/launcher/src/views/play.rs
play_button("dock/play", "Play", Some(Icon::Play), true)
    .default_button()
    .help("Prototype: Play shows the launch flow; it does not start the game")
    .on_press(State::play)
```

## Accessibility

Target: WCAG 2.2 AA, plus platform conventions.

- Contrast as measured above; every text role passes 4.5:1 on every surface it uses.
- Focus is always visible: 2 pt `brass-300` ring (11.4:1 on `ink-950`).
- Targets: 32 pt for small buttons and segments, 40 pt buttons, 56 pt rows and Play, all
  above the 24 px minimum of WCAG 2.5.8.
- Keyboard: `Tab`/`Shift+Tab` through controls, `Space` presses the focused control,
  `Enter` presses the default action (Play, or Install in the sheet), `Esc` closes the
  world list or the sheet, `Ctrl+1` to `Ctrl+5` open the sections.
- Roles and names: tabs in a tablist; the world list is a dialog with a radio group; the
  install sources are radios; switches, progress bars with values, a status region for the
  dock, news cards as links, the key art as an image with a description. Compact controls
  keep their full names (the account chip is "Account: Rowan Vale").
- Windows contrast themes: the launcher must swap to system colours when a contrast theme
  is on. The prototype does not do this yet; it is the first accessibility item before any
  release.

## Do's and Don'ts

- Do keep one brass button per screen. Don't add a second brass call to action.
- Do say why something is disabled, in words, beside it.
- Do show real units and time left. Don't show a bare percentage for a download.
- Do draw art in code or commission it. Don't use New World screenshots, logos, fonts,
  maps or UI frames.
- Don't add store tiles, ads, badges, "New" stickers, glows, purple gradients, gradient
  text, emoji labels or tracked all-caps.
- Don't write to the player's New World folder, and say so where it matters.
- Don't invent a server state outside sample data.

## Sources

Consulted on 2026-12-19 while writing this file and its redesign:

- [DESIGN.md format spec](https://github.com/google-labs-code/design.md/blob/main/docs/spec.md)
  (Google Labs): section order, token schema, components and references.
- Real DESIGN.md files: Google's
  [Totality Festival](https://github.com/google-labs-code/design.md/blob/main/examples/totality-festival/DESIGN.md)
  and [Paws & Paths](https://github.com/google-labs-code/design.md/blob/main/examples/paws-and-paths/DESIGN.md)
  examples, and the [Linear](https://github.com/VoltAgent/awesome-design-md/blob/main/design-md/linear.app/DESIGN.md)
  and [Stripe](https://github.com/VoltAgent/awesome-design-md/blob/main/design-md/stripe/DESIGN.md)
  analyses in VoltAgent's awesome-design-md. Taken from them: token-plus-rationale structure,
  per-state component variants, a single accent named by role. Not taken: their palettes,
  glass, and weight-700 display type.
- [WCAG 2.2](https://www.w3.org/TR/WCAG22/) for contrast, focus visibility and target size.
- Microsoft Learn: [contrast themes](https://learn.microsoft.com/en-us/windows/apps/design/accessibility/high-contrast-themes)
  and [high-DPI desktop apps](https://learn.microsoft.com/en-us/windows/win32/hidpi/high-dpi-desktop-application-development-on-windows).
- [Rune](https://github.com/anomalyco/rune) (MIT), the native GPU UI framework under
  OpenCode Dev, pinned at `a3f59f27`: layout, springs, UI Automation bridge, headless PNG.
- unslop (Damir Sokolovsky, CC BY 4.0) for the audit vocabulary: one moment, quiet chrome,
  one signature.
- Type: [Newsreader](https://github.com/productiontype/Newsreader) and
  [Inter](https://github.com/rsms/inter), both SIL OFL 1.1.