# Everfall launcher (prototype)

A native launcher prototype built on Rune (pinned by git revision in `Cargo.toml`). It
shows the whole player flow: the Play page with key art, the world list, installing the
client, game and launcher updates, News, Settings, Account and About. The design source of
truth is the repository's root [`DESIGN.md`](../../DESIGN.md).

> **Everything is simulated.** The prototype downloads nothing, installs nothing and never
> starts the game: install, update and Play run on a timer with sample data, and the top
> bar says "Sample data". To play today, use `python ef.py game` from the repository root.
>
> **Your New World install is read-only.** The launcher only shows its path; it never
> writes to, moves or starts that folder.

The only file the prototype writes is the world choice (world, favorites, recent worlds) in
`%LOCALAPPDATA%\Everfall\launcher-prototype.txt`.

## Run

From `platform/launcher/`:

```text
cargo run                                  # the window, 1280 x 800, minimum 960 x 640
cargo test --all-targets                   # state, layout, keyboard, contrast, DESIGN.md drift
cargo clippy --all-targets -- -D warnings
```

The tests run headless. They cover the install, update and play flows, keyboard routing,
overflowing or cut text at 960 × 640 and 1280 × 800 in every preview scene, WCAG contrast,
and that colours, type, spacing and radii match `DESIGN.md`.

## Previews

Debug builds include Rune's headless renderer. Each preview is a named scene from
`SCENES` in `src/main.rs`, rendered at 2× (a 960 × 640 pt preview is 1920 × 1280 px):

```text
cargo build
./target/debug/everfall-launcher.exe --snap preview/play.png --scene play --settle
./target/debug/everfall-launcher.exe --snap preview/play-min.png --scene play --settle --size 960x640
```

`preview/*.png` is ignored by git; regenerate the set after any visual change. The `-min`
files are the 960 × 640 minimum window.

| Preview | Scene | Size |
| --- | --- | --- |
| `play`, `play-min`, `play-wide` | `play` | default, 960x640, 1600x1000 |
| `play-maintenance`, `playing`, `not-installed`, `install-sheet`, `install-no-space`, `downloading`, `paused`, `installing`, `update-available`, `updating` | same name | default |
| `servers`, `servers-min` | `servers`, `servers-americas` | default, 960x640 |
| `news`, `news-min` | `news`, `news-maintenance` | default, 960x640 |
| `updates`, `updates-min` | `updates`, `updates-downloading` | default, 960x640 |
| `settings`, `settings-min` | `settings` | default, 960x640 |
| `account`, `account-min`, `signed-out` | `account`, `account`, `signed-out` | default, 960x640, default |
| `about`, `about-min` | `about` | default, 960x640 |

## Not done yet

- Windows contrast themes (system colours when a contrast theme is on).
- A run in a live window: hover, pressed and focus states and tooltips are tested in
  state, not seen on screen.
- Any real download, install, update or launch.