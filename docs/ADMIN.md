# Local Windows operations

Use `deploy\switch-mode.ps1 status` to check routing; this command does not require
elevation. Switching `private` or `official` edits the Windows hosts file and
requires an elevated PowerShell session:

```powershell
Start-Process powershell.exe -Verb RunAs
```

In that elevated shell, change to the repository root and run:

```powershell
deploy\switch-mode.ps1 private
# Restore the official route when finished:
deploy\switch-mode.ps1 official
```

`efm` runs the hidden Caddy, gateway, and world processes. Use
`efm services start`, `efm services status`, and `efm services stop`;
logs are under ignored `.azoth/logs/`. Caddy listens only on
loopback. Its persistent CA and certificate data is under `.azoth/caddy/`.

Do not create or use an elevated scheduled task that executes commands from a
writable text file. No such bridge is required for Azoth.
