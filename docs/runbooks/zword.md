# Zword

Zword is a third-party Apache-2.0 static binary analysis engine (CLI and MCP
server). It accelerates decompilation, xrefs, string search and class inspection
on the stock `NewWorld.exe`; it does not run the binary and is not a debugger.
The release is unsigned, so only install the pinned archive in
`toolchain.lock.json` after its SHA-256 check passes.

## Install and configure

```text
tools\setup.ps1 -Re              # Caddy, Ghidra, its JDK and Zword
tools\setup.ps1 -Re -Register    # also adds Zword and its skill to OpenCode
```

The script is safe to run again. It:

- downloads the pinned archive from the official release into `.azoth/downloads/` and
  installs nothing if its SHA-256 differs from `toolchain.lock.json`;
- extracts it to `.azoth/tools/zword/<version>/`;
- with `-Register`, adds the `zword` MCP server to the global OpenCode config with a private
  store (`%LOCALAPPDATA%/zword/store`), import root (`.../samples`), the compact tool
  catalog and `--allow-path-open`. An existing `zword` entry is left as it is;
- with `-Register`, copies the release's `skills/zword` skill to
  `~/.config/opencode/skills/zword/`.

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
