# Decompiles every function of the installed client into .azoth/zword-store.
# It takes hours; run it again to continue. Needs `tools\setup.ps1 -Re`.
param([int]$Workers = 5)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path "$PSScriptRoot/../..").Path
$zword = (Get-ChildItem "$root/.azoth/tools/zword/*/zword.exe" | Sort-Object LastWriteTime | Select-Object -Last 1).FullName
if (-not $zword) { throw 'Zword is missing: run tools\setup.ps1 -Re' }
$game = (Get-Content -Raw "$root/.azoth/private-install.json" | ConvertFrom-Json).source
$store = "$root/.azoth/zword-store"
$log = "$root/.azoth/logs/client-map"
New-Item -ItemType Directory -Force $log | Out-Null
(Get-Process -Id $PID).PriorityClass = 'Idle'

$prepared = & $zword sweep-prepare "$game/Bin64/NewWorld.exe" --store $store
$prepared | Set-Content "$log/sweep-prepare.json"
$ids = $prepared | Out-String | ConvertFrom-Json
if (-not $ids.binary_id -or -not $ids.sweep_id) { throw 'No binary_id or sweep_id in sweep-prepare.json' }
& $zword sweep-run $ids.binary_id $ids.sweep_id --store $store --all --workers $Workers 2>> "$log/sweep-run.log" |
    Set-Content "$log/sweep-result.json"
if ($LASTEXITCODE) { throw "sweep-run ended with $LASTEXITCODE; see $log/sweep-run.log" }
