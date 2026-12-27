use serde_json::{Value, json};

use crate::identity::{
    AZOTH_PERSONA, BasePersona, InstanceRegistry, character_for_instance, instance_from_persona,
    jwt_subject, persona_for_instance, take_announced_login,
};
use crate::json;
use crate::test_support::{TempDir, gateway_config, http_request, make_token, start_gateway};

#[test]
fn header_wins_explicit_fallback_then_lowest_free_slot() {
    let registry = InstanceRegistry::new(60.0);
    assert_eq!(registry.reserve_at(None, None, 0.0), 1);
    assert_eq!(registry.reserve_at(None, None, 1.0), 2);
    assert_eq!(registry.reserve_at(Some("4"), None, 2.0), 4);
    let explicit_two = make_token(&persona_for_instance(Some(2)));
    assert_eq!(registry.reserve_at(None, Some(&explicit_two), 3.0), 2);
    // After the lease expires a fresh login reuses slot 1.
    assert_eq!(registry.reserve_at(None, None, 1_000.0), 1);
}

#[test]
fn an_announced_login_is_used_once_and_expires() {
    let tmp = TempDir::new("identity-announced");
    let dir = tmp.path.join("next-logins");
    std::fs::create_dir_all(&dir).expect("folder");
    let announce = |name: &str, age_s| {
        let file = std::fs::File::create(dir.join(name)).expect("announcement");
        let at = std::time::SystemTime::now() - std::time::Duration::from_secs(age_s);
        file.set_modified(at).expect("age");
    };
    announce("4", 900);
    announce("2", 10);
    announce("1", 5);
    announce("notes.txt", 1);
    assert_eq!(take_announced_login(&tmp.path), Some(2), "launched first");
    assert_eq!(take_announced_login(&tmp.path), Some(1));
    assert_eq!(take_announced_login(&tmp.path), None, "4 was too old");
}

#[test]
fn persona_token_mapping_is_deterministic() {
    let base_token = make_token(AZOTH_PERSONA);
    assert_eq!(
        jwt_subject(Some(&base_token)),
        Some(AZOTH_PERSONA.to_owned())
    );
    assert_eq!(
        jwt_subject(Some(&format!(
            "Bearer {token}",
            token = make_token("amzn1.x")
        ))),
        Some("amzn1.x".to_owned())
    );
    assert_eq!(
        instance_from_persona(Some(AZOTH_PERSONA), BasePersona::One),
        Some(1)
    );
    assert_eq!(
        instance_from_persona(Some(&persona_for_instance(Some(3))), BasePersona::One),
        Some(3)
    );
    assert_eq!(
        instance_from_persona(Some(AZOTH_PERSONA), BasePersona::Absent),
        None
    );
    assert_eq!(
        instance_from_persona(Some("amzn1.developerPersonaId.other"), BasePersona::One),
        None
    );
    assert_eq!(jwt_subject(Some("not-a-jwt")), None);
}

#[test]
fn two_fresh_logins_get_distinct_identities_then_persona_carries_it() {
    let tmp = TempDir::new("identity-http");
    let server = start_gateway(gateway_config(&tmp));
    let port = server.addr().port();
    let post_tokens = |body: Value| {
        let bytes = json::dumps(&body).into_bytes();
        http_request(
            port,
            "POST",
            "/games/new-world/tokens",
            &[("Content-Type", "application/json")],
            Some(&bytes),
        )
        .json()
    };
    let first = post_tokens(json!({"platformIdentityType": "steam"}));
    let second = post_tokens(json!({"platformIdentityType": "steam"}));
    let first_persona = first["account"]["personaId"]
        .as_str()
        .expect("first persona")
        .to_owned();
    let second_persona = second["account"]["personaId"]
        .as_str()
        .expect("second persona")
        .to_owned();
    assert_eq!(first_persona, AZOTH_PERSONA);
    assert_eq!(second_persona, persona_for_instance(Some(2)));
    assert_eq!(
        jwt_subject(first["accessToken"].as_str()),
        Some(first_persona.clone())
    );
    assert_eq!(
        jwt_subject(second["accessToken"].as_str()),
        Some(second_persona.clone())
    );
    assert_eq!(
        jwt_subject(second["fallbackToken"].as_str()),
        Some(second_persona.clone())
    );

    // The client carries its persona in X-Nw-Auth on later gateway calls.
    let auth_token = make_token(&second_persona);
    let login = http_request(
        port,
        "GET",
        "/prod/game/getlogininfo/jwt/omni",
        &[("X-Nw-Auth", &auth_token)],
        None,
    )
    .json();
    let character = &login["LoginInfoList"]["Characters"][0];
    let expected_character = character_for_instance(Some(2));
    assert_eq!(
        character["CharacterId"].as_str(),
        Some(expected_character.as_str())
    );
    assert_eq!(
        character["PersonaId"],
        Value::String(second_persona.clone())
    );
    let queue = http_request(
        port,
        "GET",
        "/prod/game/login/queue/v2/enqueue",
        &[("X-Nw-Auth", &auth_token)],
        None,
    )
    .json();
    let ticket = &queue["LoginQueueResponse"];
    assert_eq!(ticket["CharacterId"], character["CharacterId"]);
    assert_eq!(ticket["PersonaId"], Value::String(second_persona.clone()));

    // A reconnect sending the server-issued fallbackToken keeps slot 2.
    let fallback = second["fallbackToken"]
        .as_str()
        .expect("fallback")
        .to_owned();
    let again = post_tokens(json!({"fallbackToken": fallback}));
    assert_eq!(again["account"]["personaId"], Value::String(second_persona));
}

#[test]
fn concurrent_announced_logins_get_distinct_instances_and_characters() {
    use std::sync::{Arc, Barrier};
    use std::thread;

    let tmp = TempDir::new("identity-announced-race");
    let dir = tmp.path.join("next-logins");
    for round in 0..100 {
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("announcement folder");
        // A launches before B, so efm writes 1 then 2; both clients then
        // exchange tokens at the same moment from title screens.
        std::fs::write(dir.join("1"), b"").expect("A announcement");
        std::fs::write(dir.join("2"), b"").expect("B announcement");
        let barrier = Arc::new(Barrier::new(2));
        let workers: Vec<_> = (0..2)
            .map(|_| {
                let barrier = Arc::clone(&barrier);
                let discovery = tmp.path.clone();
                thread::spawn(move || {
                    barrier.wait();
                    take_announced_login(&discovery)
                })
            })
            .collect();
        let mut got: Vec<i64> = workers
            .into_iter()
            .map(|worker| worker.join().expect("login thread").expect("announcement"))
            .collect();
        got.sort_unstable();
        let characters: Vec<String> = got
            .iter()
            .map(|instance| character_for_instance(Some(*instance)))
            .collect();
        assert_ne!(
            characters[0], characters[1],
            "round {round}: two clients got the same announced instance {got:?} and character {}",
            characters[0]
        );
        assert_eq!(
            got,
            vec![1, 2],
            "round {round}: expected both announced instances"
        );
    }
}
