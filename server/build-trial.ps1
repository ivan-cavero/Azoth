#requires -Version 5.1
# Only emit a report for the artifact produced by a successful Cargo invocation.
[CmdletBinding()]
param(
    [ValidatePattern('^[A-Za-z0-9_-]+$')]
    [string]$Profile = 'dev'
)
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath $PSScriptRoot
try {
    $cargo = (Get-Command cargo -CommandType Application | Select-Object -First 1).Source
    $lines = & $cargo build --locked --package everfall-worldd --bin everfall-worldd `
        --profile $Profile --message-format=json-render-diagnostics
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed with exit code $LASTEXITCODE" }

    $artifacts = @(foreach ($line in $lines) {
        if (-not $line.StartsWith('{')) { continue }
        $message = $line | ConvertFrom-Json
        if ($message.reason -eq 'compiler-artifact' -and
            $message.target.name -eq 'everfall-worldd' -and
            $message.target.kind -contains 'bin' -and $message.executable) {
            $message.executable
        }
    })
    if ($artifacts.Count -ne 1) { throw "Expected one everfall-worldd artifact, found $($artifacts.Count)" }
    $path = $artifacts[0]
    if (-not [IO.File]::Exists($path)) { throw "Missing Cargo artifact: $path" }
    $hash = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
    $revision = git rev-parse HEAD
    if ($LASTEXITCODE -ne 0) { throw 'git rev-parse failed' }
    $changes = @(git status --porcelain --untracked-files=normal)
    if ($LASTEXITCODE -ne 0) { throw 'git status failed' }

    [ordered]@{
        path = $path
        sha256 = $hash
        profile = $Profile
        revision = $revision
        local_state = if ($changes.Count) { 'dirty' } else { 'clean' }
        local_changes = $changes
    } | ConvertTo-Json
}
catch {
    [Console]::Error.WriteLine("build-trial: " + $_.Exception.Message)
    exit 1
}
finally {
    Pop-Location
}
