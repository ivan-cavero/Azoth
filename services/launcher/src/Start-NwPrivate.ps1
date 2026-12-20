#requires -Version 5.1
# Launch New World WITHOUT Steam and WITHOUT EAC.
# Uses an Azoth steam_api64 stub in a private runtime dir. Never overwrites the Steam install.
[CmdletBinding()]
param(
    [string]$InstallRoot = $env:AZOTH_GAME_INSTALL,
    [string]$RuntimeRoot,
    # Which private client this is. 0 = not given: read AZOTH_CLIENT_INSTANCE, else 1.
    # Instance 1 keeps every historical path, so a single-client run is unchanged.
    # See the multi-client note below for what actually collides.
    [int]$Instance = 0,
    [switch]$Watch,
    [switch]$RefreshExe,
    # Seconds between `OnCampfireLoginComplete` and the first Frida attach.
    # Measured 2026-11-09: attach 5 s after login killed the client; 45 s and
    # 4 min both survived. scripts/session/private-run.py defaults to 60.
    [int]$SettleAfterLogin = 60
)

$ErrorActionPreference = 'Stop'
$SteamAppId = '1063730'
# $PSScriptRoot is NOT bound while param() defaults are evaluated in an advanced
# script under Windows PowerShell 5.1, though it is under pwsh 7. Measured
# 2026-10-09: with the default inside param() the launcher dies with
# "Cannot bind argument to parameter 'Path' because it is an empty string", and
# the client window never appears. Both ef.py and scripts/private-run.py invoke
# powershell.exe (5.1), so the whole documented run path was dead. Resolve the
# default here, where $PSScriptRoot is always available.
$repo = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..\..'))
# ----------------------------------------------------------------------------
# MULTI-CLIENT INSTANCES (two clients, one world server)
#
# WHAT COLLIDES when two private clients run at once, measured or read from the
# code on 2026-10-19:
#   * THIS launcher's own state: `game.pid`, `eos.pid`, `client-source.json`, and
#     the scratch TEMP dir. Fixed here: instance N>1 gets its own state dir and
#     its own TEMP dir.
#   * The client's log and savedata do NOT separate. The client resolves both
#     through the Windows known-folder API and IGNORES the LOCALAPPDATA/APPDATA
#     overrides below (measured 2026-10-07, see
#     research/docs/PRIVATE-CLIENT-RUNBOOK.md), so two clients write ONE
#     %LOCALAPPDATA%\AGS\New World\Game.log - and each launch truncates it.
#     Do not try to fix this by pointing the profile elsewhere; it is a property
#     of the binary, not of this script. Verify a second client in
#     `.azoth/logs/world.log` (every REP event carries its `peer`) instead.
#   * The private executable is shared ON PURPOSE: it is one 179 MB copy and
#     scripts/patch-dtls-disk.py patches exactly that path, so one patch serves
#     both clients. A different -RuntimeRoot would need its own DTLS patch.
#     NEVER pass -RefreshExe to an instance > 1: it would overwrite that shared
#     copy with the unpatched Steam executable and break DTLS for BOTH clients.
#   * The client's REP source port starts at 27000 per PROCESS and it skips a
#     port it cannot take (measured: rep_traffic.jsonl shows 27000->27003), so a
#     second client takes a different port and gets its own server-side
#     PeerSession.
#   * `-Watch` is refused for instance >1: those Frida patches select the FIRST
#     NewWorld.exe window, so they would patch the other client.
# ----------------------------------------------------------------------------
if ($Instance -le 0) {
    $Instance = if ($env:AZOTH_CLIENT_INSTANCE -match '^\d+$') { [int]$env:AZOTH_CLIENT_INSTANCE } else { 1 }
}
if ($Instance -lt 1) { throw "Instance must be 1 or greater (got $Instance)." }
if (-not $RuntimeRoot) {
    $portableRoot = $env:AZOTH_PRIVATE_ROOT
    if (-not $portableRoot) {
        $pointer = Join-Path $repo '.azoth\private-install.json'
        if (Test-Path -LiteralPath $pointer) {
            try {
                $pointerData = Get-Content -LiteralPath $pointer -Raw | ConvertFrom-Json
                if ($pointerData.root) { $portableRoot = [string]$pointerData.root }
            } catch {
                $portableRoot = $null
            }
        }
    }
    if (-not $portableRoot) { $portableRoot = Join-Path $repo 'private-client' }
    $RuntimeRoot = Join-Path $portableRoot 'runtime'
}
$repoLauncher = Split-Path -Parent $PSScriptRoot
$stubDll = Join-Path $repoLauncher 'steam_stub\steam_api64.dll'
$stubBuild = Join-Path $repoLauncher 'steam_stub\build.ps1'
$privateRoot = Split-Path -Parent $RuntimeRoot
$profileLocal = Join-Path $privateRoot 'profile\Local'
$profileRoaming = Join-Path $privateRoot 'profile\Roaming'
$configRoot = Join-Path $privateRoot 'config'
$cacheRoot = Join-Path $privateRoot 'cache'
$logsRoot = Join-Path $privateRoot 'logs'
# Per-instance state: instance 1 keeps `private-client\state` (ef.py reads
# `state\game.pid` there), instance N>1 gets `state\instance-N` so the two
# clients cannot overwrite each other's pid file or source-hash record.
# Per-instance state: instance 1 keeps `private-client\state` (ef.py reads
# `state\game.pid` there), instance N>1 gets `state\instance-N` so the two
# clients cannot overwrite each other's pid file or source-hash record.
#
# Join-Path takes TWO arguments in Windows PowerShell 5.1; the three-argument form is
# pwsh 7 only. Written as 5.1-safe nesting on purpose: with the 3-arg form, 5.1 does not
# throw at the call site, it re-parses the extra argument as a POSITIONAL argument of
# this script and the launcher dies with
#   "No se encuentra ningun parametro de posicion que acepte el argumento 'instance-2'"
# which looks like a parameter-binding bug in the launcher, not a Join-Path bug. Measured
# 2026-10-22: `pwsh` is absent on this machine, so `launcher_shell()` falls back to 5.1
# and the second-client path never launched.
$stateDir = if ($Instance -eq 1) { Join-Path $privateRoot 'state' } else { Join-Path (Join-Path $privateRoot 'state') "instance-$Instance" }
$repoTmp = if ($Instance -eq 1) { Join-Path $cacheRoot 'tmp' } else { Join-Path (Join-Path $cacheRoot 'tmp') "instance-$Instance" }
New-Item -ItemType Directory -Force -Path $repoTmp | Out-Null
$env:TEMP = $repoTmp
$env:TMP = $repoTmp

