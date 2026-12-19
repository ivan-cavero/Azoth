#requires -Version 5.1
<#
.SYNOPSIS
  Isolated checks for build-trial.ps1: offline success and stale-exe failure.
.DESCRIPTION
  Success runs the real locked build offline in this server tree. Failure copies
  the script into a temp fixture with a stale executable and a failing cargo
  shim, then asserts the script aborts without reporting the stale artifact.
#>
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'

$serverRoot = $PSScriptRoot
$buildScript = Join-Path $serverRoot 'build-trial.ps1'
$shellPath = (Get-Process -Id $PID).Path

function Get-FileSha256 {
    param([Parameter(Mandatory)][string]$Path)
    $algorithm = [System.Security.Cryptography.SHA256]::Create()
    try {
        $stream = [System.IO.File]::Open(
            $Path,
            [System.IO.FileMode]::Open,
            [System.IO.FileAccess]::Read,
            [System.IO.FileShare]::Read)
        try {
            $digest = $algorithm.ComputeHash($stream)
        }
        finally {
            $stream.Dispose()
        }
    }
    finally {
        $algorithm.Dispose()
    }
    return ([System.BitConverter]::ToString($digest) -replace '-', '').ToLowerInvariant()
}

function Invoke-ChildScript {
    param(
        [Parameter(Mandatory)][string]$ScriptPath,
        [Parameter(Mandatory)][string]$WorkingDirectory
    )
    $startInfo = New-Object System.Diagnostics.ProcessStartInfo
    $startInfo.FileName = $shellPath
    $startInfo.Arguments = '-NoProfile -ExecutionPolicy Bypass -File "' + $ScriptPath + '"'
    $startInfo.WorkingDirectory = $WorkingDirectory
    $startInfo.UseShellExecute = $false
    $startInfo.RedirectStandardOutput = $true
    $startInfo.RedirectStandardError = $true
    $startInfo.CreateNoWindow = $true
    $process = New-Object System.Diagnostics.Process
    $process.StartInfo = $startInfo
    try {
        [void]$process.Start()
        $stdoutTask = $process.StandardOutput.ReadToEndAsync()
        $stderrTask = $process.StandardError.ReadToEndAsync()
        $process.WaitForExit()
        return [pscustomobject]@{
            ExitCode = $process.ExitCode
            StdOut = $stdoutTask.Result
            StdErr = $stderrTask.Result
        }
    }
    finally {
        $process.Dispose()
    }
}

function Assert-True {
    param([bool]$Condition, [string]$Message)
    if (-not $Condition) {
        throw ("ASSERT: " + $Message)
    }
}

