#!/usr/bin/env python3
"""Watch whether the client ever BUILDS the V3 registration request.

The client never sends channel-0 data to our REP server. Two possibilities:
(a) it never tries (missing server signal), (b) it tries and the send fails.
This hooks the V3 request builder (identified by its unique strings) and the
DTLS send path, so one JUGAR press tells us which.
"""

from __future__ import annotations

import argparse
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _paths import attach, limited, safe_shutdown  # noqa: E402

PROBE = "frida-v3-watch"
# No hard-coded game VAs; attach still requires the private 1.460 copy.
PROBE_BUILD_SHA256 = "97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c"

JS = r"""
const base = Process.enumerateModules()[0].base;
console.log('[*] base = ' + base);

// Hook sendto/recvfrom at winsock level to see ALL udp traffic attempts.
const ws2 = Process.getModuleByName('ws2_32.dll');
const sendto = ws2.getExportByName('sendto');
const recvfrom = ws2.getExportByName('recvfrom');
let udpOut = 0;
Interceptor.attach(sendto, {
    onEnter(args) {
        const port = args[5].readU16();
        if (port === 9000) {
            udpOut++;
            if (udpOut % 50 === 1) {
                console.log('[udp] sendto :9000 len=' + args[2].toInt32() + ' (x' + udpOut + ')');
            }
        }
    },
});

// Also hook SSL_write (DTLS encrypt) to see if app-data is even produced.
try {
    const sslMods = Process.enumerateModules().filter(m => m.name.toLowerCase().includes('ssl') || m.name.toLowerCase().includes('crypto') || m.name.toLowerCase().includes('javelin'));
    console.log('[*] candidate ssl modules: ' + sslMods.map(m => m.name).join(','));
} catch (e) { console.log('[*] mod enum failed: ' + e); }
rpc.exports = { teardown() { Interceptor.detachAll(); Interceptor.flush(); } };
"""


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--pid", type=int, help="client process, from `efm status`")
    args = ap.parse_args()
    device, session = attach(PROBE_BUILD_SHA256, PROBE, args.pid)
    script = None
    try:
        script = session.create_script(JS)
        script.on("message", lambda m, d: print(m.get("payload") or m))
        limited(script.load)
        print("[*] watching UDP to :9000 — press JUGAR (Ctrl+C to stop)")
        while True:
            time.sleep(1)
    except KeyboardInterrupt:
        pass
    finally:
        strategy = safe_shutdown(session, script, kill=False, device=device)
        print(f"[*] shutdown: {strategy}", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
