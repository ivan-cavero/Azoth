# Runs Blood from Windows: tools\blood.ps1 check | test | lint | build ...
#        and Everfall's tools: tools\blood.ps1 records check | report | pending | gaps | json | record <date> | search [--all] <text>
#                               tools\blood.ps1 checks <name|all> [--root <dir>] | ontology-validate | ontology-gen [options] | gen-openapi [options]
# Blood has no Windows package yet, so the compiler runs in WSL. See docs/blood.md.
# The tools are Windows programs, .azoth\bin\records.exe and .azoth\bin\checks.exe.
# They are rebuilt here when their source changes.
$ErrorActionPreference = 'Stop'
$distro = if ($env:EVERFALL_BLOOD_DISTRO) { $env:EVERFALL_BLOOD_DISTRO } else { 'Ubuntu-24.04' }
$knowledge = Join-Path $PSScriptRoot 'everfall-knowledge'
$checksTool = Join-Path $PSScriptRoot 'everfall-checks'
$root = Split-Path $PSScriptRoot
$records = Join-Path $root '.azoth\bin\records.exe'
$checks = Join-Path $root '.azoth\bin\checks.exe'

function Build-Exe {
    param([string]$Package, [string]$Entry, [string]$Output, [string]$Name)
    $clang = if ($env:EVERFALL_CLANG) { $env:EVERFALL_CLANG } else { 'C:\Program Files\LLVM\bin\clang.exe' }
    if (-not (Test-Path $clang)) { throw "Clang for Windows not found at $clang. Install LLVM or set EVERFALL_CLANG." }
    # One folder per build, so two builds at once never mix.
    $work = Join-Path $root ".azoth\build\$Name-$PID"
    New-Item -ItemType Directory -Force $work, (Split-Path $Output) | Out-Null
    try {
        $script = 'source ~/blood-env.sh && cd "$2" && blood build "$3" --emit-ir --target x86_64-pc-windows-msvc -o "../../$1"'
        $log = wsl.exe -d $distro --cd $root --exec bash -c $script blood ".azoth/build/$Name-$PID/ir" $Package $Entry 2>&1
        if ($LASTEXITCODE) { throw "blood build failed:`n$($log -join "`n")" }

        $ir = Join-Path $work 'ir'
        $manifest = Get-Content (Join-Path $ir 'MANIFEST.txt')
        $flags = -split (($manifest | Where-Object { $_ -like 'cflags: *' }) -replace '^cflags: ')
        $parts = $manifest | Where-Object { $_ -match '^(\d{4}-\S+\.ll) \d' } | ForEach-Object { $Matches[1] }
        Push-Location $ir
        try {
            $parts | ForEach-Object -ThrottleLimit 8 -Parallel {
                $flags = $using:flags
                & $using:clang -c @flags $_ -o "$_.obj"
                if ($LASTEXITCODE) { throw "clang failed on $_" }
            }
            $objects = $parts | ForEach-Object { "$_.obj" }
            & $clang -fms-runtime-lib=dll -fuse-ld=lld '-Wl,/Brepro' '-Wl,/NODEFAULTLIB:libcmt' '-Wl,/STACK:8388608' '-Wl,/OPT:REF' '-Wl,/OPT:SAFEICF' '-Wl,/DEBUG:NONE' '-Wl,/MANIFEST:NO' --target=x86_64-pc-windows-msvc -o "$work\$Name.exe" @objects blood0.res -lkernel32 -lsynchronization -lbcrypt -lws2_32 -llegacy_stdio_definitions -lmsvcrt -lucrt -lvcruntime
            if ($LASTEXITCODE) { throw 'link failed' }
        } finally { Pop-Location }
        Move-Item -Force "$work\$Name.exe" $Output
    } finally {
        Remove-Item -Recurse -Force $work
    }
}

if ($args.Count -and $args[0] -eq 'records') {
    $newest = (Get-ChildItem $knowledge -File | Measure-Object LastWriteTimeUtc -Maximum).Maximum
    if (-not (Test-Path $records) -or (Get-Item $records).LastWriteTimeUtc -lt $newest) {
        [Console]::Error.WriteLine('building records.exe ...')
        Build-Exe -Package 'tools/everfall-knowledge' -Entry 'everfall_knowledge.main' -Output $records -Name 'records'
    }
    $rest = @($args | Select-Object -Skip 1)
    & $records @rest
    exit $LASTEXITCODE
}

if ($args.Count -and ($args[0] -eq 'checks' -or $args[0] -eq 'ontology-validate' -or $args[0] -eq 'ontology-gen' -or $args[0] -eq 'gen-openapi')) {
    $newest = (Get-ChildItem $checksTool -File | Measure-Object LastWriteTimeUtc -Maximum).Maximum
    if (-not (Test-Path $checks) -or (Get-Item $checks).LastWriteTimeUtc -lt $newest) {
        [Console]::Error.WriteLine('building checks.exe ...')
        Build-Exe -Package 'tools/everfall-checks' -Entry 'everfall_checks.main' -Output $checks -Name 'checks'
    }
    if ($args[0] -eq 'checks') {
        $rest = @($args | Select-Object -Skip 1)
        & $checks @rest
    } else {
        & $checks @args
    }
    exit $LASTEXITCODE
}

$folder = if (Test-Path (Join-Path $PWD 'package.blood')) { $PWD.Path } else { $knowledge }
wsl.exe -d $distro --cd $folder --exec bash -c 'source ~/blood-env.sh && exec blood "$@"' blood @args
exit $LASTEXITCODE
