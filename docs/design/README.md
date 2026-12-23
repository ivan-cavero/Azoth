# Everfall · Brand guide

Open [brand.html](brand.html) directly in a browser. All six views run locally.

- **Identity**: switch scenes with the diamonds.
- **Catalog**: interactive examples of actions, form controls, dividers, panels, selection and typography. Use Tab or hover to light the controls, press Channel Azoth, inspect the seal or copy a color. Below Materials and motion, pick a destination on the chart or in the list to turn the compass and trace a route. The bookmark lasts until reload. The hand-drawn chart is schematic and the routes are illustrative.
- **Landing**: featured field note, development journal and visitor guide based on STATUS.md on December 23, 2026.
- **Launcher**: select a profile and try Play / Cancel. Settings previews display options, hides the journal and changes motion until reload. Display options never change the computer.
- **Dev tools**: choose from four client slots to inspect a single large frame, ownership controls, local event filters and preview reset. The initial readings and launch times come from the supplied Client Manager screenshot. The chart lines are illustrative.
- **Intranet**: search eight system entries in the field archive and expand an entry. Dark mode applies only to the archive. The default is paper. The browser remembers the choice when local storage is available.

Pause stops the animation. The guide starts paused if the system requests reduced motion. This prototype has no drag actions and never connects to services, reads client installations or starts a game.

## Reuse in apps

- [Seal](assets/everfall-seal.svg) and [wordmark](assets/everfall-wordmark.svg): original single-ink paths. Inline the SVG to inherit currentColor. The sword is negative space. The metallic versions are the seal and word symbols in brand.html.
- Copy [controls.css](controls.css) with assets/azoth.svg, assets/patina.jpg, and assets/iron.svg. The catalog and launcher also use assets/aeternum.svg and assets/wear.svg. Use .ef-route and .ef-pin with aria-pressed for the destination and bookmark examples. Use class="cta" for Play, class="bronze" for secondary actions and class="choice" with aria-pressed for profiles. The .ef-tabs class goes on the navigation container; set aria-current="page" on its active link. Set --from to the horizontal distance from the new tab center to the previous one for the slide. Use .ef-panel and .ef-check for framed surfaces and checkboxes. Use .ef-disclosure on a details summary to share the diamond with checkboxes. The slider, active tab and dividers use the same inset stone. The paper theme changes the .ef-panel color variables while keeping the frame geometry. Georgia sets titles, Segoe UI sets controls and prose, and Consolas is reserved for technical samples. Use .ef-input, .ef-select, .ef-range, .ef-quiet and .ef-divider for the remaining controls. Select menus use the native picker when the browser lacks base-select support. Keep the surrounding layout and actions in the host app.

## Local reference art

The New World images belong to their respective owners. Keep the art, screenshots and self-contained review copy in the ignored .azoth/brand/ directory. Replace the art or confirm rights before publication. Everfall is independent of Amazon Games.

The source page expects the following local backgrounds. They will be missing from a fresh checkout:

- session.jpg · cropped Client A viewport from the supplied screenshot, for local review only
- [a0.jpg](https://images.ctfassets.net/j95d1p8hsuun/2qBOnicfolhm5ACRcYcVUt/e3a2a7644a9a9cae98548904c89884cb/NWA_KeyArt-Standard-Iconic_WEB_1920x1080.jpg) · portrait
- [a4.jpg](https://images.ctfassets.net/j95d1p8hsuun/1BRMOcIcW8v2998Xw9edIq/40b9287b13f25f5beeec7343bcf7b7b4/NWA_Oahu_Sunset_Final_1920x1080_CT-000023445.jpg) · ash
- [a9.jpg](https://images.ctfassets.net/j95d1p8hsuun/5QgYzHDFoJwmnpyyxi0fcH/a79311c1c344f206a1d5a2eb5fd2aa0d/NWA_S10__ReleaseNotes_LevelCap_Final_1920x1080_Web_EN_CT-000022866.jpg) · launcher
- [a6.jpg](https://images.ctfassets.net/j95d1p8hsuun/6EqlZy3e7oHf4WH0c30WO/c31b699e6ecc024d63d1ac5be91faf62/NWA_S10-Announce-Screen-Castle_Final_1920x1080_Web_CT-000021565.jpg) · castle
- [0.jpg](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/1063730/d2e9eeed4fdbd0e3a3e837f8cfaa0f9edbfc587f/ss_d2e9eeed4fdbd0e3a3e837f8cfaa0f9edbfc587f.1920x1080.jpg?t=1768500124) · ruins
- [2.jpg](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/1063730/386e7e49ad0e8d0b6622f1637646c767ed0c57b8/ss_386e7e49ad0e8d0b6622f1637646c767ed0c57b8.1920x1080.jpg?t=1768500124) · forge