function Find-GameInstall {
    $candidates = [System.Collections.Generic.List[string]]::new()
    if ($env:AZOTH_GAME_INSTALL) { $candidates.Add($env:AZOTH_GAME_INSTALL) }
    $programFiles = [Environment]::GetFolderPath([Environment+SpecialFolder]::ProgramFilesX86)
    if ($programFiles) { $candidates.Add((Join-Path $programFiles 'Steam\steamapps\common\New World')) }

    $steamRoots = @()
    foreach ($key in @('HKCU:\Software\Valve\Steam', 'HKLM:\SOFTWARE\WOW6432Node\Valve\Steam')) {
        if (Test-Path $key) {
            $value = Get-ItemProperty -LiteralPath $key
            foreach ($property in @('SteamPath', 'InstallPath')) {
                if ($value.$property) { $steamRoots += $value.$property }
            }
        }
    }
    foreach ($steamRoot in ($steamRoots | Select-Object -Unique)) {
        $steamApps = Join-Path $steamRoot 'steamapps'
        $candidates.Add((Join-Path $steamApps 'common\New World'))
        $libraryFile = Join-Path $steamApps 'libraryfolders.vdf'
        if (Test-Path -LiteralPath $libraryFile) {
            $text = Get-Content -LiteralPath $libraryFile -Raw
            foreach ($match in [regex]::Matches($text, '"(?:path|[0-9]+)"\s+"([^"]+)"')) {
                $library = $match.Groups[1].Value -replace '\\\\', '\'
                $candidates.Add((Join-Path $library 'steamapps\common\New World'))
            }
        }
    }
    foreach ($drive in [IO.DriveInfo]::GetDrives()) {
        if ($drive.DriveType -in 'Fixed','Removable' -and $drive.IsReady) {
            $candidates.Add((Join-Path $drive.RootDirectory.FullName 'Games\New World'))
        }
    }
    $found = @(foreach ($candidate in $candidates) {
        if (Test-Path -LiteralPath (Join-Path $candidate 'Bin64\NewWorld.exe') -PathType Leaf) {
            (Resolve-Path -LiteralPath $candidate).Path
        }
    })
    $found = @($found | Sort-Object -Unique)
    if ($found.Count -gt 1) { throw 'Multiple New World installations. Specify -InstallRoot.' }
    if ($found.Count -eq 1) { return $found[0] }
    throw 'New World install not found. Install it through Steam or set AZOTH_GAME_INSTALL.'
}