$tempDir = Join-Path ([System.IO.Path]::GetTempPath()) ('everfall-build-trial-test-' + [System.Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tempDir -Force | Out-Null
$oldPath = $env:PATH
$oldOffline = $env:CARGO_NET_OFFLINE

try {
    # Success: real cargo build --locked, forced offline.
    $env:CARGO_NET_OFFLINE = 'true'
    $success = Invoke-ChildScript -ScriptPath $buildScript -WorkingDirectory $tempDir
    Assert-True ($success.ExitCode -eq 0) ("offline build failed (exit {0}): {1}" -f $success.ExitCode, $success.StdErr)
    try {
        $report = $success.StdOut | ConvertFrom-Json
    }
    catch {
        throw ("offline build stdout is not JSON: " + $success.StdOut)
    }
    Assert-True ($null -ne $report.path) 'report.path missing'
    Assert-True ($null -ne $report.sha256) 'report.sha256 missing'
    Assert-True ($null -ne $report.profile) 'report.profile missing'
    Assert-True ($null -ne $report.revision) 'report.revision missing'
    Assert-True ($null -ne $report.local_state) 'report.local_state missing'
    $expectedPath = [System.IO.Path]::GetFullPath((Join-Path $serverRoot 'target\debug\everfall-worldd.exe'))
    Assert-True ([System.IO.Path]::GetFullPath([string]$report.path) -eq $expectedPath) ("unexpected artifact path: " + $report.path)
    Assert-True (Test-Path -LiteralPath $report.path -PathType Leaf) 'artifact path is not a file'
    $actualHash = Get-FileSha256 -Path $report.path
    Assert-True ([string]$report.sha256 -eq $actualHash) ("sha256 mismatch: report={0} actual={1}" -f $report.sha256, $actualHash)
    Assert-True ([string]$report.profile -eq 'dev') ("unexpected profile: " + $report.profile)
    $gitRevision = [string](& git -C $serverRoot rev-parse HEAD)
    Assert-True ($gitRevision.Trim() -eq [string]$report.revision) ("revision mismatch: report={0} git={1}" -f $report.revision, $gitRevision.Trim())
    $statusLines = @(& git -C $serverRoot status --porcelain --untracked-files=normal)
    $expectedState = if ($statusLines.Count -eq 0) { 'clean' } else { 'dirty' }
    Assert-True ([string]$report.local_state -eq $expectedState) ("local_state mismatch: report={0} expected={1}" -f $report.local_state, $expectedState)
    $reportedChanges = @($report.local_changes | Where-Object { -not [string]::IsNullOrEmpty([string]$_) })
    Assert-True (($reportedChanges -join "`n") -eq (($statusLines | ForEach-Object { [string]$_ }) -join "`n")) 'local_changes mismatch'
    Write-Host ("PASS offline success: path={0} sha256={1} profile={2} revision={3} local_state={4}" -f $report.path, $report.sha256, $report.profile, $report.revision, $report.local_state)

    # Failure: stale executable exists but cargo build fails; must abort without reporting it.
    $fixture = Join-Path $tempDir 'stale'
    $binDir = Join-Path $fixture 'bin'
    $exeDir = Join-Path $fixture 'target\debug'
    New-Item -ItemType Directory -Path $binDir -Force | Out-Null
    New-Item -ItemType Directory -Path $exeDir -Force | Out-Null
    $fixtureScript = Join-Path $fixture 'build-trial.ps1'
    Copy-Item -LiteralPath $buildScript -Destination $fixtureScript
    $staleExe = Join-Path $exeDir 'everfall-worldd.exe'
    [System.IO.File]::WriteAllText($staleExe, 'STALE-EXE-DO-NOT-REPORT', [System.Text.Encoding]::ASCII)
    $staleHash = Get-FileSha256 -Path $staleExe
    $logPath = Join-Path $fixture 'cargo-args.txt'
    $cmdLines = @(
        '@echo off'
        ('echo %*>"' + $logPath + '"')
        'echo fake cargo build failed 1>&2'
        'exit /b 23'
    )
    [System.IO.File]::WriteAllText((Join-Path $binDir 'cargo.cmd'), ($cmdLines -join "`r`n") + "`r`n", [System.Text.Encoding]::ASCII)
    $env:PATH = $binDir + ';' + $oldPath
    $failure = Invoke-ChildScript -ScriptPath $fixtureScript -WorkingDirectory $fixture
    Assert-True ($failure.ExitCode -ne 0) 'failed build returned success'
    Assert-True ([string]::IsNullOrWhiteSpace($failure.StdOut)) ("failed build wrote stdout: " + $failure.StdOut)
    Assert-True ($failure.StdErr -match 'cargo build failed') ("stderr lacks build failure: " + $failure.StdErr)
    Assert-True ($failure.StdErr -match '23') ("stderr lacks cargo exit code: " + $failure.StdErr)
    Assert-True ($failure.StdOut -notmatch [regex]::Escape($staleHash)) 'failed build reported stale hash on stdout'
    Assert-True ($failure.StdErr -notmatch [regex]::Escape($staleHash)) 'failed build reported stale hash on stderr'
    Assert-True (Test-Path -LiteralPath $logPath -PathType Leaf) 'fake cargo was not called'
    $loggedArgs = [string](Get-Content -LiteralPath $logPath -Raw)
    Assert-True ($loggedArgs -match '(^|\s)build(\s|$)') ("cargo args missing build: " + $loggedArgs)
    Assert-True ($loggedArgs -match '--locked') ("cargo args missing --locked: " + $loggedArgs)
    Assert-True ($loggedArgs -match '--package everfall-worldd') ("cargo args missing --package everfall-worldd: " + $loggedArgs)
    Assert-True ($loggedArgs -match '--bin everfall-worldd') ("cargo args missing --bin everfall-worldd: " + $loggedArgs)
    Assert-True ($loggedArgs -match '--profile dev') ("cargo args missing --profile dev: " + $loggedArgs)
    Assert-True ($loggedArgs -match '--message-format=json-render-diagnostics') ("cargo args missing json message format: " + $loggedArgs)
    Assert-True (Test-Path -LiteralPath $staleExe -PathType Leaf) 'stale executable was removed'
    Assert-True ((Get-FileSha256 -Path $staleExe) -eq $staleHash) 'stale executable was modified'
    Write-Host ("PASS stale exe failure: exit={0} stale_sha256={1} not reported; args={2}" -f $failure.ExitCode, $staleHash, $loggedArgs.Trim())
}
finally {
    $env:PATH = $oldPath
    if ($null -eq $oldOffline) {
        Remove-Item Env:CARGO_NET_OFFLINE -ErrorAction SilentlyContinue
    }
    else {
        $env:CARGO_NET_OFFLINE = $oldOffline
    }
    if (Test-Path -LiteralPath $tempDir) {
        Remove-Item -LiteralPath $tempDir -Recurse -Force -ErrorAction SilentlyContinue
    }
}
Write-Host 'PASS build-trial tests'
exit 0
