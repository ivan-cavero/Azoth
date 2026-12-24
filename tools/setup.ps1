#requires -Version 7
<#
.SYNOPSIS
Installs the tools pinned in toolchain.lock.json, after checking their SHA-256.

.EXAMPLE
tools\setup.ps1             # Caddy
tools\setup.ps1 -Re         # also Ghidra, its JDK and Zword
tools\setup.ps1 -Re -Register   # also adds Zword and its skill to OpenCode
tools\setup.ps1 -Update     # first moves the pins to the latest official releases
#>
param([switch]$Re, [switch]$Register, [switch]$Update)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue' # the progress bar slows large downloads

$root = Split-Path -Parent $PSScriptRoot
$tools = Join-Path $root '.azoth/tools'
$lockFile = Join-Path $root 'toolchain.lock.json'

function Get-GitHubPin([string]$repository, [string]$pattern) {
    $release = Invoke-RestMethod "https://api.github.com/repos/$repository/releases/latest"
    $asset = @($release.assets | Where-Object name -Match "^$pattern$")[0]
    if (-not $asset) { throw "No release asset matches $pattern in $repository" }
    if ($asset.digest -notlike 'sha256:*') { throw "GitHub gives no SHA-256 for $($asset.name)" }
    [ordered]@{
        version = $release.tag_name
        url     = $asset.browser_download_url
        sha256  = $asset.digest.Substring(7)
    }
}

function Get-JdkPin {
    $url = 'https://api.adoptium.net/v3/assets/latest/25/hotspot?architecture=x64&image_type=jdk&os=windows'
    $package = @(Invoke-RestMethod $url)[0].binary.package
    [ordered]@{
        version = $package.name -replace '^OpenJDK25U-jdk_x64_windows_hotspot_|\.zip$' -replace '_', '+'
        url     = $package.link
        sha256  = $package.checksum
    }
}

function Test-Hash([string]$path, [string]$expected) {
    (Test-Path -LiteralPath $path) -and (Get-FileHash -LiteralPath $path).Hash -eq $expected
}

# Unpacks a pinned archive into .azoth/tools/<name>/<version> and returns that folder.
function Install-Tool([string]$name, [string]$program) {
    $pin = $lock.tools.$name
    $folder = Join-Path $tools "$name/$($pin.version)"
    $marker = Join-Path $folder '.azoth-complete.json'
    if ((Test-Path -LiteralPath $marker) -and
        (Get-Content -Raw -LiteralPath $marker | ConvertFrom-Json).sha256 -eq $pin.sha256) {
        Write-Host "$name $($pin.version): already installed"
        return $folder
    }
    $downloads = Join-Path $root '.azoth/downloads'
    $archive = Join-Path $downloads "$name-$($pin.version).zip"
    if (-not (Test-Hash $archive $pin.sha256)) {
        Write-Host "$name $($pin.version): downloading"
        New-Item -ItemType Directory -Force $downloads | Out-Null
        Invoke-WebRequest $pin.url -OutFile "$archive.part"
        if (-not (Test-Hash "$archive.part" $pin.sha256)) {
            Remove-Item -LiteralPath "$archive.part"
            throw "SHA-256 mismatch for $name. Nothing was installed"
        }
        Move-Item -Force -LiteralPath "$archive.part" $archive
    }
    # .NET refuses entries that would land outside the folder.
    [IO.Compression.ZipFile]::ExtractToDirectory($archive, $folder, $true)
    if (-not (Get-ChildItem -LiteralPath $folder -Recurse -Filter $program)) {
        throw "The $name archive has no $program"
    }
    $pin | ConvertTo-Json | Set-Content -LiteralPath $marker
    Write-Host "$name $($pin.version): installed"
    $folder
}

function Register-Zword([string]$folder) {
    if ((opencode mcp list 2>&1 | Out-String) -match 'zword') {
        Write-Host 'OpenCode already has zword; its entry was left as it is'
    } else {
        $data = Join-Path $env:LOCALAPPDATA 'zword'
        opencode mcp add zword --global -- (Join-Path $folder 'zword-mcp.exe') `
            --store (Join-Path $data 'store') --import-root (Join-Path $data 'samples') `
            --tools compact --allow-path-open --call-budget-ms 30000
        if ($LASTEXITCODE) { throw 'OpenCode did not accept the zword server' }
    }
    $config = $env:OPENCODE_CONFIG_DIR ? $env:OPENCODE_CONFIG_DIR : (Join-Path $HOME '.config/opencode')
    $skill = Join-Path $config 'skills/zword'
    New-Item -ItemType Directory -Force $skill | Out-Null
    Copy-Item -Recurse -Force (Join-Path $folder 'skills/zword/*') $skill
    # An agent that is already there may have been changed for this PC.
    $agents = Join-Path $config 'agents'
    New-Item -ItemType Directory -Force $agents | Out-Null
    Get-ChildItem (Join-Path $root 'docs/agents/*.md') |
        Where-Object { -not (Test-Path (Join-Path $agents $_.Name)) } | Copy-Item -Destination $agents
}

$lock = Get-Content -Raw -LiteralPath $lockFile | ConvertFrom-Json
if ($Update) {
    $lock.tools.ghidra = Get-GitHubPin 'NationalSecurityAgency/ghidra' 'ghidra_[0-9.]+_PUBLIC_[0-9]+\.zip'
    $lock.tools.jdk = Get-JdkPin
    $lock.tools.caddy = Get-GitHubPin 'caddyserver/caddy' 'caddy_[0-9.]+_windows_amd64\.zip'
    # Folder names use the bare version: 12.2, not Ghidra_12.2_build.
    $lock.tools.ghidra.version = $lock.tools.ghidra.version -replace '^Ghidra_|_build$'
    $lock.tools.caddy.version = $lock.tools.caddy.version.TrimStart('v')
    $lock.tools.zword = Get-GitHubPin 'sai2fast/zword' 'zword-v[0-9.]+-x86_64-pc-windows-msvc\.zip'
    $lock.updated = Get-Date -Format 'yyyy-MM-dd'
    $lock | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath $lockFile
}

$caddy = Join-Path (Install-Tool 'caddy' 'caddy.exe') 'caddy.exe'
$served = Join-Path $root 'deploy/bin/caddy.exe'
if (-not (Test-Hash $served (Get-FileHash -LiteralPath $caddy).Hash)) {
    New-Item -ItemType Directory -Force (Split-Path $served) | Out-Null
    Copy-Item -Force -LiteralPath $caddy $served
}
if ($Re) {
    $null = Install-Tool 'ghidra' 'analyzeHeadless.bat'
    $null = Install-Tool 'jdk' 'javac.exe'
}
if ($Re -or $Register) {
    $zword = Install-Tool 'zword' 'zword-mcp.exe'
    if ($Register) { Register-Zword $zword }
}
