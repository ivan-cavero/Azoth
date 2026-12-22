# Zword

Zword is a third-party Apache-2.0 static binary analysis engine (CLI and MCP
server). It accelerates decompilation, xrefs, string search and class inspection
on the stock `NewWorld.exe`; it does not run the binary and is not a debugger.
The release is unsigned, so only install the pinned archive in
`toolchain.lock.json` after its SHA-256 and the bundled `SHA256SUMS` checks pass.

## Install and configure

```text
python ef.py setup --re    # optional: also installs Ghidra, JDK and Zword binaries
python ef.py run zword     # download/verify Zword, configure OpenCode MCP + skill
```

`python ef.py run zword` is safe to re-run. It:

- downloads `zword-v0.2.4-x86_64-pc-windows-msvc.zip` from the official release
  into `.azoth/downloads/` and verifies the pinned SHA-256;
- extracts it to `.azoth/tools/zword/v0.2.4/` and verifies both executables
  against the archive's `SHA256SUMS`;
- registers the `zword` MCP server in the global OpenCode config with a private
  store (`%LOCALAPPDATA%/zword/store`), import root (`.../samples`), the compact
  tool catalog and `--allow-path-open`;
- copies the release's `skills/zword` skill to
  `~/.config/opencode/skills/zword/`.

Use `python ef.py run zword --print` to show paths and the MCP command without
changing anything. `--no-client` and `--no-skill` limit what it configures.

## Use

1. Restart or reload OpenCode; `opencode mcp list` should show `zword connected`.
2. Call the `zword` tools (or use `.azoth/tools/zword/v0.2.4/zword.exe`). Paths
   are under the import root, or absolute paths because the MCP entry enables
   `--allow-path-open`. A stock `NewWorld.exe` can be analyzed in place; do
   not copy game assets into git.
3. Treat Zword pseudocode as partial and unverified. Confirm addresses and
   bytes before recording meanings; see `.agents/skills/everfall-decompile/SKILL.md`.

Security: never attach a debugger or execute the binary under analysis, keep
the store private, and never run scripts downloaded with the release. The
executables and store are ignored by git; another PC downloads them on demand.
