# Writes .azoth/animations/client-sequences.json: the animation list of the running private client.
# The place in the list is the sequence number on the wire (sent plus 1). Read only. The player must be in the world.
# How it is laid out: research/findings/2026-12-25-slayer-sequence-id-is-a-table-index.md.
param([Parameter(Mandatory)][int]$Id, [string]$Out)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path "$PSScriptRoot/../..").Path
if (-not $Out) { $Out = "$root/.azoth/animations/client-sequences.json" }
$build = '97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c'

if (Get-Process *EasyAntiCheat* -ErrorAction SilentlyContinue) { throw 'Easy Anti-Cheat is running' }
$process = Get-Process -Id $Id
$private = (Get-Content -Raw "$root/.azoth/private-install.json" | ConvertFrom-Json).root
if (-not $process.Path.StartsWith("$private\", 'OrdinalIgnoreCase')) { throw "Not the private client: $($process.Path)" }
$hash = (Get-FileHash -LiteralPath $process.Path).Hash.ToLower()
if ($hash -ne $build) { throw "Another build: $hash" }

Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
public static class Sequences {
    [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint access, bool inherit, int id);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
    [DllImport("kernel32.dll")] static extern bool ReadProcessMemory(IntPtr p, IntPtr at, byte[] to, IntPtr size, out IntPtr read);
    [StructLayout(LayoutKind.Sequential)] struct Region { public long Base, AllocBase; public uint AllocProtect, Pad; public long Size; public uint State, Protect, Type, Pad2; }
    [DllImport("kernel32.dll")] static extern IntPtr VirtualQueryEx(IntPtr p, IntPtr at, out Region r, IntPtr size);
    static IntPtr p;
    static byte[] Read(long at, int size) {
        var b = new byte[size]; IntPtr n;
        return ReadProcessMemory(p, (IntPtr)at, b, (IntPtr)size, out n) && (long)n == size ? b : null;
    }
    // Calls found(address, block, offset) for each eight aligned bytes that hold value.
    static void Scan(ulong value, Func<long, bool> found) {
        const int Block = 1 << 24; long at = 0; Region r;
        while (VirtualQueryEx(p, (IntPtr)at, out r, (IntPtr)48) != IntPtr.Zero) {
            if (r.State == 0x1000 && r.Type == 0x20000 && (r.Protect == 4)) {
                for (long o = 0; o < r.Size; o += Block) {
                    var b = Read(r.Base + o, (int)Math.Min(Block, r.Size - o));
                    if (b == null) continue;
                    var w = MemoryMarshal.Cast<byte, ulong>(b.AsSpan());
                    int i = 0;
                    while (i < w.Length) {
                        int hit = w.Slice(i).IndexOf(value);
                        if (hit < 0) break;
                        i += hit;
                        if (found(r.Base + o + i * 8L)) return;
                        i++;
                    }
                }
            }
            at = r.Base + r.Size;
        }
    }
    static bool Row(long array, uint i, out uint crc, out byte[] tags) {
        crc = 0; tags = null;
        var q = Read(array + i * 8L, 8); if (q == null) return false;
        var rec = Read(BitConverter.ToInt64(q, 0), 0xa0);
        if (rec == null || BitConverter.ToUInt32(rec, 0) != i) return false;
        crc = BitConverter.ToUInt32(rec, 0x10);
        long from = BitConverter.ToInt64(rec, 0x90), to = BitConverter.ToInt64(rec, 0x98);
        tags = to > from && to - from < 64 ? Read(from, (int)(to - from)) : new byte[0];
        return tags != null;
    }
    // The list that holds sequence "number" with the name of this CRC32.
    public static List<string> Dump(int id, uint number, uint name) {
        p = OpenProcess(0x0410, false, id);
        if (p == IntPtr.Zero) throw new Exception("Cannot open the client");
        try {
            var records = new List<long>();
            Scan(name, at => { var n = Read(at - 0x10, 4); if (n != null && BitConverter.ToUInt32(n, 0) == number) records.Add(at - 0x10); return false; });
            List<string> best = new List<string>();
            foreach (var record in records)
                Scan((ulong)record, at => {
                    var rows = new List<string>(); uint crc; byte[] tags; long array = at - number * 8L;
                    for (uint i = 0; Row(array, i, out crc, out tags); i++) rows.Add(crc + ":" + Convert.ToHexString(tags));
                    if (rows.Count > best.Count) best = rows;
                    return best.Count > number;
                });
            return best;
        } finally { CloseHandle(p); }
    }
}
'@
# `idle` is number 1080 in this build.
$rows = [Sequences]::Dump($Id, 1080, [Convert]::ToUInt32('dc24b515', 16))
if ($rows.Count -le 1080) { throw "Found $($rows.Count) sequences: is the player in the world?" }
New-Item -ItemType Directory -Force (Split-Path $Out) | Out-Null
[ordered]@{
    build = $build
    read  = Get-Date -Format 'yyyy-MM-dd'
    key   = 'CRC32 of the lower-case fragment_tags name, then the tag bits; the place in the list is the sequence'
    sequences = $rows
} | ConvertTo-Json -Compress | Set-Content -LiteralPath $Out
"$($rows.Count) sequences in $Out"
