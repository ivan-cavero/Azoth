#requires -Version 5.1
# Isolated tests for services/launcher/src/Test-NwInstall.ps1.
# Uses temporary fixtures only; never touches real installs or private runtime.

$ErrorActionPreference = 'Stop'
$scriptPath = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\src\Test-NwInstall.ps1'))
if (-not (Test-Path -LiteralPath $scriptPath -PathType Leaf)) {
    throw "Diagnostic script not found: $scriptPath"
}

$sessionRoot = Join-Path ([IO.Path]::GetTempPath()) ('nw-install-tests-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $sessionRoot -Force | Out-Null
$script:testPassed = 0
$script:testFailed = 0
$script:testFailures = New-Object 'System.Collections.Generic.List[string]'

function Write-TestFile {
    param([string]$Path, [string]$Content)
    $parent = Split-Path -Parent $Path
    if (-not (Test-Path -LiteralPath $parent)) {
        New-Item -ItemType Directory -Path $parent -Force | Out-Null
    }
    [IO.File]::WriteAllText($Path, $Content)
}

function Get-TestFileHash {
    param([string]$Path)
    $sha = [Security.Cryptography.SHA256]::Create()
    try {
        $stream = [IO.File]::Open($Path, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::ReadWrite)
        try {
            return ([BitConverter]::ToString($sha.ComputeHash($stream)) -replace '-', '').ToLowerInvariant()
        } finally {
            $stream.Dispose()
        }
    } finally {
        $sha.Dispose()
    }
}

function Set-TestFixtureAtlas {
    param(
        [pscustomobject]$Fixture,
        [string]$InstalledHash,
        [string]$RuntimeHash
    )
    if ([string]::IsNullOrWhiteSpace($InstalledHash)) { $InstalledHash = Get-TestFileHash $Fixture.InstallExe }
    if ([string]::IsNullOrWhiteSpace($RuntimeHash)) { $RuntimeHash = Get-TestFileHash $Fixture.RuntimeExe }
    $installedSize = [long](Get-Item -LiteralPath $Fixture.InstallExe -Force).Length
    $runtimeSize = [long](Get-Item -LiteralPath $Fixture.RuntimeExe -Force).Length
    $atlas = @{
        installed = @{
            sha256 = $InstalledHash
            size_bytes = $installedSize
        }
        previous = @{
            sha256 = ('0' * 64)
        }
        runtime_copy = @{
            sha256 = $RuntimeHash
            size_bytes = $runtimeSize
            derived_from = $InstalledHash
        }
    }
    $json = ConvertTo-Json -InputObject $atlas -Depth 6
    [IO.File]::WriteAllText($Fixture.Atlas, $json)
}

function New-TestFixture {
    param(
        [string]$Root,
        [string]$InstallSubPath = 'install'
    )
    $install = Join-Path $Root $InstallSubPath
    $runtime = Join-Path (Join-Path $Root 'private-client') 'runtime'
    $installBin = Join-Path $install 'Bin64'
    $runtimeBin = Join-Path $runtime 'Bin64'
    $installAssets = Join-Path $install 'assets'
    $runtimeAssets = Join-Path $runtime 'assets'

    Write-TestFile (Join-Path $installBin 'NewWorld.exe') 'installed-client-binary-v1'
    Write-TestFile (Join-Path $installBin 'vendor.dll') 'source-vendor-binary-v1'
    Write-TestFile (Join-Path $installAssets 'Game.pak') 'source-package-data'
    Write-TestFile (Join-Path (Join-Path $installAssets 'levels') 'level.pak') 'level-package-data'
    Write-TestFile (Join-Path (Join-Path $installAssets 'Config') 'default.cfg') 'config-data'

    Write-TestFile (Join-Path $runtimeBin 'NewWorld.exe') 'private-patched-binary-v1'
    Write-TestFile (Join-Path $runtimeBin 'vendor.dll') 'private-vendor-binary-v1'
    Write-TestFile (Join-Path $runtimeAssets 'Game.pak') 'source-package-data'
    Write-TestFile (Join-Path (Join-Path $runtimeAssets 'levels') 'level.pak') 'level-package-data'
    Write-TestFile (Join-Path (Join-Path $runtimeAssets 'Config') 'default.cfg') 'config-data'

    $fixture = [pscustomobject]@{
        Root = $Root
        Install = $install
        Runtime = $runtime
        Atlas = (Join-Path $Root 'atlas.json')
        InstallBin = $installBin
        RuntimeBin = $runtimeBin
        InstallExe = (Join-Path $installBin 'NewWorld.exe')
        RuntimeExe = (Join-Path $runtimeBin 'NewWorld.exe')
        InstallAssets = $installAssets
        RuntimeAssets = $runtimeAssets
    }
    Set-TestFixtureAtlas -Fixture $fixture
    $fixture | Add-Member -NotePropertyName InstalledHash -NotePropertyValue (Get-TestFileHash $fixture.InstallExe)
    $fixture | Add-Member -NotePropertyName RuntimeHash -NotePropertyValue (Get-TestFileHash $fixture.RuntimeExe)
    return $fixture
}

function New-TestHardLink {
    param([string]$Link, [string]$Target)
    if (Test-Path -LiteralPath $Link) {
        Remove-Item -LiteralPath $Link -Force
    }
    New-Item -ItemType HardLink -Path $Link -Target $Target -ErrorAction Stop | Out-Null
}

function New-TestJunction {
    param([string]$Link, [string]$Target)
    if (Test-Path -LiteralPath $Link) {
        Remove-Item -LiteralPath $Link -Force -Recurse
    }
    $parent = Split-Path -Parent $Link
    if (-not (Test-Path -LiteralPath $parent)) {
        New-Item -ItemType Directory -Path $parent -Force | Out-Null
    }
    cmd /c "mklink /J `"$Link`" `"$Target`"" | Out-Null
    if ($LASTEXITCODE -ne 0) {
        throw "Could not create test junction: $Link -> $Target"
    }
}

function Invoke-TestDiagnostic {
    param([hashtable]$Parameters)
    $output = & $scriptPath @Parameters 2>&1 | Out-String
    $code = $LASTEXITCODE
    return [pscustomobject]@{
        Code = [int]$code
        Output = [string]$output
    }
}

function Get-TestTreeSnapshot {
    param([string]$Root)
    $rootFull = [IO.Path]::GetFullPath($Root)
    $lines = @()
    $entries = @(Get-ChildItem -LiteralPath $rootFull -Recurse -Force | Sort-Object FullName)
    foreach ($entry in $entries) {
        $relative = $entry.FullName.Substring($rootFull.Length).TrimStart('\')
        if ($entry.PSIsContainer) {
            $lines += "D|$relative"
        } else {
            $lines += "F|$relative|$($entry.Length)|$(Get-TestFileHash $entry.FullName)"
        }
    }
    return ($lines -join "`n")
}

function Assert-Equal {
    param($Expected, $Actual, [string]$Message)
    if ($Expected -ne $Actual) {
        throw "$Message (expected: $Expected; actual: $Actual)"
    }
}

function Assert-Contains {
    param([string]$Text, [string]$Needle, [string]$Message)
    if ($Text.IndexOf($Needle, [StringComparison]::OrdinalIgnoreCase) -lt 0) {
        throw "$Message (missing '$Needle')"
    }
}

function Run-Test {
    param([string]$Name, [scriptblock]$Body)
    try {
        & $Body
        $script:testPassed++
        Write-Output ("PASS {0}" -f $Name)
    } catch {
        $script:testFailed++
        $message = "{0}: {1}" -f $Name, $_.Exception.Message
        [void]$script:testFailures.Add($message)
        Write-Output ("FAIL {0}" -f $message)
    }
}

function New-TestCaseRoot {
    param([string]$Name)
    $directory = Join-Path $sessionRoot $Name
    if (Test-Path -LiteralPath $directory) {
        Remove-Item -LiteralPath $directory -Recurse -Force
    }
    New-Item -ItemType Directory -Path $directory -Force | Out-Null
    return $directory
}

try {
    Run-Test 'explicit root succeeds and takes priority over ambiguous discovery' {
        $root = New-TestCaseRoot 'explicit-priority'
        $fixture = New-TestFixture (Join-Path $root 'fixture')
        $driveA = Join-Path $root 'driveA'
        $driveB = Join-Path $root 'driveB'
        New-Item -ItemType Directory -Path (Join-Path $driveA 'Games\New World') -Force | Out-Null
        New-Item -ItemType Directory -Path (Join-Path $driveB 'Games\New World') -Force | Out-Null
        $before = Get-TestTreeSnapshot $fixture.Root
        $result = Invoke-TestDiagnostic @{
            InstallRoot = $fixture.Install
            RuntimeRoot = $fixture.Runtime
            AtlasPath = $fixture.Atlas
            SearchRoots = @($driveA, $driveB)
        }
        $after = Get-TestTreeSnapshot $fixture.Root
        Assert-Equal 0 $result.Code "explicit root diagnostic should pass"
        Assert-Contains $result.Output 'OK New World install diagnostic passed' 'success output'
        Assert-Contains $result.Output $fixture.Install 'resolved source path'
        Assert-Equal $before $after 'diagnostic must be read-only'
    }

    Run-Test 'discovers Games\New World on a mounted root' {
        $root = New-TestCaseRoot 'discovery-single'
        $drive = Join-Path $root 'drive'
        $fixture = New-TestFixture -Root $root -InstallSubPath 'drive\Games\New World'
        $result = Invoke-TestDiagnostic @{
            RuntimeRoot = $fixture.Runtime
            AtlasPath = $fixture.Atlas
            SearchRoots = @($drive)
        }
        Assert-Equal 0 $result.Code "single discovered install should pass"
        Assert-Contains $result.Output 'Games\New World' 'discovered install path'
    }

    Run-Test 'fails on ambiguous discovered installs' {
        $root = New-TestCaseRoot 'discovery-ambiguous'
        $fixture = New-TestFixture (Join-Path $root 'fixture')
        $driveA = Join-Path $root 'driveA'
        $driveB = Join-Path $root 'driveB'
        New-Item -ItemType Directory -Path (Join-Path $driveA 'Games\New World') -Force | Out-Null
        New-Item -ItemType Directory -Path (Join-Path $driveB 'Games\New World') -Force | Out-Null
        $result = Invoke-TestDiagnostic @{
            RuntimeRoot = $fixture.Runtime
            AtlasPath = $fixture.Atlas
            SearchRoots = @($driveA, $driveB)
        }
        Assert-Equal 1 $result.Code "ambiguous discovery should fail"
        Assert-Contains $result.Output 'ambiguous New World install' 'ambiguity message'
        Assert-Contains $result.Output 'pass -InstallRoot' 'ambiguity guidance'
    }

    Run-Test 'fails when discovery finds no install' {
        $root = New-TestCaseRoot 'discovery-none'
        $fixture = New-TestFixture (Join-Path $root 'fixture')
        $emptyDrive = Join-Path $root 'drive'
        New-Item -ItemType Directory -Path $emptyDrive -Force | Out-Null
        $result = Invoke-TestDiagnostic @{
            RuntimeRoot = $fixture.Runtime
            AtlasPath = $fixture.Atlas
            SearchRoots = @($emptyDrive)
        }
        Assert-Equal 1 $result.Code "missing install should fail"
        Assert-Contains $result.Output 'not found under Games\New World' 'missing install message'
    }

    Run-Test 'fails when explicit InstallRoot does not exist' {
        $root = New-TestCaseRoot 'explicit-missing'
        $fixture = New-TestFixture (Join-Path $root 'fixture')
        $result = Invoke-TestDiagnostic @{
            InstallRoot = (Join-Path $root 'does-not-exist')
            RuntimeRoot = $fixture.Runtime
            AtlasPath = $fixture.Atlas
            SearchRoots = @($root)
        }
        Assert-Equal 1 $result.Code "missing explicit root should fail"
        Assert-Contains $result.Output 'InstallRoot not found' 'explicit missing message'
    }

    Run-Test 'fails when install exe does not match installed role' {
        $root = New-TestCaseRoot 'wrong-installed-hash'
        $fixture = New-TestFixture (Join-Path $root 'fixture')
        Write-TestFile $fixture.InstallExe 'tampered-install-binary'
        $result = Invoke-TestDiagnostic @{
            InstallRoot = $fixture.Install
            RuntimeRoot = $fixture.Runtime
            AtlasPath = $fixture.Atlas
        }
        Assert-Equal 1 $result.Code "wrong install hash should fail"
        Assert-Contains $result.Output 'installed role' 'install role message'
        Assert-Contains $result.Output 'SHA-256' 'hash message'
    }

    Run-Test 'fails when private exe has installed role hash instead of runtime_copy' {
        $root = New-TestCaseRoot 'wrong-runtime-hash'
        $fixture = New-TestFixture (Join-Path $root 'fixture')
        Write-TestFile $fixture.RuntimeExe 'installed-client-binary-v1'
        $result = Invoke-TestDiagnostic @{
            InstallRoot = $fixture.Install
            RuntimeRoot = $fixture.Runtime
            AtlasPath = $fixture.Atlas
        }
        Assert-Equal 1 $result.Code "wrong private role hash should fail"
        Assert-Contains $result.Output 'matches atlas installed role, not runtime_copy role' 'role mismatch message'
    }

    Run-Test 'fails when private runtime is passed as InstallRoot' {
        $root = New-TestCaseRoot 'private-as-install'
        $fixture = New-TestFixture (Join-Path $root 'fixture')
        $result = Invoke-TestDiagnostic @{
            InstallRoot = $fixture.Runtime
            RuntimeRoot = $fixture.Runtime
            AtlasPath = $fixture.Atlas
        }
        Assert-Equal 1 $result.Code "private tree as InstallRoot should fail"
        Assert-Contains $result.Output 'points to a private tree' 'private tree message'
    }

    Run-Test 'fails when private exe is hardlinked to install exe' {
        $root = New-TestCaseRoot 'hardlinked-exe'
        $fixture = New-TestFixture (Join-Path $root 'fixture')
        Remove-Item -LiteralPath $fixture.RuntimeExe -Force
        New-TestHardLink -Link $fixture.RuntimeExe -Target $fixture.InstallExe
        Set-TestFixtureAtlas -Fixture $fixture -InstalledHash $fixture.InstalledHash -RuntimeHash $fixture.InstalledHash
        $result = Invoke-TestDiagnostic @{
            InstallRoot = $fixture.Install
            RuntimeRoot = $fixture.Runtime
            AtlasPath = $fixture.Atlas
        }
        Assert-Equal 1 $result.Code "hardlinked exe should fail"
        Assert-Contains $result.Output 'not physically independent' 'physical identity message'
    }

    Run-Test 'fails when private aux binary is hardlinked to source' {
        $root = New-TestCaseRoot 'hardlinked-aux'
        $fixture = New-TestFixture (Join-Path $root 'fixture')
        Write-TestFile (Join-Path $fixture.InstallBin 'vendor.dll') 'shared-vendor-binary'
        Remove-Item -LiteralPath (Join-Path $fixture.RuntimeBin 'vendor.dll') -Force
        New-TestHardLink -Link (Join-Path $fixture.RuntimeBin 'vendor.dll') -Target (Join-Path $fixture.InstallBin 'vendor.dll')
        $result = Invoke-TestDiagnostic @{
            InstallRoot = $fixture.Install
            RuntimeRoot = $fixture.Runtime
            AtlasPath = $fixture.Atlas
        }
        Assert-Equal 1 $result.Code "hardlinked aux binary should fail"
        Assert-Contains $result.Output 'shares physical storage' 'aux physical message'
    }

    Run-Test 'fails when private assets is a junction to the original install' {
        $root = New-TestCaseRoot 'assets-junction-source'
        $fixture = New-TestFixture (Join-Path $root 'fixture')
        Remove-Item -LiteralPath $fixture.RuntimeAssets -Recurse -Force
        New-TestJunction -Link $fixture.RuntimeAssets -Target $fixture.InstallAssets
        $result = Invoke-TestDiagnostic @{
            InstallRoot = $fixture.Install
            RuntimeRoot = $fixture.Runtime
            AtlasPath = $fixture.Atlas
        }
        Assert-Equal 1 $result.Code "assets junction to source should fail"
        Assert-Contains $result.Output 'original install assets' 'link target message'
        Assert-Contains $result.Output 'independent directory' 'independence message'
    }

    Run-Test 'detects a broken private assets junction' {
        $root = New-TestCaseRoot 'assets-broken-junction'
        $fixture = New-TestFixture (Join-Path $root 'fixture')
        $missingTarget = Join-Path $root 'missing-assets-target'
        Remove-Item -LiteralPath $fixture.RuntimeAssets -Recurse -Force
        New-TestJunction -Link $fixture.RuntimeAssets -Target $missingTarget
        $result = Invoke-TestDiagnostic @{
            InstallRoot = $fixture.Install
            RuntimeRoot = $fixture.Runtime
            AtlasPath = $fixture.Atlas
        }
        Assert-Equal 1 $result.Code "broken junction should fail"
        Assert-Contains $result.Output 'private assets is a broken Junction' 'broken junction message'
        Assert-Contains $result.Output $missingTarget 'broken junction target'
    }

    Run-Test 'detects a broken nested junction and does not follow it' {
        $root = New-TestCaseRoot 'assets-nested-junction'
        $fixture = New-TestFixture (Join-Path $root 'fixture')
        $nestedLink = Join-Path (Join-Path $fixture.RuntimeAssets 'levels') 'broken-link'
        $missingTarget = Join-Path $root 'missing-nested-target'
        New-TestJunction -Link $nestedLink -Target $missingTarget
        $result = Invoke-TestDiagnostic @{
            InstallRoot = $fixture.Install
            RuntimeRoot = $fixture.Runtime
            AtlasPath = $fixture.Atlas
        }
        Assert-Equal 1 $result.Code "nested broken junction should fail"
        Assert-Contains $result.Output 'private assets contains a broken Junction' 'nested broken junction message'
    }

    Run-Test 'fails when a private asset package is missing' {
        $root = New-TestCaseRoot 'assets-missing-file'
        $fixture = New-TestFixture (Join-Path $root 'fixture')
        Remove-Item -LiteralPath (Join-Path (Join-Path $fixture.RuntimeAssets 'levels') 'level.pak') -Force
        $result = Invoke-TestDiagnostic @{
            InstallRoot = $fixture.Install
            RuntimeRoot = $fixture.Runtime
            AtlasPath = $fixture.Atlas
        }
        Assert-Equal 1 $result.Code "missing asset should fail"
        Assert-Contains $result.Output 'missing source file' 'missing asset message'
        Assert-Contains $result.Output 'level.pak' 'missing asset name'
    }

    Run-Test 'fails when a private asset is hardlinked to source' {
        $root = New-TestCaseRoot 'assets-hardlink'
        $fixture = New-TestFixture (Join-Path $root 'fixture')
        Remove-Item -LiteralPath (Join-Path $fixture.RuntimeAssets 'Game.pak') -Force
        New-TestHardLink -Link (Join-Path $fixture.RuntimeAssets 'Game.pak') -Target (Join-Path $fixture.InstallAssets 'Game.pak')
        $result = Invoke-TestDiagnostic @{
            InstallRoot = $fixture.Install
            RuntimeRoot = $fixture.Runtime
            AtlasPath = $fixture.Atlas
        }
        Assert-Equal 1 $result.Code "hardlinked asset should fail"
        Assert-Contains $result.Output 'shares physical storage' 'asset physical message'
        Assert-Contains $result.Output 'not independent' 'asset independence message'
    }
} finally {
    if (Test-Path -LiteralPath $sessionRoot) {
        cmd /c "rmdir /s /q `"$sessionRoot`"" | Out-Null
    }
    if (Test-Path -LiteralPath $sessionRoot) {
        Remove-Item -LiteralPath $sessionRoot -Recurse -Force -ErrorAction SilentlyContinue
    }
}

Write-Output ("Tests passed: {0}; failed: {1}" -f $script:testPassed, $script:testFailed)
foreach ($failure in $script:testFailures) {
    Write-Output ("FAILED {0}" -f $failure)
}
if ($script:testFailed -gt 0) { exit 1 }
exit 0
