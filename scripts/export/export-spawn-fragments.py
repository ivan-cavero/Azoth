"""Derive the 48 spawn-fragment extents from the committed capture and the
measured live boundaries in `research/derived/spawn-fragments.json`.

The boundaries live in the committed census (measured live because a fragment
carries no length field). The record payload now also exists as one body in
`research/fixtures/wire/wire-bodies.json` (wire 0x8, source
`corpus:0x2a_T0x8_R.bin`), so each fragment header can be re-decoded from
those bytes and its payload length derived exactly as
`next_off - off - header_size`. This script writes those fields back and
records the two write spans the spawn template needs: the local player's UUID
and the actor id.

Usage:
    python scripts/export/export-spawn-fragments.py
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "services" / "world" / "src"))
from azoth_world.javelin import varint  # noqa: E402

BODIES = ROOT / "research" / "fixtures" / "wire" / "wire-bodies.json"
OUT = ROOT / "research" / "derived" / "spawn-fragments.json"
RECORD_PAYLOAD_BYTES = 46393
RECORD_HEADER_BYTES = 2
BUNDLE_PROLOGUE_BYTES = 11
SPAWN_WIRE = 0x8
LOCAL_PLAYER_UUID = {
    "fragment": 17,
    "payload_offset": 33,
    "length": 16,
    "type": "guid16",
    "followed_by": {"prefix_len": 10, "name": "Mixed Nuts", "hex": "0a4d69786564204e757473"},
}
ACTOR_ID = {
    "fragment": 23,
    "payload_offset": 22,
    "length": 16,
    "type": "guid16",
    "anchor_offset_in_fragment_payload": 18,
    "anchor_hex": "00000002",
}


def load_spawn_body() -> bytes:
    fixture = json.loads(BODIES.read_text(encoding="utf-8"))
    records = [r for r in fixture["records"] if r["wire_id"] == SPAWN_WIRE]
    if len(records) != 1:
        raise SystemExit(f"expected one wire 0x8 body, found {len(records)}")
    record = records[0]
    if record["source"] != "corpus:0x2a_T0x8_R.bin":
        raise SystemExit(f"unexpected wire 0x8 source: {record['source']}")
    body = bytes.fromhex(record["body"])
    if len(body) != RECORD_PAYLOAD_BYTES + BUNDLE_PROLOGUE_BYTES:
        raise SystemExit(f"wire 0x8 body is {len(body)} bytes, expected 46404")
    payload = body[BUNDLE_PROLOGUE_BYTES:]
    if len(payload) != RECORD_PAYLOAD_BYTES or payload[:2] != bytes([1, 48]):
        raise SystemExit("wire 0x8 record payload head is not [01][30]")
    return body


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", default=str(OUT))
    args = ap.parse_args()

    data = json.loads(Path(args.out).read_text(encoding="utf-8"))
    body = load_spawn_body()
    payload = body[BUNDLE_PROLOGUE_BYTES:]
    fragments = data["fragments"]
    if len(fragments) != 48:
        raise SystemExit(f"expected 48 fragments, found {len(fragments)}")

    header_sum = 0
    payload_sum = 0
    for index, fragment in enumerate(fragments):
        off = fragment["off_in_payload"]
        key, after_key = varint.decode(payload, off)
        type_index, after_type = varint.decode(payload, after_key)
        if key != fragment["key"]:
            raise SystemExit(
                f"fragment {fragment['n']}: header key {key} != {fragment['key']}"
            )
        if type_index != fragment["type_index"]:
            raise SystemExit(
                f"fragment {fragment['n']}: header type {type_index} != {fragment['type_index']}"
            )
        if payload[off:after_type] != varint.encode(key) + varint.encode(type_index):
            raise SystemExit(f"fragment {fragment['n']}: non-canonical header varints")
        header_size = after_type - off
        next_off = (
            fragments[index + 1]["off_in_payload"]
            if index + 1 < len(fragments)
            else RECORD_PAYLOAD_BYTES
        )
        payload_length = next_off - after_type
        if payload_length < 0:
            raise SystemExit(f"fragment {fragment['n']}: negative payload length")
        fragment["header_size"] = header_size
        fragment["payload_length"] = payload_length
        header_sum += header_size
        payload_sum += payload_length

    if header_sum + payload_sum + RECORD_HEADER_BYTES != RECORD_PAYLOAD_BYTES:
        raise SystemExit(
            f"extents sum to {header_sum + payload_sum + RECORD_HEADER_BYTES}, "
            f"expected {RECORD_PAYLOAD_BYTES}"
        )

    def fragment_payload(n: int) -> tuple[dict, bytes]:
        fragment = fragments[n - 1]
        start = fragment["off_in_payload"] + fragment["header_size"]
        return fragment, payload[start : start + fragment["payload_length"]]

    f17, p17 = fragment_payload(LOCAL_PLAYER_UUID["fragment"])
    uuid_off = LOCAL_PLAYER_UUID["payload_offset"]
    uuid = p17[uuid_off : uuid_off + LOCAL_PLAYER_UUID["length"]]
    if uuid != b"\x00" * 16:
        raise SystemExit(f"local_player_uuid span is not redacted zero: {uuid.hex()}")
    tail = p17[uuid_off + 16 : uuid_off + 16 + 11]
    if tail.hex() != LOCAL_PLAYER_UUID["followed_by"]["hex"]:
        raise SystemExit(f"local_player_uuid is not followed by the prefixed name: {tail.hex()}")
    uuid_record = f17["off_in_payload"] + f17["header_size"] + uuid_off
    local_player_uuid = {
        "fragment": f17["n"],
        "key": f17["key"],
        "type_index": f17["type_index"],
        "type_name": f17["name"],
        "payload_offset": uuid_off,
        "length": 16,
        "type": "guid16",
        "record_payload_offset": uuid_record,
        "record_payload_end": uuid_record + 16,
        "record_payload_last_byte": uuid_record + 15,
        "wire_body_offset": BUNDLE_PROLOGUE_BYTES + uuid_record,
        "wire_body_end": BUNDLE_PROLOGUE_BYTES + uuid_record + 16,
        "wire_body_last_byte": BUNDLE_PROLOGUE_BYTES + uuid_record + 15,
        "followed_by": LOCAL_PLAYER_UUID["followed_by"],
        "note": (
            "Redacted to zeros in the capture; the selector fills exactly this "
            "16-byte span (followed by the prefixed character name) with the "
            "session's character UUID. See services/world/tests/test_local_player_uuid.py."
        ),
    }

    f23, p23 = fragment_payload(ACTOR_ID["fragment"])
    actor_off = ACTOR_ID["payload_offset"]
    actor = p23[actor_off : actor_off + ACTOR_ID["length"]]
    anchor = p23[ACTOR_ID["anchor_offset_in_fragment_payload"] : actor_off]
    if anchor.hex() != ACTOR_ID["anchor_hex"]:
        raise SystemExit(f"actor_id anchor is {anchor.hex()}, expected {ACTOR_ID['anchor_hex']}")
    if actor.hex() != "1a954abc4b3185bfbe37c3d8592618e0":
        raise SystemExit(f"actor_id span changed: {actor.hex()}")
    actor_record = f23["off_in_payload"] + f23["header_size"] + actor_off
    actor_id = {
        "fragment": f23["n"],
        "key": f23["key"],
        "type_index": f23["type_index"],
        "type_name": f23["name"],
        "payload_offset": actor_off,
        "length": 16,
        "type": "guid16",
        "record_payload_offset": actor_record,
        "record_payload_end": actor_record + 16,
        "record_payload_last_byte": actor_record + 15,
        "wire_body_offset": BUNDLE_PROLOGUE_BYTES + actor_record,
        "wire_body_end": BUNDLE_PROLOGUE_BYTES + actor_record + 16,
        "wire_body_last_byte": BUNDLE_PROLOGUE_BYTES + actor_record + 15,
        "anchor_offset_in_fragment_payload": ACTOR_ID["anchor_offset_in_fragment_payload"],
        "anchor_hex": ACTOR_ID["anchor_hex"],
        "measured_hex": actor.hex(),
        "note": (
            "Local player's actor id, preceded by 00 00 00 02 in fragment 23's "
            "payload; matches ClientAddEntryMsg (0xa4) and the shared-head "
            "local_actor_id_word0."
        ),
    }

    data["record"]["record_header_bytes"] = RECORD_HEADER_BYTES
    data["extents"] = {
        "basis": (
            "off_in_payload from the live census; each header decoded from "
            "wire-bodies.json wire 0x8 corpus:0x2a_T0x8_R.bin and checked "
            "against key/type_index. payload_length = next off - header end."
        ),
        "bundle_prologue_bytes": BUNDLE_PROLOGUE_BYTES,
        "record_header_bytes": RECORD_HEADER_BYTES,
        "record_header_hex": payload[:2].hex(),
        "fragment_header_bytes": header_sum,
        "fragment_payload_bytes": payload_sum,
        "fragment_bytes": header_sum + payload_sum,
        "record_payload_bytes": RECORD_PAYLOAD_BYTES,
        "wire_body_bytes": len(body),
        "verified": True,
    }
    data["local_player_uuid"] = local_player_uuid
    data["actor_id"] = actor_id
    data["$comment"] = (
        "The 48 fragments of the spawn record (state bundle type 0x8, record id 1, "
        "46,393 payload bytes), named. Boundaries measured live 2026-10-18 and "
        "stored in .azoth/captures/probes/frag-spawn.jsonl (25 byte-identical "
        "copies); the capture is gitignored, so this file is the committed record "
        "of it. Each fragment's header_size and payload_length are derived by "
        "scripts/export/export-spawn-fragments.py from off_in_payload and the "
        "prefix varints, verified against wire-bodies.json wire 0x8 "
        "(corpus:0x2a_T0x8_R.bin). local_player_uuid and actor_id name the two "
        "16-byte write spans. A fragment's second varint is a type-table index, "
        "which is why the wire-type naming tool resolves it. Regenerate with "
        "python ef.py run export-spawn-fragments, or see "
        "research/findings/2026-10-26-spawn-fragments-named.md."
    )

    out = Path(args.out)
    out.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
    print(f"wrote {out}")
    print(
        f"  headers {header_sum} B + payloads {payload_sum} B + record head "
        f"{RECORD_HEADER_BYTES} B = {RECORD_PAYLOAD_BYTES} B"
    )
    print(
        f"  local_player_uuid fragment {f17['n']} payload {uuid_off}..{uuid_off + 16} "
        f"record {uuid_record}..{uuid_record + 16} body {BUNDLE_PROLOGUE_BYTES + uuid_record}..{BUNDLE_PROLOGUE_BYTES + uuid_record + 16}"
    )
    print(
        f"  actor_id fragment {f23['n']} payload {actor_off}..{actor_off + 16} "
        f"record {actor_record}..{actor_record + 16} anchor {anchor.hex()}"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
