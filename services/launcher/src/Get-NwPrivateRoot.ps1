# The one place PowerShell resolves the private client's folder (Python: lab/paths.py).
# AZOTH_PRIVATE_ROOT, then .azoth/private-install.json; $null when neither is set.
$script:NwPrivateRootHelp = 'the private client''s location is not set: write {"root": "<folder>", "source": "<Steam New World folder>"} to .azoth/private-install.json, or set AZOTH_PRIVATE_ROOT'

function Get-NwPrivateRoot {
    $repo = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..\..'))
    $root = $env:AZOTH_PRIVATE_ROOT
    if ([string]::IsNullOrWhiteSpace($root)) {
        $pointer = Join-Path $repo '.azoth\private-install.json'
        if (Test-Path -LiteralPath $pointer) {
            try { $root = [string](Get-Content -LiteralPath $pointer -Raw | ConvertFrom-Json).root }
            catch { $root = $null }
        }
    }
    if ([string]::IsNullOrWhiteSpace($root)) { return $null }
    if ([IO.Path]::IsPathRooted($root)) { return $root }
    return Join-Path $repo $root
}
