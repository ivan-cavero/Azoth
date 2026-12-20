"""Per-login identity allocation without a client header."""

from __future__ import annotations

import base64
import json
import os
import pathlib
import sys
import tempfile
import unittest
import urllib.request
from unittest.mock import patch

ROOT = pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "src"))

from azoth_gateway.app import run_in_thread
from azoth_gateway.config import Config
from azoth_gateway.routes.identity import (
    AZOTH_PERSONA,
    InstanceRegistry,
    character_for_instance,
    instance_from_persona,
    jwt_subject,
    persona_for_instance,
)


def make_token(subject: str) -> str:
    def enc(value: dict) -> str:
        raw = json.dumps(value, separators=(",", ":")).encode()
        return base64.urlsafe_b64encode(raw).rstrip(b"=").decode()
    return f"{enc({'alg': 'none', 'typ': 'JWT'})}.{enc({'sub': subject})}."


def post_json(url: str, body: dict) -> tuple[int, dict]:
    req = urllib.request.Request(
        url,
        data=json.dumps(body).encode(),
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=5) as response:
        return response.status, json.loads(response.read().decode())


def get_json(url: str, headers: dict | None = None) -> tuple[int, dict]:
    req = urllib.request.Request(url, headers=headers or {})
    with urllib.request.urlopen(req, timeout=5) as response:
        return response.status, json.loads(response.read().decode())


class IdentityRegistryTest(unittest.TestCase):
    def test_header_wins_then_explicit_fallback_then_lowest_free_slot(self) -> None:
        registry = InstanceRegistry(lease_seconds=60.0)
        self.assertEqual(registry.reserve(now=0.0), 1)
        self.assertEqual(registry.reserve(now=1.0), 2)
        self.assertEqual(registry.reserve(header_instance="4", now=2.0), 4)
        explicit_two = make_token(persona_for_instance(2))
        self.assertEqual(
            registry.reserve(fallback_token=explicit_two, now=3.0), 2
        )
        # After the lease expires a fresh login reuses slot 1.
        self.assertEqual(registry.reserve(now=1_000.0), 1)

    def test_persona_token_mapping_is_deterministic(self) -> None:
        self.assertEqual(jwt_subject(make_token(AZOTH_PERSONA)), AZOTH_PERSONA)
        self.assertEqual(jwt_subject("Bearer " + make_token("amzn1.x")), "amzn1.x")
        self.assertEqual(instance_from_persona(AZOTH_PERSONA), 1)
        self.assertEqual(instance_from_persona(persona_for_instance(3)), 3)
        self.assertIsNone(
            instance_from_persona(AZOTH_PERSONA, base_is_one=False)
        )
        self.assertIsNone(instance_from_persona("amzn1.developerPersonaId.other"))


class IdentityHttpTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.tmp = tempfile.TemporaryDirectory()
        cfg = Config(
            host="127.0.0.1",
            port=0,
            schemas=ROOT.parents[1] / "research" / "schemas" / "live",
            discovery_dir=pathlib.Path(cls.tmp.name),
        )
        with patch.dict(os.environ, AZOTH_NO_TRAFFIC="1"):
            cls.srv, cls.thread = run_in_thread(cfg)
        cls.port = cls.srv.server_port

    @classmethod
    def tearDownClass(cls) -> None:
        cls.srv.shutdown()
        cls.srv.server_close()
        cls.thread.join()
        cls.tmp.cleanup()

    def test_two_fresh_logins_get_distinct_tokens_then_persona_carries_identity(self) -> None:
        _, first = post_json(
            f"http://127.0.0.1:{self.port}/games/new-world/tokens",
            {"platformIdentityType": "steam"},
        )
        _, second = post_json(
            f"http://127.0.0.1:{self.port}/games/new-world/tokens",
            {"platformIdentityType": "steam"},
        )
        first_persona = first["account"]["personaId"]
        second_persona = second["account"]["personaId"]
        self.assertEqual(first_persona, AZOTH_PERSONA)
        self.assertEqual(second_persona, persona_for_instance(2))
        self.assertEqual(jwt_subject(first["accessToken"]), first_persona)
        self.assertEqual(jwt_subject(second["accessToken"]), second_persona)
        self.assertEqual(jwt_subject(second["fallbackToken"]), second_persona)

        # The client carries its persona in X-Nw-Auth on later gateway calls.
        second_auth = {"X-Nw-Auth": make_token(second_persona)}
        _, login = get_json(
            f"http://127.0.0.1:{self.port}/prod/game/getlogininfo/jwt/omni",
            second_auth,
        )
        character = login["LoginInfoList"]["Characters"][0]
        self.assertEqual(character["CharacterId"], character_for_instance(2))
        self.assertEqual(character["PersonaId"], second_persona)
        _, queue = get_json(
            f"http://127.0.0.1:{self.port}/prod/game/login/queue/v2/enqueue",
            second_auth,
        )
        ticket = queue["LoginQueueResponse"]
        self.assertEqual(ticket["CharacterId"], character_for_instance(2))
        self.assertEqual(ticket["PersonaId"], second_persona)

        # A reconnect sending the server-issued fallbackToken keeps slot 2.
        _, again = post_json(
            f"http://127.0.0.1:{self.port}/games/new-world/tokens",
            {"fallbackToken": second["fallbackToken"]},
        )
        self.assertEqual(again["account"]["personaId"], second_persona)


if __name__ == "__main__":
    unittest.main()
