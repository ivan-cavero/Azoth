# Runs Blood from Windows: tools\blood.ps1 check | test | lint | build ...
#        and Everfall's records tool: tools\blood.ps1 records check | report | pending | gaps | json | record <date> | search [--all] <text>
# Blood has no Windows package yet, so this goes through WSL. See docs/blood.md.
$ErrorActionPreference = 'Stop'
$distro = if ($env:EVERFALL_BLOOD_DISTRO) { $env:EVERFALL_BLOOD_DISTRO } else { 'Ubuntu-24.04' }
$tool = Join-Path $PSScriptRoot 'everfall-knowledge'

if ($args.Count -and $args[0] -eq 'records') {
    $folder = Split-Path $PSScriptRoot
    $rest = @($args | Select-Object -Skip 1)
    # Builds first, so the records are never read with an old program.
    $script = 'source ~/blood-env.sh && mkdir -p ~/.cache/everfall && (cd tools/everfall-knowledge && blood build everfall_knowledge.main -o ~/.cache/everfall/records >/dev/null) && exec ~/.cache/everfall/records "$@"'
} else {
    $folder = if (Test-Path (Join-Path $PWD 'package.blood')) { $PWD.Path } else { $tool }
    $rest = @($args)
    $script = 'source ~/blood-env.sh && exec blood "$@"'
}
wsl.exe -d $distro --cd $folder --exec bash -c $script blood @rest
exit $LASTEXITCODE