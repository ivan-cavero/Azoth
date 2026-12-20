#requires -Version 5.1
<#
.SYNOPSIS
Read-only diagnostic for a New World install and the private Everfall runtime.

.DESCRIPTION
Resolves the install source (explicit -InstallRoot first, otherwise
Games\New World on mounted drives), verifies the executable hashes by role
from research/atlas/builds.json, and checks that the private assets and
auxiliary binaries are physically independent copies. Links are inspected
but never followed. Nothing is written, linked, copied, or launched.

.EXAMPLE
powershell.exe -NoProfile -File .\services\launcher\src\Test-NwInstall.ps1

.EXAMPLE
powershell.exe -NoProfile -File .\services\launcher\src\Test-NwInstall.ps1 -InstallRoot "D:\Games\New World"
#>
[CmdletBinding()]
param(
    [string]$InstallRoot,
    [string]$RuntimeRoot,
    [string]$AtlasPath,
    # Optional discovery roots. Each entry is treated like a drive root and
    # searched for Games\New World; normally omitted to use mounted drives.
    [string[]]$SearchRoots
)

$ErrorActionPreference = 'Stop'

$script:issues = New-Object 'System.Collections.Generic.List[string]'
$script:passes = New-Object 'System.Collections.Generic.List[string]'
$script:resolvedInstallRoot = ''

function Add-DiagnosticIssue {
    param([string]$Message)
    [void]$script:issues.Add($Message)
}

function Add-DiagnosticPass {
    param([string]$Message)
    [void]$script:passes.Add($Message)
}

