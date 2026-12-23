"""Repo-local output paths and shared shutdown used by private-client probes.

THE SHUTDOWN MATTERS AS MUCH AS THE MEASUREMENT
===============================================
Measured 2026-10-12 (three crashes, one signature): a probe that hooks a hot
function and then simply calls ``session.detach()`` can kill the client after the
data is already collected. Windows reports it as

    Event Name: BEX64
    P4: frida-agent.dll_unloaded      <- note: ALREADY unloaded
    P7: 000000000009c7e0              <- RVA into frida-agent.dll
    P8: c0000005                      <- access violation
    P9: 0000000000000008              <- execute violation (DEP), not read/write

and ``0x9c7e0`` is the **first instruction** of a 1015-byte function
(``0x9c7e0..0x9cbd7`` in ``.pdata``), i.e. a thread branched to a function entry
inside a module that had already been unmapped. That is a plain execute-after-unload
race, and ``Game.log`` says nothing about it — no ``Cleanup()``, no
``exiting to main menu``, no ``Disconnected from REP`` — which is exactly why such a
death is easy to misread as client behaviour.

Measured 2026-12-23 (research/runs/run-20261223-frida-cost.md): the orderly end left
the client healthy every time it was tried. One bare ``detach()`` with a live hook did
too, so the race is not certain, but it is never worth the risk.

``kill=False`` is the orderly end: the script removes its hooks (``teardown``), then
``script.unload()``, then ``session.detach()``. ``kill=True`` closes the client, for a run
that has spent it anyway.

A probe that installs hooks must export ``teardown``.
"""

import os
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[3]
LOCAL_STATE = REPO_ROOT / ".azoth"
sys.path.append(str(REPO_ROOT))
from lab.paths import ROOT_OR_UNSET  # noqa: E402

RUNTIME_EXE = ROOT_OR_UNSET / "runtime" / "Bin64" / "NewWorld.exe"
TYPEINDEX = ROOT_OR_UNSET / "runtime" / "typeindex.json"


def choose_client(running: list[int], requested: int | None = None) -> int:
    """The PID to attach to. Several clients can run at once, so never guess.

    `requested` wins, then `EVERFALL_CLIENT_PID`, then the only client running.
    """
    if requested is None and os.environ.get("EVERFALL_CLIENT_PID"):
        requested = int(os.environ["EVERFALL_CLIENT_PID"])
    if requested is not None:
        if requested not in running:
            raise SystemExit(f"PID {requested} is not a running NewWorld.exe; running: {running}")
        return requested
    if len(running) != 1:
        raise SystemExit(f"{len(running)} NewWorld.exe running {running}; choose one with --pid (see `efm status`)")
    return running[0]


