# Writes .azoth/items/client-numbers.json: the item and perk lists of the running private client.
# Read only. The player must be in the world. Then run `everfall-pak equipment --no-icons`.
param([Parameter(Mandatory)][int]$Id, [string]$Out)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path "$PSScriptRoot/../..").Path
if (-not $Out) { $Out = "$root/.azoth/items/client-numbers.json" }

# The two addresses belong to this build. For another one, see
# research/findings/2026-12-24-item-and-perk-numbers.md.
$build = '97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c'
$itemManager = 0x14a328be8
$perkList = 0x14a3a7930

if (Get-Process *EasyAntiCheat* -ErrorAction SilentlyContinue) { throw 'Easy Anti-Cheat is running' }
$process = Get-Process -Id $Id
$private = (Get-Content -Raw "$root/.azoth/private-install.json" | ConvertFrom-Json).root
if (-not $process.Path.StartsWith("$private\", 'OrdinalIgnoreCase')) { throw "Not the private client: $($process.Path)" }
$hash = (Get-FileHash -LiteralPath $process.Path).Hash.ToLower()
if ($hash -ne $build) { throw "Another build: $hash" }

Add-Type -Namespace Everfall -Name Memory -MemberDefinition @'
[DllImport("kernel32.dll", SetLastError = true)] public static extern IntPtr OpenProcess(uint access, bool inherit, int id);
[DllImport("kernel32.dll", SetLastError = true)] public static extern bool ReadProcessMemory(IntPtr process, IntPtr address, byte[] buffer, IntPtr size, out IntPtr read);
[DllImport("kernel32.dll")] public static extern bool CloseHandle(IntPtr handle);
'@
$queryAndRead = 0x0410
$handle = [Everfall.Memory]::OpenProcess($queryAndRead, $false, $Id)
if ($handle -eq [IntPtr]::Zero) { throw 'Cannot open the client' }
$moved = $process.MainModule.BaseAddress.ToInt64() - 0x140000000

function Read-Bytes([long]$address, [int]$count) {
    $bytes = New-Object byte[] $count
    $read = [IntPtr]::Zero
    if (-not [Everfall.Memory]::ReadProcessMemory($handle, [IntPtr]$address, $bytes, [IntPtr]$count, [ref]$read)) {
        throw ('Cannot read {0:x}' -f $address)
    }
    , $bytes
}
function Read-Pointer([long]$address) { [BitConverter]::ToInt64((Read-Bytes $address 8), 0) }
function Read-Keys([long]$list) {
    $start = Read-Pointer ($list + 8)
    $count = ((Read-Pointer ($list + 16)) - $start) / 4
    if ($count -lt 1 -or $count -gt 200000) { throw "A list of $count keys: is the player in the world?" }
    $keys = New-Object uint32[] $count
    [Buffer]::BlockCopy((Read-Bytes $start ($count * 4)), 0, $keys, 0, $count * 4)
    , $keys
}

try {
    $items = Read-Keys ((Read-Pointer (Read-Pointer ($itemManager + $moved))) + 0x3c0)
    $perks = Read-Keys (Read-Pointer (Read-Pointer ($perkList + $moved)))
} finally { [void][Everfall.Memory]::CloseHandle($handle) }
New-Item -ItemType Directory -Force (Split-Path $Out) | Out-Null
[ordered]@{
    build = $build
    read  = Get-Date -Format 'yyyy-MM-dd'
    key   = 'CRC32 of the id in lower case; the place in the list is the number, 0 is none'
    items = $items
    perks = $perks
} | ConvertTo-Json -Compress | Set-Content -LiteralPath $Out
"$($items.Count) items and $($perks.Count) perks in $Out"