function Get-NwNormalizedPath {
    param([string]$Path)
    if ([string]::IsNullOrWhiteSpace($Path)) { return '' }
    try {
        $full = [IO.Path]::GetFullPath($Path)
        $root = [IO.Path]::GetPathRoot($full)
        if ($full.Length -gt $root.Length -and $full.EndsWith('\')) {
            $full = $full.Substring(0, $full.Length - 1)
        }
        return $full
    } catch {
        return $Path
    }
}

function Test-NwPathUnder {
    param([string]$Path, [string]$Root)
    if ([string]::IsNullOrWhiteSpace($Path) -or [string]::IsNullOrWhiteSpace($Root)) { return $false }
    $candidate = Get-NwNormalizedPath $Path
    $base = Get-NwNormalizedPath $Root
    if ($candidate.Equals($base, [StringComparison]::OrdinalIgnoreCase)) { return $true }
    $prefix = $base.TrimEnd('\') + '\'
    return $candidate.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)
}

function Get-NwEntryInfo {
    param([string]$Path)
    $item = $null
    try {
        $item = Get-Item -LiteralPath $Path -Force -ErrorAction Stop
    } catch {
        $item = $null
    }
    if ($null -eq $item) {
        return @{
            Exists = $false
            IsDirectory = $false
            IsReparse = $false
            LinkType = ''
            Target = ''
            TargetExists = $false
        }
    }

    $attributes = [IO.FileAttributes]$item.Attributes
    $isDirectory = (($attributes -band [IO.FileAttributes]::Directory) -ne 0)
    $isReparse = (($attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0)
    $linkType = ''
    $target = ''
    $targetExists = $false

    if ($isReparse) {
        try { $linkType = [string]$item.LinkType } catch { $linkType = '' }
        if ([string]::IsNullOrWhiteSpace($linkType)) { $linkType = 'reparse point' }

        $rawTarget = $null
        if ($item.PSObject.Properties -and $item.PSObject.Properties['Target']) {
            $targetValues = @($item.Target)
            if ($targetValues.Count -gt 0 -and $null -ne $targetValues[0]) {
                $rawTarget = [string]$targetValues[0]
            }
        }
        if ($rawTarget) {
            if ($rawTarget.StartsWith('\??\')) { $rawTarget = $rawTarget.Substring(4) }
            if ($rawTarget.StartsWith('\\?\')) { $rawTarget = $rawTarget.Substring(4) }
            if (-not [IO.Path]::IsPathRooted($rawTarget)) {
                $rawTarget = Join-Path (Split-Path -Parent $Path) $rawTarget
            }
            try { $target = [IO.Path]::GetFullPath($rawTarget) } catch { $target = $rawTarget }
            $targetItem = Get-Item -LiteralPath $target -Force -ErrorAction SilentlyContinue
            $targetExists = ($null -ne $targetItem)
        }
    }

    return @{
        Exists = $true
        IsDirectory = $isDirectory
        IsReparse = $isReparse
        LinkType = $linkType
        Target = $target
        TargetExists = $targetExists
    }
}

if (-not ('EverfallNwInstallPhysical' -as [type])) {
    $nativeSource = @'
using System;
using System.Runtime.InteropServices;
using Microsoft.Win32.SafeHandles;

public static class EverfallNwInstallPhysical
{
    [StructLayout(LayoutKind.Sequential)]
    private struct NativeFileTime
    {
        public uint Low;
        public uint High;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct ByHandleFileInformation
    {
        public uint FileAttributes;
        public NativeFileTime CreationTime;
        public NativeFileTime LastAccessTime;
        public NativeFileTime LastWriteTime;
        public uint VolumeSerialNumber;
        public uint FileSizeHigh;
        public uint FileSizeLow;
        public uint NumberOfLinks;
        public uint FileIndexHigh;
        public uint FileIndexLow;
    }

    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    private static extern SafeFileHandle CreateFileW(
        string fileName,
        uint desiredAccess,
        uint shareMode,
        IntPtr securityAttributes,
        uint creationDisposition,
        uint flagsAndAttributes,
        IntPtr templateFile);

    [DllImport("kernel32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool GetFileInformationByHandle(
        SafeFileHandle fileHandle,
        out ByHandleFileInformation fileInformation);

    public static string GetIdentity(string path)
    {
        using (SafeFileHandle handle = CreateFileW(path, 0, 7, IntPtr.Zero, 3, 0x02000000, IntPtr.Zero))
        {
            if (handle.IsInvalid)
            {
                return null;
            }
            ByHandleFileInformation information;
            if (!GetFileInformationByHandle(handle, out information))
            {
                return null;
            }
            return information.VolumeSerialNumber.ToString("x8") + ":" +
                   information.FileIndexHigh.ToString("x8") +
                   information.FileIndexLow.ToString("x8");
        }
    }
}
'@
    Add-Type -TypeDefinition $nativeSource -Language CSharp -ErrorAction Stop
}

function Get-NwPhysicalId {
    param([string]$Path)
    try {
        return [EverfallNwInstallPhysical]::GetIdentity($Path)
    } catch {
        return $null
    }
}

function Get-NwFileSha256 {
    param([string]$Path)
    $sha = [Security.Cryptography.SHA256]::Create()
    try {
        $stream = [IO.File]::Open(
            $Path,
            [IO.FileMode]::Open,
            [IO.FileAccess]::Read,
            ([IO.FileShare]::ReadWrite -bor [IO.FileShare]::Delete))
        try {
            $bytes = $sha.ComputeHash($stream)
            return ([BitConverter]::ToString($bytes) -replace '-', '').ToLowerInvariant()
        } finally {
            $stream.Dispose()
        }
    } catch {
        return $null
    } finally {
        $sha.Dispose()
    }
}

function Describe-NwLink {
    param([hashtable]$Info)
    $targetText = if ($Info.Target) { $Info.Target } else { '<unknown target>' }
    if (-not $Info.TargetExists) {
        return "broken $($Info.LinkType) -> $targetText"
    }
    return "$($Info.LinkType) -> $targetText"
}

function Get-NwTreeEntries {
    param([string]$Root, [string]$Label)
    $files = @{}
    $stack = New-Object System.Collections.Stack
    $stack.Push($Root)

    while ($stack.Count -gt 0) {
        $directory = [string]$stack.Pop()
        $children = $null
        try {
            $children = [IO.Directory]::GetFileSystemEntries($directory)
        } catch {
            Add-DiagnosticIssue ("could not read {0} directory {1}: {2}" -f $Label, $directory, $_.Exception.Message)
            continue
        }

        foreach ($child in $children) {
            $relative = $child.Substring($Root.Length).TrimStart('\')
            $attributes = $null
            try {
                $attributes = [IO.File]::GetAttributes($child)
            } catch {
                Add-DiagnosticIssue ("could not inspect {0} entry {1}: {2}" -f $Label, $relative, $_.Exception.Message)
                continue
            }

            if (($attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
                $linkInfo = Get-NwEntryInfo $child
                Add-DiagnosticIssue ("{0} contains a {1}: {2}" -f $Label, (Describe-NwLink $linkInfo), $relative)
                continue
            }

            if (($attributes -band [IO.FileAttributes]::Directory) -ne 0) {
                $stack.Push($child)
                continue
            }

            $length = $null
            try {
                $length = [long](Get-Item -LiteralPath $child -Force -ErrorAction Stop).Length
            } catch {
                Add-DiagnosticIssue ("could not read {0} file metadata {1}: {2}" -f $Label, $relative, $_.Exception.Message)
                continue
            }
            $files[$relative] = @{ Path = $child; Length = $length }
        }
    }

    return @{ Files = $files }
}

function Get-NwRoleFileCheck {
    param(
        [string]$RoleName,
        [string]$Label,
        [string]$Path,
        [hashtable]$Roles
    )

    $entry = Get-NwEntryInfo $Path
    if (-not $entry.Exists) {
        Add-DiagnosticIssue ("{0} missing: {1}" -f $Label, $Path)
        return $null
    }
    if ($entry.IsDirectory) {
        Add-DiagnosticIssue ("{0} is a directory, not a file: {1}" -f $Label, $Path)
        return $null
    }
    if ($entry.IsReparse) {
        if (-not $entry.TargetExists) {
            Add-DiagnosticIssue ("{0} is a broken {1} -> {2}: {3}" -f $Label, $entry.LinkType, $entry.Target, $Path)
        } else {
            Add-DiagnosticIssue ("{0} is a {1} -> {2}; refusing to follow link: {3}" -f $Label, $entry.LinkType, $entry.Target, $Path)
        }
        return $null
    }

    $length = [long](Get-Item -LiteralPath $Path -Force -ErrorAction Stop).Length
    $hash = Get-NwFileSha256 $Path
    if (-not $hash) {
        Add-DiagnosticIssue ("could not read {0} SHA-256: {1}" -f $Label, $Path)
        return $null
    }

    $expected = $Roles[$RoleName]
    $isOk = $true
    if ($null -ne $expected.SizeBytes -and $length -ne $expected.SizeBytes) {
        Add-DiagnosticIssue ("{0} size does not match atlas {1} role: expected {2}, got {3}" -f $Label, $RoleName, $expected.SizeBytes, $length)
        $isOk = $false
    }
    if ($hash -ne $expected.Sha256) {
        $otherRole = if ($RoleName -eq 'installed') { 'runtime_copy' } else { 'installed' }
        if ($Roles.ContainsKey($otherRole) -and $hash -eq $Roles[$otherRole].Sha256) {
            Add-DiagnosticIssue ("{0} SHA-256 matches atlas {1} role, not {2} role: expected {3}, got {4}: {5}" -f $Label, $otherRole, $RoleName, $expected.Sha256, $hash, $Path)
        } else {
            Add-DiagnosticIssue ("{0} SHA-256 does not match atlas {1} role: expected {2}, got {3}: {4}" -f $Label, $RoleName, $expected.Sha256, $hash, $Path)
        }
        $isOk = $false
    }

    if ($isOk) {
        Add-DiagnosticPass ("{0} SHA-256 matches atlas {1} role" -f $Label, $RoleName)
    }
    return @{ Path = $Path; Hash = $hash; Length = $length }
}

function Invoke-NwInstallDiagnostic {
    $repoRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..\..'))
    if ([string]::IsNullOrWhiteSpace($AtlasPath)) {
        $AtlasPath = Join-Path (Join-Path $repoRoot 'research') 'atlas\builds.json'
    }
    $AtlasPath = Get-NwNormalizedPath $AtlasPath


    # Atlas roles: installed exe and runtime_copy exe.
    $atlasEntry = Get-NwEntryInfo $AtlasPath
    if (-not $atlasEntry.Exists -or $atlasEntry.IsDirectory) {
        Add-DiagnosticIssue ("atlas file not found: {0}" -f $AtlasPath)
        return
    }
    try {
        $atlasText = [IO.File]::ReadAllText($AtlasPath, [Text.Encoding]::UTF8)
        $atlas = ConvertFrom-Json -InputObject $atlasText
    } catch {
        Add-DiagnosticIssue ("atlas could not be parsed: {0}: {1}" -f $AtlasPath, $_.Exception.Message)
        return
    }

    $roles = @{}
    foreach ($roleName in @('installed', 'runtime_copy')) {
        $node = $null
        if ($atlas.PSObject.Properties[$roleName]) {
            $node = $atlas.PSObject.Properties[$roleName].Value
        }
        if ($null -eq $node) {
            Add-DiagnosticIssue ("atlas is missing role '{0}'" -f $roleName)
            continue
        }
        $sha = $null
        if ($node.PSObject.Properties['sha256']) { $sha = [string]$node.sha256 }
        if ([string]::IsNullOrWhiteSpace($sha) -or $sha -notmatch '^[0-9a-fA-F]{64}$') {
            Add-DiagnosticIssue ("atlas role '{0}' has no valid full SHA-256" -f $roleName)
            continue
        }
        $sha = $sha.ToLowerInvariant()
        $sizeBytes = $null
        if ($node.PSObject.Properties['size_bytes'] -and $null -ne $node.size_bytes) {
            try { $sizeBytes = [long]$node.size_bytes } catch {
                Add-DiagnosticIssue ("atlas role '{0}' has an invalid size_bytes" -f $roleName)
            }
        }
        $roles[$roleName] = @{ Sha256 = $sha; SizeBytes = $sizeBytes }
    }
    if ($roles.Count -lt 2) { return }

    $runtimeNode = $atlas.PSObject.Properties['runtime_copy'].Value
    if ($runtimeNode.PSObject.Properties['derived_from'] -and $runtimeNode.derived_from) {
        $derivedFrom = ([string]$runtimeNode.derived_from).ToLowerInvariant()
        if ($derivedFrom -ne $roles['installed'].Sha256) {
            Add-DiagnosticIssue ("atlas runtime_copy.derived_from does not match installed.sha256")
        }
    }

    # Resolve the install source: explicit path first, then discovery.
    $hasExplicitRoot = -not [string]::IsNullOrWhiteSpace($InstallRoot)
    if ($hasExplicitRoot) {
        $sourceRoot = Get-NwNormalizedPath $InstallRoot
    } else {
        $discoveryRoots = New-Object 'System.Collections.Generic.List[string]'
        $seenRoots = @{}
        if ($SearchRoots -and $SearchRoots.Count -gt 0) {
            foreach ($candidateRoot in $SearchRoots) {
                if ([string]::IsNullOrWhiteSpace($candidateRoot)) { continue }
                $normalizedRoot = Get-NwNormalizedPath $candidateRoot
                $rootKey = $normalizedRoot.ToLowerInvariant()
                if (-not $seenRoots.ContainsKey($rootKey)) {
                    $seenRoots[$rootKey] = $true
                    $discoveryRoots.Add($normalizedRoot)
                }
            }
        } else {
            $drives = @(Get-PSDrive -PSProvider FileSystem -ErrorAction SilentlyContinue)
            foreach ($drive in $drives) {
                if ([string]::IsNullOrWhiteSpace([string]$drive.Root)) { continue }
                $normalizedRoot = Get-NwNormalizedPath ([string]$drive.Root)
                $rootKey = $normalizedRoot.ToLowerInvariant()
                if (-not $seenRoots.ContainsKey($rootKey)) {
                    $seenRoots[$rootKey] = $true
                    $discoveryRoots.Add($normalizedRoot)
                }
            }
        }

        $candidates = New-Object 'System.Collections.Generic.List[string]'
        foreach ($searchRoot in $discoveryRoots) {
            $candidate = Get-NwNormalizedPath (Join-Path $searchRoot 'Games\New World')
            $candidateInfo = Get-NwEntryInfo $candidate
            if ($candidateInfo.Exists) {
                $candidates.Add($candidate)
            }
        }

        if ($candidates.Count -eq 0) {
            Add-DiagnosticIssue ("New World install not found under Games\New World on any mounted drive; pass -InstallRoot")
            return
        }
        if ($candidates.Count -gt 1) {
            Add-DiagnosticIssue ("ambiguous New World install: found {0} candidates: {1}; pass -InstallRoot to choose one" -f $candidates.Count, ($candidates -join '; '))
            return
        }
        $sourceRoot = $candidates[0]
    }
    $script:resolvedInstallRoot = $sourceRoot

    $sourceEntry = Get-NwEntryInfo $sourceRoot
    if (-not $sourceEntry.Exists) {
        Add-DiagnosticIssue ("InstallRoot not found: {0}" -f $sourceRoot)
        return
    }
    if (-not $sourceEntry.IsDirectory) {
        Add-DiagnosticIssue ("InstallRoot is not a directory: {0}" -f $sourceRoot)
        return
    }
    if ($sourceEntry.IsReparse) {
        Add-DiagnosticIssue ("InstallRoot is a {0}; refusing to follow link: {1}" -f (Describe-NwLink $sourceEntry), $sourceRoot)
        return
    }

    $repoPrivate = Join-Path $repoRoot 'private-client'
    if ((Test-NwPathUnder $sourceRoot $RuntimeRoot) -or
        (Test-NwPathUnder $sourceRoot $repoPrivate) -or
        ($sourceRoot -match '(?i)\\private-client\\runtime(\\|$)')) {
        Add-DiagnosticIssue ("InstallRoot points to a private tree, not the original install: {0}" -f $sourceRoot)
        return
    }
    if ((Test-NwPathUnder $RuntimeRoot $sourceRoot) -or
        (Test-NwPathUnder $sourceRoot $RuntimeRoot)) {
        Add-DiagnosticIssue ("private runtime and install source overlap: runtime {0}, install {1}" -f $RuntimeRoot, $sourceRoot)
        return
    }

    $sourceExe = Join-Path (Join-Path $sourceRoot 'Bin64') 'NewWorld.exe'
    $sourceExeResult = Get-NwRoleFileCheck -RoleName 'installed' -Label 'install NewWorld.exe' -Path $sourceExe -Roles $roles

    $sourceBinDirectory = Join-Path $sourceRoot 'Bin64'
    $sourceBinEntry = Get-NwEntryInfo $sourceBinDirectory
    $sourceBinTree = $null
    if (-not $sourceBinEntry.Exists -or -not $sourceBinEntry.IsDirectory -or $sourceBinEntry.IsReparse) {
        if (-not $sourceBinEntry.Exists) {
            Add-DiagnosticIssue ("install Bin64 directory missing: {0}" -f $sourceBinDirectory)
        } elseif ($sourceBinEntry.IsReparse) {
            Add-DiagnosticIssue ("install Bin64 is a {0}; refusing to follow link: {1}" -f (Describe-NwLink $sourceBinEntry), $sourceBinDirectory)
        } else {
            Add-DiagnosticIssue ("install Bin64 is not a directory: {0}" -f $sourceBinDirectory)
        }
    } else {
        $sourceBinTree = Get-NwTreeEntries -Root $sourceBinDirectory -Label 'source Bin64'
    }

    $sourceAssets = Join-Path $sourceRoot 'assets'
    $sourceAssetsEntry = Get-NwEntryInfo $sourceAssets
    $sourceAssetsReady = $false
    $sourceAssetsTree = $null
    $privateAssetsTree = $null
    if (-not $sourceAssetsEntry.Exists) {
        Add-DiagnosticIssue ("install assets directory missing: {0}" -f $sourceAssets)
    } elseif (-not $sourceAssetsEntry.IsDirectory) {
        Add-DiagnosticIssue ("install assets is not a directory: {0}" -f $sourceAssets)
    } elseif ($sourceAssetsEntry.IsReparse) {
        Add-DiagnosticIssue ("install assets is a {0}; refusing to follow link: {1}" -f (Describe-NwLink $sourceAssetsEntry), $sourceAssets)
    } else {
        $sourceAssetsReady = $true
    }

    # Private runtime root.
    $runtimeEntry = Get-NwEntryInfo $RuntimeRoot
    if (-not $runtimeEntry.Exists) {
        Add-DiagnosticIssue ("private runtime directory missing: {0}" -f $RuntimeRoot)
        return
    }
    if (-not $runtimeEntry.IsDirectory) {
        Add-DiagnosticIssue ("private runtime is not a directory: {0}" -f $RuntimeRoot)
        return
    }
    if ($runtimeEntry.IsReparse) {
        Add-DiagnosticIssue ("private runtime root is a {0}; refusing to follow link: {1}" -f (Describe-NwLink $runtimeEntry), $RuntimeRoot)
        return
    }

    # Report any other top-level runtime links without descending into them.
    try {
        foreach ($topEntry in [IO.Directory]::GetFileSystemEntries($RuntimeRoot)) {
            $name = Split-Path -Leaf $topEntry
            if ($name -ieq 'assets' -or $name -ieq 'Bin64') { continue }
            $topAttributes = [IO.File]::GetAttributes($topEntry)
            if (($topAttributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
                $topInfo = Get-NwEntryInfo $topEntry
                Add-DiagnosticIssue ("private runtime contains a {0}: {1}" -f (Describe-NwLink $topInfo), $name)
            }
        }
    } catch {
        Add-DiagnosticIssue ("could not inspect private runtime directory {0}: {1}" -f $RuntimeRoot, $_.Exception.Message)
    }

    $privateBinDirectory = Join-Path $RuntimeRoot 'Bin64'
    $privateBinEntry = Get-NwEntryInfo $privateBinDirectory
    $privateBinTree = $null
    if (-not $privateBinEntry.Exists) {
        Add-DiagnosticIssue ("private Bin64 directory missing: {0}" -f $privateBinDirectory)
    } elseif (-not $privateBinEntry.IsDirectory) {
        Add-DiagnosticIssue ("private Bin64 is not a directory: {0}" -f $privateBinDirectory)
    } elseif ($privateBinEntry.IsReparse) {
        Add-DiagnosticIssue ("private Bin64 is a {0}; refusing to follow link: {1}" -f (Describe-NwLink $privateBinEntry), $privateBinDirectory)
    } else {
        $privateBinTree = Get-NwTreeEntries -Root $privateBinDirectory -Label 'private Bin64'
    }

    $privateExe = Join-Path $privateBinDirectory 'NewWorld.exe'
    $privateExeResult = Get-NwRoleFileCheck -RoleName 'runtime_copy' -Label 'private NewWorld.exe' -Path $privateExe -Roles $roles

    if ($sourceExeResult -and $privateExeResult) {
        $sourceExeId = Get-NwPhysicalId $sourceExe
        $privateExeId = Get-NwPhysicalId $privateExe
        if (-not $sourceExeId -or -not $privateExeId) {
            Add-DiagnosticIssue ("could not verify physical independence of NewWorld.exe")
        } elseif ($sourceExeId -eq $privateExeId) {
            Add-DiagnosticIssue ("private NewWorld.exe is not physically independent from install NewWorld.exe (same file identity: {0})" -f $sourceExeId)
        } else {
            Add-DiagnosticPass ("private NewWorld.exe is physically independent from install NewWorld.exe")
        }
    }

    # Auxiliary binaries under private Bin64 must not share storage with source Bin64.
    if ($privateBinTree -and $sourceBinTree) {
        $sourceBinIds = @{}
        foreach ($relative in $sourceBinTree.Files.Keys) {
            $fileId = Get-NwPhysicalId $sourceBinTree.Files[$relative].Path
            if (-not $fileId) {
                Add-DiagnosticIssue ("could not read physical identity for source Bin64 file: {0}" -f $relative)
                continue
            }
            if (-not $sourceBinIds.ContainsKey($fileId)) {
                $sourceBinIds[$fileId] = $relative
            }
        }
        foreach ($relative in $privateBinTree.Files.Keys) {
            if ($relative -ieq 'NewWorld.exe') { continue }
            $fileId = Get-NwPhysicalId $privateBinTree.Files[$relative].Path
            if (-not $fileId) {
                Add-DiagnosticIssue ("could not read physical identity for private Bin64 file: {0}" -f $relative)
                continue
            }
            if ($sourceBinIds.ContainsKey($fileId)) {
                Add-DiagnosticIssue ("private Bin64 file {0} shares physical storage with source Bin64 file {1}" -f $relative, $sourceBinIds[$fileId])
            }
        }
        $sourceBinDirId = Get-NwPhysicalId $sourceBinDirectory
        $privateBinDirId = Get-NwPhysicalId $privateBinDirectory
        if ($sourceBinDirId -and $privateBinDirId -and $sourceBinDirId -eq $privateBinDirId) {
            Add-DiagnosticIssue ("private Bin64 and source Bin64 are the same physical directory")
        }
    }

    # Private assets: independent copy, no links, packages present.
    $privateAssets = Join-Path $RuntimeRoot 'assets'
    $privateAssetsEntry = Get-NwEntryInfo $privateAssets
    $privateAssetsReady = $false
    if (-not $privateAssetsEntry.Exists) {
        Add-DiagnosticIssue ("private assets directory missing: {0}" -f $privateAssets)
    } elseif ($privateAssetsEntry.IsReparse) {
        $targetText = if ($privateAssetsEntry.Target) { $privateAssetsEntry.Target } else { '<unknown target>' }
        if (-not $privateAssetsEntry.TargetExists) {
            Add-DiagnosticIssue ("private assets is a broken {0} -> {1}: {2}" -f $privateAssetsEntry.LinkType, $targetText, $privateAssets)
        } elseif ((Test-NwPathUnder $privateAssetsEntry.Target $sourceRoot) -or (Test-NwPathUnder $privateAssetsEntry.Target $sourceAssets)) {
            Add-DiagnosticIssue ("private assets is a {0} -> {1} pointing to the original install assets; it must be an independent directory copy: {2}" -f $privateAssetsEntry.LinkType, $targetText, $privateAssets)
        } else {
            Add-DiagnosticIssue ("private assets is a {0} -> {1}; it must be an independent directory copy, not a link: {2}" -f $privateAssetsEntry.LinkType, $targetText, $privateAssets)
        }
    } elseif (-not $privateAssetsEntry.IsDirectory) {
        Add-DiagnosticIssue ("private assets is not a directory: {0}" -f $privateAssets)
    } else {
        $privateAssetsReady = $true
    }

    if ($sourceAssetsReady -and $privateAssetsReady) {
        $sourceAssetsTree = Get-NwTreeEntries -Root $sourceAssets -Label 'source assets'
        $privateAssetsTree = Get-NwTreeEntries -Root $privateAssets -Label 'private assets'

        $sourceAssetsDirId = Get-NwPhysicalId $sourceAssets
        $privateAssetsDirId = Get-NwPhysicalId $privateAssets
        if ($sourceAssetsDirId -and $privateAssetsDirId -and $sourceAssetsDirId -eq $privateAssetsDirId) {
            Add-DiagnosticIssue ("private assets and source assets are the same physical directory")
        }

        $sourcePakCount = 0
        foreach ($relative in $sourceAssetsTree.Files.Keys) {
            if ($relative -match '(?i)\.pak$') { $sourcePakCount++ }
        }
        $privatePakCount = 0
        foreach ($relative in $privateAssetsTree.Files.Keys) {
            if ($relative -match '(?i)\.pak$') { $privatePakCount++ }
        }
        if ($sourcePakCount -eq 0) {
            Add-DiagnosticIssue ("install assets contains no .pak packages: {0}" -f $sourceAssets)
        }
        if ($privatePakCount -eq 0) {
            Add-DiagnosticIssue ("private assets contains no .pak packages: {0}" -f $privateAssets)
        } elseif ($privatePakCount -gt 0) {
            Add-DiagnosticPass ("private assets contain {0} .pak package(s)" -f $privatePakCount)
        }

        $sourceAssetIds = @{}
        foreach ($relative in $sourceAssetsTree.Files.Keys) {
            $fileId = Get-NwPhysicalId $sourceAssetsTree.Files[$relative].Path
            if (-not $fileId) {
                Add-DiagnosticIssue ("could not read physical identity for source asset file: {0}" -f $relative)
                continue
            }
            if (-not $sourceAssetIds.ContainsKey($fileId)) {
                $sourceAssetIds[$fileId] = $relative
            }
        }

        foreach ($relative in $sourceAssetsTree.Files.Keys) {
            $sourceFile = $sourceAssetsTree.Files[$relative]
            if (-not $privateAssetsTree.Files.ContainsKey($relative)) {
                Add-DiagnosticIssue ("private assets is missing source file: {0}" -f $relative)
                continue
            }
            $privateFile = $privateAssetsTree.Files[$relative]
            if ($sourceFile.Length -ne $privateFile.Length) {
                Add-DiagnosticIssue ("private asset size differs from source for {0}: expected {1}, got {2}" -f $relative, $sourceFile.Length, $privateFile.Length)
            }
        }

        foreach ($relative in $privateAssetsTree.Files.Keys) {
            $fileId = Get-NwPhysicalId $privateAssetsTree.Files[$relative].Path
            if (-not $fileId) {
                Add-DiagnosticIssue ("could not read physical identity for private asset file: {0}" -f $relative)
                continue
            }
            if ($sourceAssetIds.ContainsKey($fileId)) {
                Add-DiagnosticIssue ("private asset {0} shares physical storage with source asset {1}; assets are not independent" -f $relative, $sourceAssetIds[$fileId])
            }
        }
    }

    if ($sourceAssetsTree -and $privateAssetsTree -and $script:issues.Count -eq 0) {
        Add-DiagnosticPass "private assets match source paths and sizes and are physically independent"
    }
}

try {
    if ([string]::IsNullOrWhiteSpace($RuntimeRoot)) {
        $repoRoot = Join-Path $PSScriptRoot '..\..\..'
        $pointer = Join-Path $repoRoot '.azoth\private-install.json'
        $portableRoot = $null
        if (Test-Path -LiteralPath $pointer) {
            try {
                $pointerData = Get-Content -LiteralPath $pointer -Raw | ConvertFrom-Json
                if ($pointerData.root) { $portableRoot = [string]$pointerData.root }
            } catch {
                $portableRoot = $null
            }
        }
        if ($portableRoot) {
            $RuntimeRoot = Join-Path $portableRoot 'runtime'
        } else {
            $RuntimeRoot = Join-Path $repoRoot 'private-client\runtime'
        }
    }
    $RuntimeRoot = Get-NwNormalizedPath $RuntimeRoot
    Invoke-NwInstallDiagnostic
} catch {
    Add-DiagnosticIssue ("unexpected diagnostic error: {0}" -f $_.Exception.Message)
}

if ($script:resolvedInstallRoot) {
    Write-Output ("install: {0}" -f $script:resolvedInstallRoot)
}
if ($RuntimeRoot) {
    Write-Output ("runtime: {0}" -f (Get-NwNormalizedPath $RuntimeRoot))
}

foreach ($pass in $script:passes) {
    Write-Output ("OK   {0}" -f $pass)
}
foreach ($issue in $script:issues) {
    Write-Output ("ERROR {0}" -f $issue)
}

if ($script:issues.Count -gt 0) {
    Write-Output ("FAIL {0} diagnostic error(s)" -f $script:issues.Count)
    exit 1
}
Write-Output 'OK New World install diagnostic passed'
exit 0
