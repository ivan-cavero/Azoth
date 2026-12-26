# Zword

## Shared queries

Search records and the function atlas first. Assign one owner per build and
function before parallel work. Reuse the Zword store and its existing indexes
by binary_id; never reimport a known build by path. For a known pin use
read_decompilation directly. Do not start a sweep for one question.

In Code Mode copy this helper once per session after checking the tools'
signatures. Use only default address queries with a stable store and unchanged
types, annotations and analyzer. For variants or obsolete pins use a distinct
lowercase tool label (e.g. decompile_typed) and pass a callback with the
required options. On stale pin, record the failure and refresh under a new
label. Only the exact decompile label automatically reopens a saved artifact.

```js
var efCalls=new Map()
var efClaim=async(dir)=>{
  const command=`$dir = '${dir}'
[IO.Directory]::CreateDirectory($dir) | Out-Null
try { $f = [IO.File]::Open("$dir/active.lock",'CreateNew','Write','None') }
catch [IO.IOException] { if (Test-Path "$dir/active.lock") { 'busy'; exit 0 }; throw }
$f.Dispose()
if (Get-ChildItem "$dir/*.json" | Where-Object { $r = Get-Content -Raw $_ | ConvertFrom-Json; $r.status -eq 'complete' -and $r.artifact }) {
  Remove-Item "$dir/active.lock"; 'cached'
} else { 'owner' }`
  const res=await tools.shell({command})
  if(res.exitCode!==0)throw Error("Claim failed")
  return res.output.trim()
}
var efExclusive=async(dir,run)=>{
  if(!/^research\/derived\/decomp\/queries\/[a-f0-9]{64}\/0x[0-9a-f]+\/decompile$/.test(dir))throw Error("Invalid claim path")
  const state=await efClaim(dir)
  if(state==="cached"||state==="busy")return {status:state}
  if(state!=="owner")throw Error("Unknown claim state")
  try{return await run()}finally{
    const release=await tools.shell({command:`Remove-Item -ErrorAction Stop -LiteralPath '${dir}/active.lock'`})
    if(release.exitCode!==0)throw Error("Claim cleanup failed")
  }
}
async function efQuery(tool,build,va,run){
  const address="0x"+BigInt(va).toString(16)
  if(!/^[a-f0-9]{64}$/.test(build)||!/^[a-z_]+$/.test(tool)||!/^0x[0-9a-f]+$/.test(address))throw Error("Invalid query key")
  const dir=`research/derived/decomp/queries/${build}/${address}/${tool}`
  if(efCalls.has(dir))return efCalls.get(dir)
  const task=(async()=>{
    const args={binary_id:build,address}
    let prior,source=tool
    for await(const file of new Bun.Glob(`${dir}/*.json`).scan(".")){
      try{
        const row=await Bun.file(file).json()
        if(row.artifact && row.status==="complete"){prior=row;break}
        prior??=row
      }catch{continue}
    }
    const fetchResult=async()=>{
      const start=Date.now()
      let result
      try{
        if(tool==="decompile" && prior?.artifact){
          source="read_decompilation"
          result=await tools.zword.read_decompilation({...args,artifact_id:prior.artifact})
        }else result=await run(args)
        return {source,previous:prior?.session,result}
      }finally{
        const row={session:sessionID,previous:prior?.session,source,ms:Date.now()-start,status:result?.status??"error",analysis:result?.analysis_status??prior?.analysis,artifact:result?.decompilation?.artifact_id??result?.artifact_id,graph:result?.decompilation?.graph_artifact_id??result?.graph_artifact_id}
        await Bun.write(`${dir}/${sessionID}-${start}.json`,JSON.stringify(row))
      }
    }
    if(tool==="decompile" && !(prior?.status==="complete" && prior?.artifact)){
      prior=undefined
      return efExclusive(dir,fetchResult)
    }
    return fetchResult()
  })()
  efCalls.set(dir,task)
  try{return await task}finally{efCalls.delete(dir)}
}
```

With build (full lowercase SHA-256) and va (hex string) set, batch independent
questions, inspecting each settled result before dependent work:

```js
return await Promise.allSettled([
  efQuery("function_at",build,va,a=>tools.zword.function_at(a)),
  efQuery("decompile",build,va,a=>tools.zword.decompile(a))
])
```

For warm Ghidra, wrap the validated request in the same helper with label
ghidra and return a status based on the actual response. Only group independent
work; keep requests to a single Ghidra worker sequential. The helper shares
in-flight promises locally. Across sessions, previous identifies a prior
request; a different session ID signals possible duplication. A first default
decompile uses an exclusive file claim and rechecks the index. On busy, work
on another question and reuse the owner's result later. On cached, rerun
the helper to load the new pin. Neither status is a result. After cancellation
only the coordinator may remove a stale active.lock after confirming the
owner has stopped. Shell startup is paid only on misses; hits skip the lock.
Inspect that function's ignored queries directory
for overlapping session IDs and timings. Other tools log repeats but may need
a fresh answer. Never log arguments, pseudocode or credentials there.

read_decompilation returns lines rather than pseudocode. Follow next_offset;
check analysis coverage separately even for complete text. Do not infer
absence from partial results. Preserve original build, VA, artifact and graph
IDs, tool durations (ms), failures and session overlaps in the run; link
findings, canonical names, meaning, evidence and server impact in research.
The local index is disposable. Time other calls with Date.now() around the
await, excluding model reasoning and recording overhead.

PowerShell: summarize instrumented calls and flag queries seen in multiple
sessions. Check source before treating a shared artifact read as a duplicate.

```powershell
$rows = Get-ChildItem research/derived/decomp/queries -Filter *.json -Recurse -File | ForEach-Object {
  $row = Get-Content -Raw -LiteralPath $_.FullName | ConvertFrom-Json
  $row | Add-Member -NotePropertyName query -NotePropertyValue $_.DirectoryName -PassThru
}
$rows | Group-Object source,status | ForEach-Object {
  $m = $_.Group | Measure-Object ms -Average -Maximum
  [pscustomobject]@{ToolStatus=$_.Name; Calls=$m.Count; MeanMs=$m.Average; MaxMs=$m.Maximum}
} | Format-Table
$rows | Group-Object query | Where-Object {
  @($_.Group.session | Sort-Object -Unique).Count -gt 1
} | Select-Object Name,Count
```

Zword is a third-party Apache-2.0 static binary analysis engine (CLI and MCP
server). It accelerates decompilation, xrefs, string search and class inspection
on the stock `NewWorld.exe`; it does not run the binary and is not a debugger.
The release is unsigned, so only install the pinned archive in
`toolchain.lock.json` after its SHA-256 check passes.

## Install and configure

```text
tools\setup.ps1 -Re              # Caddy, Ghidra, its JDK and Zword
tools\setup.ps1 -Re -Register    # also adds Zword and its skill to OpenCode
```

The script is safe to run again. It:

- downloads the pinned archive from the official release into `.azoth/downloads/` and
  installs nothing if its SHA-256 differs from `toolchain.lock.json`;
- extracts it to `.azoth/tools/zword/<version>/`;
- with `-Register`, adds the `zword` MCP server to the global OpenCode config with a private
  store (`%LOCALAPPDATA%/zword/store`), import root (`.../samples`), the compact tool
  catalog and `--allow-path-open`. An existing `zword` entry is left as it is;
- with `-Register`, copies the release's `skills/zword` skill to
  `~/.config/opencode/skills/zword/`.

## Use

1. Restart or reload OpenCode; `opencode mcp list` should show `zword connected`.
2. Call the `zword` tools (or use `.azoth/tools/zword/v0.2.4/zword.exe`). Paths
   are under the import root, or absolute paths because the MCP entry enables
   `--allow-path-open`. A stock `NewWorld.exe` can be analyzed in place; do
   not copy game assets into git.
3. Treat Zword pseudocode as partial and unverified. Confirm addresses and
   bytes before recording meanings; see `.agents/skills/everfall-decompile/SKILL.md`.

Security: never attach a debugger or execute the binary under analysis, keep
the store private, and never run scripts downloaded with the release. The
executables and store are ignored by git; another PC downloads them on demand.
