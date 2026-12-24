# Client map on a new PC

The repository has the tools and what we concluded. The decompiled code and the game's data stay on each PC, in
`.azoth/`, and are made again from that PC's own copy of the game. Run all from the root of the repository.

1. `tools\setup.ps1 -Re -Register`: Ghidra, its JDK and Zword at the pinned versions, and the agents of
   `docs/agents/` for OpenCode. `.azoth/private-install.json` must exist
   ([private install](../../docs/runbooks/portable-private-install.md)).
2. Build `reverse/everfall-re` with `cargo build --release` and copy the exe to `.azoth/tools/client-map/`.
   The agents use that copy, so that a new build does not stop them.
3. `reverse\client-map\sweep.ps1`: decompiles every function. Hours.
4. `everfall-re map build` writes the inventory, `everfall-re map functions build` the function index.
5. Give `map-loop.js` to an OpenCode session to run in Code Mode, in the background. The agents use a cheap model
   named in their files; change it when the PC has another provider.

Items: `everfall-pak equipment` writes the catalogue. For the numbers of the client, start a private client, enter
the world, run `reverse\client-map\read-numbers.ps1 -Id <pid>` and write the catalogue again.

How notes are claimed and checked: [the map](../../research/atlas/map/README.md).
