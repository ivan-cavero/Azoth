"""Canonical local-player identity shared by every login surface.

The client carries the same persona and character from Omni token exchange
through getlogininfo, the queue handoff and Javelin V3 registration. Keeping
separate placeholders on those surfaces makes the selected character differ
from the one handed to the world server.
"""

from __future__ import annotations

import base64
import hashlib
import json
import threading
import time

AZOTH_CHARACTER_ID = "11111111-1111-1111-1111-111111111111"
AZOTH_PERSONA = "amzn1.developerPersonaId.fc906c07-42a2-2dd1-f59f-9c56cf4f212c"
AZOTH_STEAM_ID = "76561197960287930"
AZOTH_STEAM_APP_ID = 1063730

# PER-CLIENT IDENTITY (two clients, one world server).
#
# Every login used to get the same character, so two private clients were the same
# player on the wire and neither could ever be "the other peer". A client now asks for
# its own identity with the `X-Azoth-Instance` header, which the launcher sets from its
# own instance number. Instance 1 (and any request without the header) keeps the
# historical id, so a single-client run is byte-identical to before.
#
# The derived ids are deterministic on purpose: a restart must return the SAME
# character, or the client's savedata and the world's session disagree.
def character_for_instance(instance: str | int | None) -> str:
    """The character id this client instance should use."""
    try:
        n = int(instance or 0)
    except (TypeError, ValueError):
        return AZOTH_CHARACTER_ID
    if n <= 1:
        return AZOTH_CHARACTER_ID
    digest = hashlib.sha256(f"azoth-character-{n}".encode()).hexdigest()
    # Keep the RFC-4122 v4 shape the client already accepts, but derive every group
    # from the instance so the value is stable and unmistakably synthetic.
    return f"{digest[0:8]}-{digest[8:12]}-4{digest[13:16]}-8{digest[17:20]}-{digest[20:32]}"

def persona_for_instance(instance: str | int | None) -> str:
    """The persona id this client instance should use."""
    try:
        n = int(instance or 0)
    except (TypeError, ValueError):
        return AZOTH_PERSONA
    if n <= 1:
        return AZOTH_PERSONA
    return f"amzn1.developerPersonaId.instance{n}"

def character_name_for_instance(instance: str | int | None, default: str) -> str:
    """The character NAME this instance should use.

    A derived CharacterId alone is not enough: the client rendered the default
    placeholder name at level 1 for a second instance and would not start a login
    from it, so the name has to differ too.
    """
    try:
        n = int(instance or 0)
    except (TypeError, ValueError):
        return default
    if n <= 1:
        return default
    return f"{default}_{n}"

INSTANCE_PERSONA_PREFIX = "amzn1.developerPersonaId.instance"

def instance_from_persona(persona: str | None, *, base_is_one: bool = True) -> int | None:
    """Map a synthetic persona back to its instance number.

    The historical persona is ambiguous between instance 1 and a client that
    reused the old savedata fallback token, so allocation treats it as absent
    unless the request explicitly names the historical persona.
    """
    if not isinstance(persona, str) or not persona:
        return None
    if persona == AZOTH_PERSONA:
        return 1 if base_is_one else None
    if persona.startswith(INSTANCE_PERSONA_PREFIX):
        try:
            n = int(persona[len(INSTANCE_PERSONA_PREFIX):])
        except ValueError:
            return None
        return n if n >= 2 else None
    return None

def jwt_subject(token: str | None) -> str | None:
    """Read the subject from a synthetic local JWT (header.payload.signature)."""
    if not isinstance(token, str):
        return None
    token = token.strip()
    if token.lower().startswith("bearer "):
        token = token[7:].strip()
    parts = token.split(".")
    if len(parts) < 2:
        return None
    try:
        payload = base64.urlsafe_b64decode(parts[1] + "=" * (-len(parts[1]) % 4))
        doc = json.loads(payload.decode("utf-8"))
    except (ValueError, UnicodeDecodeError):
        return None
    sub = doc.get("sub")
    return sub if isinstance(sub, str) and sub.startswith("amzn1.") else None

def persona_from_headers(headers) -> str | None:
    """The persona the client carries on a gateway request."""
    for name in ("X-Nw-Auth", "Authorization"):
        value = headers.get(name) if hasattr(headers, "get") else None
        if not isinstance(value, str) or not value:
            continue
        sub = jwt_subject(value)
        if sub is not None:
            return sub
    return None

class InstanceRegistry:
    """Allocate stable per-login game instances without a client header.

    The game client stores the server's fallbackToken in its profile and sends
    it again on the next login. A fallback token whose subject is
    amzn1.developerPersonaId.instanceN therefore reuses N; the historical
    token has no suffix and allocates the lowest free lease slot (slot 1 first).
    A lease only prevents two simultaneous fresh logins from sharing slot 1.
    """

    def __init__(self, lease_seconds: float = 300.0) -> None:
        self.lease_seconds = lease_seconds
        self._lock = threading.Lock()
        self._last_seen: dict[int, float] = {}

    def reserve(
        self,
        *,
        header_instance: str | None = None,
        fallback_token: str | None = None,
        now: float | None = None,
    ) -> int:
        now = time.monotonic() if now is None else now
        if isinstance(header_instance, str) and header_instance.strip().isdigit():
            n = int(header_instance.strip())
            if n >= 1:
                with self._lock:
                    self._last_seen[n] = now
                return n
        sub = jwt_subject(fallback_token)
        explicit = instance_from_persona(sub, base_is_one=False) if sub else None
        if explicit is not None:
            with self._lock:
                self._last_seen[explicit] = now
            return explicit
        with self._lock:
            self._last_seen = {
                n: seen
                for n, seen in self._last_seen.items()
                if now - seen <= self.lease_seconds
            }
            n = 1
            while n in self._last_seen:
                n += 1
            self._last_seen[n] = now
            return n

    def release_expired(self, now: float | None = None) -> None:
        now = time.monotonic() if now is None else now
        with self._lock:
            self._last_seen = {
                n: seen
                for n, seen in self._last_seen.items()
                if now - seen <= self.lease_seconds
            }