if (-not $InstallRoot) { $InstallRoot = Find-GameInstall }
if (-not (Test-Path -LiteralPath (Join-Path $InstallRoot 'Bin64\NewWorld.exe'))) {
    throw "Game install not found: $InstallRoot"
}
$InstallRoot = (Resolve-Path -LiteralPath $InstallRoot).Path
$RuntimeRoot = (Resolve-Path -LiteralPath $RuntimeRoot).Path
foreach ($path in @($RuntimeRoot, $privateRoot, (Join-Path $RuntimeRoot 'Bin64'), $stateDir, $configRoot, $cacheRoot, $logsRoot, $profileLocal, $profileRoaming)) {
    $directory = Get-Item -LiteralPath $path -Force -ErrorAction SilentlyContinue
    if ($directory -and ($directory.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Private directory must not redirect writes: $path"
    }
}
$sourcePrefix = $InstallRoot.TrimEnd('\') + '\'
$privatePrefix = (Split-Path -Parent $RuntimeRoot).TrimEnd('\') + '\'
if ($privatePrefix.StartsWith($sourcePrefix, [StringComparison]::OrdinalIgnoreCase) -or
    $sourcePrefix.StartsWith($privatePrefix, [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Install and private directories must be separate.'
}
$assetsDst = Join-Path $RuntimeRoot 'assets'
$assets = Get-Item -LiteralPath $assetsDst -Force -ErrorAction SilentlyContinue
if (-not $assets -or -not $assets.PSIsContainer -or ($assets.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
    -not (Get-ChildItem -LiteralPath $assetsDst -File -Filter '*.pak' | Select-Object -First 1)) {
    throw "Prepare an independent assets copy before launch: $assetsDst"
}
$officialExe = (Resolve-Path -LiteralPath (Join-Path $InstallRoot 'Bin64\NewWorld.exe')).Path
# Two clients at once are the point of -Instance, so only a second copy of the
# SAME instance is refused. Instance 1 keeps the historical hard guard: a
# NewWorld.exe this launcher did not start is exactly the ambiguity that made
# single-client runs unreproducible.
$existingClients = @(Get-CimInstance Win32_Process -Filter "Name = 'NewWorld.exe'")
if ($Instance -eq 1) {
    if ($existingClients.Count) {
        throw "Another NewWorld.exe is running (pid $($existingClients[0].ProcessId)); close it before starting the private client."
    }
} else {
    # Instances share ONE executable (and one DTLS disk patch), so the process
    # path cannot tell two clients apart - the per-instance pid file can.
    $instancePidFile = Join-Path $stateDir 'game.pid'
    if (Test-Path -LiteralPath $instancePidFile) {
        $recordedPid = (Get-Content -LiteralPath $instancePidFile -Raw).Trim()
        if ($recordedPid -match '^\d+$' -and (Get-Process -Id ([int]$recordedPid) -ErrorAction SilentlyContinue)) {
            throw "Client instance $Instance is already running (pid $recordedPid); close it first."
        }
    }
}

if (-not (Test-Path -LiteralPath $stubDll)) {
    Write-Host "Building steam_api64 stub (no Steam)..."
    & $stubBuild
    if (-not (Test-Path -LiteralPath $stubDll)) { throw "Stub DLL missing: $stubDll" }
}

$rtBin = Join-Path $RuntimeRoot 'Bin64'
New-Item -ItemType Directory -Force -Path $rtBin | Out-Null
New-Item -ItemType Directory -Force -Path $profileLocal, $profileRoaming, $stateDir, $configRoot, $cacheRoot, $logsRoot | Out-Null

function Copy-PrivateFile([string]$Src, [string]$Dst) {
    $parent = Split-Path -Parent $Dst
    New-Item -ItemType Directory -Force -Path $parent | Out-Null
    $temporary = "$Dst.copying"
    Copy-Item -LiteralPath $Src -Destination $temporary -Force
    Move-Item -LiteralPath $temporary -Destination $Dst -Force
}

foreach ($name in @('bootstrap.cfg', 'engine.json', 'PaksList.lst', 'system_windows_pc.cfg', 'typeindex.json')) {
    $src = Join-Path $InstallRoot $name
    $dst = Join-Path $RuntimeRoot $name
    $destinationItem = Get-Item -LiteralPath $dst -Force -ErrorAction SilentlyContinue
    if ((Test-Path -LiteralPath $src) -and (-not $destinationItem -or $destinationItem.LinkType)) {
        Copy-PrivateFile $src $dst
    }
}

# Bin64: the executable is always an independent file. Never hardlink a file
# that the private runtime may patch or replace. Other vendor binaries are read-only.
Get-ChildItem -LiteralPath (Join-Path $InstallRoot 'Bin64') -File | ForEach-Object {
    if ($_.Name -eq 'steam_api64.dll') { return }
    if ($_.Name -like '*.eac') { return }
    if ($_.Name -eq 'NewWorld.exe') {
        $privateExe = Join-Path $rtBin $_.Name
        $sourceRecord = Join-Path $stateDir 'client-source.json'
        $sourceHash = (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
        $installedHash = if (Test-Path -LiteralPath $privateExe) {
            (Get-FileHash -LiteralPath $privateExe -Algorithm SHA256).Hash.ToLowerInvariant()
        } else { '' }
        $record = $null
        if (Test-Path -LiteralPath $sourceRecord) {
            try { $record = Get-Content -LiteralPath $sourceRecord -Raw | ConvertFrom-Json } catch { }
        }

        $previousSourceHash = if ($record.sourceSha256) { $record.sourceSha256 } else { $record.sha256 }
        $previousRuntimeHash = if ($record.runtimeSha256) { $record.runtimeSha256 } else { $previousSourceHash }
        $previousMode = $record.mode
        if (-not $previousMode -and $previousSourceHash -and $installedHash -eq $previousSourceHash) {
            $previousMode = 'synced'
        }

        $refreshManagedExe = (
            $record -and
            $previousMode -eq 'synced' -and
            $installedHash -eq $previousRuntimeHash -and
            $previousSourceHash -ne $sourceHash
        )
        if (-not (Test-Path -LiteralPath $privateExe) -or $RefreshExe -or $refreshManagedExe) {
            Copy-PrivateFile $_.FullName $privateExe
            $installedHash = $sourceHash
        }
        $mode = if ($installedHash -eq $sourceHash) { 'synced' } else { 'preserved' }
        Set-Content -LiteralPath $sourceRecord -Value (@{
            sha256 = $sourceHash
            sourceSha256 = $sourceHash
            runtimeSha256 = $installedHash
            mode = $mode
            install = $InstallRoot
        } | ConvertTo-Json -Compress) -Encoding ascii
        if ($mode -eq 'preserved') {
            Write-Warning "Private NewWorld.exe differs from Steam and was preserved. Use -RefreshExe to replace it."
        }
        return
    }
    $dst = Join-Path $rtBin $_.Name
    if (-not (Test-Path -LiteralPath $dst)) { Copy-PrivateFile $_.FullName $dst }
}
# The stub is SHARED by every instance, so it is already in place and open by a running
# client. Copying it unconditionally made a second client die with
#   Copy-Item : El proceso no puede obtener acceso al archivo '...steam_api64.dll'
#   porque esta siendo utilizado en otro proceso
# (measured 2026-10-22). Copy only when the destination is missing or differs, and treat
# 'in use' as success: a running client already has the file it needs.
$stubDst = Join-Path $rtBin 'steam_api64.dll'
$stubNeedsCopy = $true
if (Test-Path -LiteralPath $stubDst) {
    try {
        $stubNeedsCopy = (Get-FileHash -LiteralPath $stubDll -Algorithm SHA256).Hash -ne
                         (Get-FileHash -LiteralPath $stubDst -Algorithm SHA256).Hash
    } catch {
        $stubNeedsCopy = $false
    }
}
if ($stubNeedsCopy) {
    try {
        Copy-Item -LiteralPath $stubDll -Destination $stubDst -Force -ErrorAction Stop
    } catch [System.IO.IOException] {
        Write-Host '  steam_api64.dll is in use by a running client; keeping the existing copy'
    }
}
Set-Content -LiteralPath (Join-Path $rtBin 'steam_appid.txt') -Value $SteamAppId -Encoding ascii -NoNewline
Set-Content -LiteralPath (Join-Path $RuntimeRoot 'steam_appid.txt') -Value $SteamAppId -Encoding ascii -NoNewline

$exe = Join-Path $rtBin 'NewWorld.exe'
$privateLog = Join-Path $profileLocal 'AGS\New World\Game.log'
New-Item -ItemType Directory -Force -Path (Split-Path -Parent $privateLog) | Out-Null
Write-Host "AZOTH PRIVATE LAUNCH (no Steam, no EAC)"
Write-Host "  instance: $Instance"
Write-Host "  exe:     $exe"
Write-Host "  runtime: $RuntimeRoot"
Write-Host "  stub:    $rtBin\steam_api64.dll"
Write-Host "  assets:  $assetsDst  (private copy)"
Write-Host "  profile: $privateRoot\profile"
Write-Host "  config:  $configRoot"
Write-Host "  cache:   $cacheRoot"
Write-Host "  logs:    $logsRoot"
Write-Host "  log:     $privateLog"
Write-Host "  state:   $stateDir"
Write-Host "  Steam process is NOT required."
if ($Instance -gt 1) {
    Write-Host "  NOTE: Game.log is SHARED with client instance 1 - the client resolves it"
    Write-Host "        through the known-folder API and ignores these overrides. Verify this"
    Write-Host "        client in .azoth/logs/world.log (each REP event carries its peer)."
}

# Official EOS "null anticheat client" switch (Epic integration checklist):
# start the exe directly with this set so ClientSDK does not require EAC.
$env:EOS_USE_ANTICHEATCLIENTNULL = '1'
# DO NOT override the profile when this launcher runs as a DIFFERENT Windows user.
#
# The client resolves its profile through the known-folder API, so %LOCALAPPDATA% and
# %APPDATA% are the only thing that makes a second client use a second profile. When the
# launcher runs under another user's token those variables already point at that user's
# folders, and overwriting them here put the second client back on the first user's
# profile — measured 2026-10-22: the process ran as Azoth2 and still wrote the shared
# %LOCALAPPDATA%\AGS\New World\Game.log of the checkout owner.
#
# Override only when running as the SAME user who owns this checkout, which is the
# historical single-client path and must stay byte-identical.
#
# The owner is read from the checkout's ACL. The first version derived it from the
# repo's grandparent DIRECTORY NAME, which assumed the checkout sits two levels under
# the user's folder. Measured 2026-11-09: a checkout at the root of a drive (`F:\Azoth`)
# makes that grandparent the empty string, `Split-Path -Leaf ''` throws
# "Cannot bind argument to parameter 'Path' because it is an empty string", and the
# launcher dies before the game window appears - `ef.py game` reports a start and the
# client never runs. The path shape is a proxy; the ACL owner is the measured answer.
#
# The old heuristic produced the bare account name ("ivang") because it started from
# the user's FOLDER name and compared with `-$env:USERNAME`-like text. The ACL reports
# the qualified name ("IVAN\ivang"). Compare the SAME form on both sides: the owner's
# account part against the current user's account part.
$currentUser = [Security.Principal.WindowsIdentity]::GetCurrent().Name
$repoOwner = ''
try {
    # `Get-Acl`, not `DirectoryInfo.GetAccessControl()`: the launcher runs under pwsh 7
    # (`launcher_shell()`), and there the method does not exist. Measured 2026-11-09:
    # under pwsh 7.6.9 it throws "System.IO.DirectoryInfo does not contain a method named
    # 'GetAccessControl'", the catch swallowed it, and the empty owner sent every run down
    # the other-user branch - which CLEARS the profile vars and loses the private profile.
    $repoOwner = (Get-Acl -LiteralPath $repo).Owner
} catch {
    $repoOwner = ''
}
# The client's REAL log path, captured before the override below can change it.
# The client resolves its folders through the known-folder API and ignores
# $env:LOCALAPPDATA entirely (measured 2026-10-07), so this is the only path the
# -Watch login gate can read.
$realGameLog = Join-Path $env:LOCALAPPDATA 'AGS\New World\Game.log'
$currentAccount = Split-Path -Leaf $currentUser
$ownerAccount = if ($repoOwner) { Split-Path -Leaf $repoOwner } else { '' }
# The account name is what the old heuristic effectively compared, and it is the
# measured-safe condition: a checkout owned by this user keeps the historical profile
# override. No owner (ACL read failed) falls through to the conservative branch.
if ($ownerAccount -and ($currentAccount -eq $ownerAccount)) {
    $env:LOCALAPPDATA = $profileLocal
    $env:APPDATA = $profileRoaming
} else {
    # Running under another user's token: the child inherits THIS process's environment
    # block, so leaving the first user's values in place still pointed the client at the
    # wrong profile. Remove them and let the client resolve them itself through
    # SHGetFolderPathW, which answers per token and therefore gives this user its own
    # %LOCALAPPDATA%\AGS\New World.
    Remove-Item Env:LOCALAPPDATA -ErrorAction SilentlyContinue
    Remove-Item Env:APPDATA -ErrorAction SilentlyContinue
    Remove-Item Env:USERPROFILE -ErrorAction SilentlyContinue
    Remove-Item Env:HOMEDRIVE -ErrorAction SilentlyContinue
    Remove-Item Env:HOMEPATH -ErrorAction SilentlyContinue
    Write-Host "  running as ${currentUser}: clearing inherited profile vars so the client resolves its own"
}
$p = Start-Process -FilePath $exe -WorkingDirectory $rtBin -ArgumentList '+lc_listWorlds' -PassThru
$pidFile = Join-Path $stateDir 'game.pid'
Set-Content -LiteralPath $pidFile -Value $p.Id -Encoding ascii -NoNewline
Write-Host "  pid=$($p.Id)  started $(Get-Date -Format o)"
Write-Host "  Watch the project-local Game.log. Memory patches require the private no-EAC process."

if ($Watch -and $Instance -gt 1) {
    throw 'The -Watch Frida patch set selects the FIRST NewWorld.exe window, so it would patch the other client. Use the fixed-byte patches (scripts/private-run.py --instance N) instead.'
}

if ($Watch) {
    $python = Join-Path $repo '.azoth\venv\Scripts\python.exe'
    if (-not (Test-Path -LiteralPath $python)) {
        Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
        Remove-Item -LiteralPath $pidFile -Force -ErrorAction SilentlyContinue
        throw 'Project Python tools are not installed. Run `python ef.py setup` first.'
    }
    # Wait for the FRONTEND LOGIN, not for memory and not for the window.
    # docs/archive/1.400/PRIVATE-CLIENT-RUNBOOK.md § "Patch timing": the -Watch
    # set is for the WORLD phase, and applying it during load is what hangs the
    # client. Measured again 2026-11-09 on 1.460: a main window exists ~4 s into
    # load (592 MB) while D3D12 is still initialising, and every -Watch launch
    # that patched from there died at D3D12 init; attach to a client already
    # past the frontend survived every time. `OnCampfireLoginComplete` is the
    # client's own "login successful, ownership=permanent" line, i.e. the
    # earliest point the world phase can be considered to have started.
    $gameLog = $realGameLog
    Write-Host '  Waiting for OnCampfireLoginComplete, then applying Frida patches...'
    $ready = $false
    foreach ($i in 1..150) {
        Start-Sleep -Seconds 2
        try {
            $null = Get-Process -Id $p.Id -ErrorAction Stop
        } catch {
            Write-Host '  NewWorld.exe exited before patches'
            Remove-Item -LiteralPath $pidFile -Force -ErrorAction SilentlyContinue
            throw 'NewWorld.exe exited before the patch window.'
        }
        # Read the WHOLE file, not a tail. The client truncates this log at every
        # launch, so it is a few hundred kB at most, and the login line sits well
        # before the loading-screen spam that follows it (measured 2026-11-09: line
        # 373 of 547, so `-Tail 40` never sees it and the gate never fires).
        if (Test-Path -LiteralPath $gameLog) {
            if (Select-String -LiteralPath $gameLog -Pattern 'OnCampfireLoginComplete' -Quiet -ErrorAction SilentlyContinue) {
                # The login line is NOT the finish line: the ClientSDK initialises
                # in the seconds right after it, and the EOS resolver is called in
                # that window. Attaching there killed the client 3 s later, while
                # attaching 45 s or 4 min after it survived every time (measured
                # 2026-11-09). scripts/session/private-run.py waits the same way
                # (`--settle`, default 60 s).
                Write-Host "  frontend login complete after ~$($i * 2)s; settling $SettleAfterLogin s"
                Start-Sleep -Seconds $SettleAfterLogin
                if (-not (Get-Process -Id $p.Id -ErrorAction SilentlyContinue)) {
                    Write-Host '  NewWorld.exe exited during the settle window'
                    throw 'NewWorld.exe exited during the settle window.'
                }
                $ready = $true
                break
            }
        }
    }
    if (-not $ready) {
        Write-Host '  OnCampfireLoginComplete never appeared after 300s - attaching anyway'
    }
    $eac = Get-Process -Name 'EasyAntiCheat*' -ErrorAction SilentlyContinue
    $eacService = Get-CimInstance Win32_Service |
        Where-Object { $_.Name -like 'EasyAntiCheat*' -and $_.State -eq 'Running' }
    $eacModule = Get-Process -Id $p.Id -Module -ErrorAction SilentlyContinue |
        Where-Object { $_.ModuleName -like '*EasyAntiCheat*' }
    $actual = Get-CimInstance Win32_Process -Filter "ProcessId = $($p.Id)"
    if ($eac -or $eacService -or $eacModule -or -not $actual -or $actual.ExecutablePath -ne $exe) {
        Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
        Remove-Item -LiteralPath $pidFile -Force -ErrorAction SilentlyContinue
        throw 'Private process validation failed or EAC is active; the client was stopped without memory tooling.'
    }
    Write-Host '  DTLS verify bypass...'
    & $python -u (Join-Path $repo 'services\launcher\runtime-tools\frida-trust-patch.py')
    if ($LASTEXITCODE -ne 0) { Write-Host '  trust-patch FAILED' }
    Write-Host '  Force 4th spawn gate (13->14 call-site NOP)...'
    & $python -u (Join-Path $repo 'services\launcher\runtime-tools\patch-spawn-gate.py')
    if ($LASTEXITCODE -ne 0) { Write-Host '  spawn-gate-force FAILED' }
    # ClientContext gate. CORRECTED 2026-09-27: the archived notion of this
    # patch was INVERTED. LoadContextAndLevel passes the virtual predicate's
    # result ([pGame+0x28]->vtable[0x88]) to clientContext->Initialize as its
    # 7th argument, and Initialize SELF-CLEANS when that value is 0
    # (0x14171ba31 cmp byte [rsp+0x110],0 / jne skip / call 0x1416835B0 =
    # the '[ClientContext] Cleanup()' log). The predicate returns 0, so the
    # context died in the same millisecond and every state bundle was dropped
    # with 'clientContext == nullptr'. Forcing the flag to 0 (the old
    # scripts/patch-context-gate.py wrote 31 DB 90 = xor ebx, ebx) made it
    # WORSE. The correct patch sets it to 1 and NOPs the failure branch.
    # VERIFIED: the Initialize -> Cleanup pair disappears from Game.log.
    Write-Host '  ClientContext predicate flag -> ok (not cleanup)...'
    & $python -u (Join-Path $repo 'services\launcher\runtime-tools\patch-predicate-flag.py')
    if ($LASTEXITCODE -ne 0) { Write-Host '  predicate-flag FAILED' }
    # Per-state watchdog: without it the client forces connection_ingame_timeout
    # even when the world is loaded and the replay heartbeat is flowing.
    Write-Host '  InGame watchdog (no forced disconnect)...'
    & $python -u (Join-Path $repo 'services\launcher\runtime-tools\patch-timeout-watchdog.py')
    if ($LASTEXITCODE -ne 0) { Write-Host '  timeout-watchdog FAILED' }
    Write-Host '  Anticheat gate byte-patch...'
    & $python -u (Join-Path $repo 'services\launcher\runtime-tools\frida-anticheat-patch.py')
    if ($LASTEXITCODE -ne 0) { Write-Host '  anticheat-patch FAILED' }
    # The forced ladder is OPT-IN on 1.460. On 1.400 the client needed its three
    # connection getters forced to 1 to walk 11->12->13; on 1.460 it walks them by
    # itself, and forcing them tells the state machine "spawn done" before it is,
    # which kills the client during the frontend settle (measured 2026-10-22: with
    # the ladder forced the process died 34 s after launch, before any world-phase
    # patch ran; with it skipped the same configuration renders with 26 Slice lines).
    # Set AZOTH_FORCE_LADDER=1 to re-enable it for an A/B.
    if ($env:AZOTH_NATURAL_SPAWN -eq '1' -or $env:AZOTH_FORCE_LADDER -ne '1') {
        Write-Host '  Natural spawn ladder (state patches skipped; default on 1.460)'
    } else {
        Write-Host '  Force actor/spawn ladder (AZOTH_FORCE_LADDER=1)...'
        & $python -u (Join-Path $repo 'services\launcher\runtime-tools\frida-rep-force-ladder.py')
        if ($LASTEXITCODE -ne 0) { Write-Host '  ladder-force FAILED' }
    }
    Write-Host '  EOS ClientSDK stubs (window must stay open)...'
    # MUST be a detached, persistent process: the stub holds live Frida
    # NativeCallbacks, and it silently dying = @mm_csdkerr_disconnect (2)
    # 3.5s into InGame (2026-09-20: watchdog launched it via & which
    # returned immediately; stub died with the launcher window).
    $eos = Start-Process -WindowStyle Hidden -FilePath $python -ArgumentList '-u', (Join-Path $repo 'services\launcher\runtime-tools\frida-eos-stub.py') -WorkingDirectory $repo -PassThru
    Set-Content -LiteralPath (Join-Path $stateDir 'eos.pid') -Value $eos.Id -Encoding ascii -NoNewline
    Write-Host '  patches applied (persist until the game exits).'
}

try { $p.WaitForExit() } finally {
    Remove-Item -LiteralPath $pidFile -Force -ErrorAction SilentlyContinue
    $eosPidFile = Join-Path $stateDir 'eos.pid'
    if (Test-Path -LiteralPath $eosPidFile) {
        $eosPid = Get-Content -LiteralPath $eosPidFile -Raw
        if ($eosPid -match '^\d+$') {
            Stop-Process -Id ([int]$eosPid) -Force -ErrorAction SilentlyContinue
        }
        Remove-Item -LiteralPath $eosPidFile -Force -ErrorAction SilentlyContinue
    }
}