def runtime_build_sha256() -> str:
    """SHA-256 of the exe the launcher actually runs, or "" when it is not there.

    WHY A PROBE NEEDS THIS. A probe hardcodes virtual addresses, and a VA is
    only meaningful for the build it was derived on. Hooking an address that
    belongs to a different build does not fail: ``Interceptor.attach`` succeeds
    on any address, the hooks fire for unrelated code, and the capture looks
    like a successful measurement of the wrong thing. Measured 2026-10-26: the
    three VAs in ``frida-fragment-grammar.py`` were derived on 1.400
    (``8654f01d``), and on 1.460 (``30fe6461``) the byte at ``0x14087b5c0`` is
    the start of ``movhps/movaps/mulps`` float arithmetic, not the varint branch
    ladder those hooks assume.

    Hashes the private copy, not the Steam install: the copy is what gets
    launched, and it differs from the install by the DTLS bypass, so its hash is
    the only one that describes the running code.
    """
    import hashlib

    if not RUNTIME_EXE.is_file():
        return ""
    digest = hashlib.sha256()
    with RUNTIME_EXE.open("rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def require_build(expected_sha256: str, probe: str) -> None:
    """Refuse to attach unless the running exe is the build the VAs belong to.

    Fails closed when the exe cannot be read, because "I could not check" and
    "the build is right" are different answers and only one of them is safe.
    """
    if not expected_sha256:
        raise SystemExit(
            f"{probe}: this probe records NO build claim for its virtual addresses, "
            "so there is nothing to verify them against. A VA is only meaningful "
            "for the build it was derived on, and hooking another build's address "
            "succeeds silently while measuring unrelated code. Re-derive the VAs, "
            "or record the build's runtime SHA-256 in the probe."
        )
    actual = runtime_build_sha256()
    if not actual:
        raise SystemExit(
            f"{probe}: cannot read {RUNTIME_EXE}, so the build behind its virtual "
            "addresses cannot be confirmed. Refusing to attach."
        )
    if actual != expected_sha256:
        raise SystemExit(
            f"{probe}: build mismatch.\n"
            f"  probe's VAs were derived on {expected_sha256}\n"
            f"  the exe that would be launched is {actual}\n"
            "Re-derive the VAs against this build before trusting any capture: a "
            "hook on an address from another build attaches successfully and "
            "measures unrelated code."
        )


def project_log(name: str) -> Path:
    path = LOCAL_STATE / "logs" / Path(name).name
    path.parent.mkdir(parents=True, exist_ok=True)
    return path


def probe_capture(name: str) -> Path:
    path = LOCAL_STATE / "captures" / "probes" / Path(name).name
    path.parent.mkdir(parents=True, exist_ok=True)
    return path


def eac_stopped() -> bool:
    """False unless Windows says the Easy Anti-Cheat service is stopped or absent."""
    import subprocess

    answer = subprocess.run(["sc.exe", "query", "EasyAntiCheat_EOS"], capture_output=True, text=True, check=False)
    return "STOPPED" in answer.stdout or "1060" in answer.stdout


def attach(build_sha256: str, probe: str, pid: int | None = None):
    """Check the build and Easy Anti-Cheat, choose the client, and attach.

    Returns ``(device, session)``.
    """
    import frida

    require_build(build_sha256, probe)
    if not eac_stopped():
        raise SystemExit(f"{probe}: Easy Anti-Cheat is not confirmed stopped. Refusing to attach.")
    device = frida.get_local_device()
    running = [p.pid for p in device.enumerate_processes() if p.name.lower() == "newworld.exe"]
    return device, device.attach(choose_client(running, pid))


def limited(call, *args, seconds: float = 10.0):
    """Run one Frida call, or raise TimeoutError. Frida's own calls wait for ever.

    Measured 2026-12-23: with one send() per call the agent answered nothing for 62 s.
    """
    import threading

    box: dict = {}

    def run() -> None:
        try:
            box["value"] = call(*args)
        except Exception as exc:  # noqa: BLE001
            box["error"] = exc

    thread = threading.Thread(target=run, daemon=True)
    thread.start()
    thread.join(seconds)
    if thread.is_alive():
        raise TimeoutError(f"no answer in {seconds:g} s")
    if "error" in box:
        raise box["error"]
    return box.get("value")


def safe_shutdown(
    session,
    script=None,
    *,
    kill: bool,
    device=None,
    settle_s: float = 1.5,
    limit_s: float = 90.0,
    log=print,
) -> str:
    """End a probe's Frida session without the execute-after-unload race.

    Returns the steps that worked, to record in the capture: ``"kill"``,
    ``"teardown+unload+detach"`` or fewer. Without a device, ``kill=True`` falls back to
    the orderly end: Frida's Session does not know its device. If the hooks could not be
    removed, the client is not trustworthy any more: close it with ``efm close``.
    """
    import time

    if kill and device is not None:
        log(f"[shutdown] closing client {session.pid}")
        device.kill(session.pid)
        return "kill"

    steps = [("detach", session.detach)]
    if script is not None:
        steps = [("teardown", lambda: script.exports_sync.teardown()), ("unload", script.unload), *steps]
    done = []
    for name, call in steps:
        try:
            limited(call, seconds=limit_s)
            done.append(name)
            time.sleep(settle_s if name != "detach" else 0)
        except Exception as exc:  # noqa: BLE001
            log(f"[shutdown] {name} failed ({exc})" + ("; close this client" if name == "teardown" else ""))
    return "+".join(done) or "none"
