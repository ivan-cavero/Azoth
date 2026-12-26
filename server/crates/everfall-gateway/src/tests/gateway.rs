use std::fs;

use serde_json::{Value, json};

use crate::identity::{AZOTH_PERSONA, AZOTH_STEAM_ID};
use crate::json;
use crate::settings::data_dir;
use crate::test_support::{
    TempDir, gateway_config, http_request, parse_json, start_gateway, write_file,
};

const WORLD_ID: &str = "00000000-0000-4000-8000-000000000001";

fn first_world() -> Value {
    let text = fs::read_to_string(data_dir().join("worlds.json")).expect("worlds.json");
    let doc = parse_json(text.as_bytes());
    doc["worlds"][0].clone()
}

fn get(port: u16, path: &str) -> crate::test_support::TestResponse {
    http_request(port, "GET", path, &[], None)
}

#[test]
fn health_ok() {
    let tmp = TempDir::new("health");
    let server = start_gateway(gateway_config(&tmp));
    let response = get(server.addr().port(), "/healthz");
    assert_eq!(response.status, 200);
    assert_eq!(parse_json(&response.body)["ok"], Value::Bool(true));
    let metrics = get(server.addr().port(), "/metrics");
    let doc = metrics.json();
    assert_eq!(doc["ok"], Value::Bool(true));
    assert!(doc["requests"].as_u64().unwrap_or(0) >= 2);
    assert!(doc["by_route"].get("health").is_some());
}

#[test]
fn channel_garbage_path_etag_and_304() {
    let tmp = TempDir::new("channel");
    let server = start_gateway(gateway_config(&tmp));
    let port = server.addr().port();
    let response = get(port, "/STEAM_APP_ID.1.BRANCH.xyz123.json");
    assert_eq!(response.status, 200);
    let etag = response.header("ETag").expect("ETag").to_owned();
    let text = String::from_utf8_lossy(&response.body);
    assert!(text.contains("fra-prod"));
    let conditional = http_request(
        port,
        "GET",
        "/STEAM_APP_ID.1063730.json",
        &[("If-None-Match", &etag)],
        None,
    );
    assert_eq!(conditional.status, 304);
    assert_eq!(conditional.header("ETag"), Some(etag.as_str()));
    assert!(conditional.body.is_empty());
    let star = http_request(
        port,
        "GET",
        "/STEAM_APP_ID.1063730.json",
        &[("If-None-Match", " * ")],
        None,
    );
    assert_eq!(star.status, 304);
}

#[test]
fn cms_has_etag_and_is_not_channel() {
    let tmp = TempDir::new("cms");
    let server = start_gateway(gateway_config(&tmp));
    let port = server.addr().port();
    let channel = get(port, "/STEAM_APP_ID.1063730.json");
    for path in [
        "/newsstories/STEAM_APP_ID.1063730/metadata.json",
        "/marketingtiles/STEAM_APP_ID.1063730/metadata.json",
        "/motd/worlds_STEAM_APP_ID.1063730.json",
    ] {
        let response = get(port, path);
        assert_eq!(response.status, 200, "{path}");
        assert!(response.header("ETag").is_some(), "{path}");
        assert_ne!(response.body, channel.body, "{path}");
        assert_ne!(response.header("ETag"), channel.header("ETag"), "{path}");
    }
}

#[test]
fn unknown_get_and_post_go_to_discovery() {
    let tmp = TempDir::new("unknown");
    let server = start_gateway(gateway_config(&tmp));
    let port = server.addr().port();
    let response = get(port, "/prod/some/unknown/route");
    assert_eq!(response.status, 404);
    let doc = response.json();
    assert_eq!(doc["ok"], Value::Bool(false));
    assert_eq!(doc["error"], Value::String("unknown-path".to_owned()));
    assert_eq!(
        doc["path"],
        Value::String("/prod/some/unknown/route".to_owned())
    );
    let first_n = doc["n"].as_u64().unwrap_or(0);
    let post_response = http_request(
        port,
        "POST",
        "/prod/some/future/endpoint",
        &[("Content-Type", "application/json")],
        Some(br#"{"hello":"azoth"}"#),
    );
    assert_eq!(post_response.status, 404);
    let doc = post_response.json();
    assert_eq!(doc["error"], Value::String("unknown-path".to_owned()));
    assert_eq!(doc["n"].as_u64().unwrap_or(0), first_n + 1);
}

#[test]
fn credentials_omni_mock() {
    let tmp = TempDir::new("credentials");
    let server = start_gateway(gateway_config(&tmp));
    let port = server.addr().port();
    for (method, body) in [("GET", None), ("POST", Some(&b"{}"[..]))] {
        let response = http_request(
            port,
            method,
            "/prod/credentials/omni",
            &[("Content-Type", "application/json")],
            body,
        );
        assert_eq!(response.status, 200);
        let doc = response.json();
        assert!(
            doc["accessKeyId"]
                .as_str()
                .is_some_and(|v| v.starts_with("ASIA"))
        );
        assert!(doc.get("secretAccessKey").is_some());
        assert!(doc.get("sessionToken").is_some());
        assert!(
            doc["expiration"]
                .as_i64()
                .is_some_and(|v| v > 1_600_000_000)
        );
        assert_eq!(doc["region"], Value::String("us-east-1".to_owned()));
        assert_eq!(doc["personaId"], Value::String(AZOTH_PERSONA.to_owned()));
        assert!(
            doc["AccessKeyId"]
                .as_str()
                .is_some_and(|v| v.starts_with("ASIA"))
        );
        assert!(doc.get("SecretKey").is_some());
    }
}

#[test]
fn s3_remote_config_sizes_security_and_agid() {
    let tmp = TempDir::new("s3");
    let server = start_gateway(gateway_config(&tmp));
    let port = server.addr().port();
    for (path, size) in [
        (
            "/applications/public/configuration-sets/ProductId/STEAM_APP_ID.1063730/versionless",
            190usize,
        ),
        (
            "/applications/publicGameplay/configuration-sets/CognitoId/x/versionless",
            5887,
        ),
    ] {
        let response = get(port, path);
        assert_eq!(response.status, 200);
        assert!(response.body.len() >= size);
        let doc = response.json();
        assert_eq!(doc["enable-anticheat"], Value::Bool(false));
    }
    let path = format!(
        "/applications/publicGameplay/configuration-sets/WorldId/{WORLD_ID}/6031%3B6004151"
    );
    let doc = get(port, &path).json();
    assert_eq!(doc["game-security"]["enable-anticheat"], Value::Bool(false));
    assert_eq!(doc["enable-anticheat"], Value::Bool(false));
    assert_eq!(doc["game-security.enable-anticheat"], Value::Bool(false));
    assert_eq!(
        doc["javelin.enable-agid-account-linking"],
        Value::Bool(false)
    );
    assert_eq!(doc["azoth"], Value::Bool(true));
}

#[test]
fn omni_tokens_mock() {
    let tmp = TempDir::new("tokens");
    let server = start_gateway(gateway_config(&tmp));
    let response = http_request(
        server.addr().port(),
        "POST",
        "/games/new-world/tokens",
        &[("Content-Type", "application/json")],
        Some(br#"{"platformIdentityType":"steam"}"#),
    );
    assert_eq!(response.status, 200);
    let doc = response.json();
    let access = doc["accessToken"].as_str().expect("accessToken");
    let fallback = doc["fallbackToken"].as_str().expect("fallbackToken");
    assert_eq!(access.matches('.').count(), 2);
    assert_eq!(fallback.matches('.').count(), 2);
    assert!(doc["expiresIn"].as_i64().is_some());
    assert!(doc.get("limitedUseToken").is_some());
    assert!(doc.get("isNewAccount").is_some());
    assert_eq!(doc["region"], Value::String("us-east-1".to_owned()));
    let platform = &doc["platformAccount"];
    assert_eq!(platform["identityType"], Value::String("steam".to_owned()));
    assert!(platform.get("ageGroup").is_some());
    assert_eq!(
        platform["personaId"],
        Value::String(AZOTH_PERSONA.to_owned())
    );
    assert_eq!(
        platform["identityId"],
        Value::String(AZOTH_STEAM_ID.to_owned())
    );
    let account = &doc["account"];
    assert_eq!(account["type"], Value::String("full".to_owned()));
    assert_eq!(
        account["personaId"],
        Value::String(AZOTH_PERSONA.to_owned())
    );
}

#[test]
fn getlogininfo_mock_shape() {
    let tmp = TempDir::new("getlogininfo");
    let server = start_gateway(gateway_config(&tmp));
    let world = first_world();
    let response = get(server.addr().port(), "/prod/game/getlogininfo/jwt/omni");
    assert_eq!(response.status, 200);
    let doc = response.json();
    assert!(doc.get("worlds").is_some());
    assert!(doc.get("recommendedWorlds").is_some());
    let login_info = &doc["LoginInfoList"];
    assert!(login_info.is_object());
    let gate_world = &login_info["Worlds"][0];
    assert_eq!(gate_world["WorldName"], world["name"]);
    assert_eq!(gate_world["WorldStatus"], world["status"]);
    assert_eq!(
        gate_world["WorldType"],
        Value::String("OpenWorld".to_owned())
    );
    assert_eq!(gate_world["PublicStatusCode"], Value::from(0));
    let dropdown = &doc["worlds"][0];
    assert_eq!(dropdown["publicName"], world["displayName"]);
    assert_eq!(dropdown["status"], Value::from(1));
    assert!(dropdown.get("name").is_none());
    let character = &login_info["Characters"][0];
    assert_eq!(character["WorldId"], gate_world["WorldId"]);
    assert_eq!(
        character["Name"],
        world
            .get("characterName")
            .cloned()
            .unwrap_or_else(|| Value::from("Azoth_Dev"))
    );
    assert_eq!(
        character["CharacterId"],
        Value::String(everfall_identity::FIRST_CHARACTER_ID.to_owned())
    );
    assert_eq!(
        character["PersonaId"],
        Value::String(AZOTH_PERSONA.to_owned())
    );
}

#[test]
fn getlogininfo_region_scoped() {
    let tmp = TempDir::new("region");
    let server = start_gateway(gateway_config(&tmp));
    let port = server.addr().port();
    let fra = http_request(
        port,
        "GET",
        "/prod/game/getlogininfo/jwt/omni",
        &[("X-Forwarded-Host", "d1w0bfy6smo4d1.cloudfront.net")],
        None,
    )
    .json();
    let names: Vec<&str> = fra["worlds"]
        .as_array()
        .expect("worlds")
        .iter()
        .filter_map(|world| world["publicName"].as_str())
        .collect();
    assert_eq!(names, vec!["Everfall"]);
    assert_eq!(fra["LoginInfoList"]["Worlds"][0]["WorldName"], "everfall");
    assert_eq!(
        fra["LoginInfoList"]["Characters"][0]["WorldId"],
        fra["LoginInfoList"]["Worlds"][0]["WorldId"]
    );
    let iad = http_request(
        port,
        "GET",
        "/prod/game/getlogininfo/jwt/omni",
        &[("X-Forwarded-Host", "d2oeuvxi3kfsrw.cloudfront.net")],
        None,
    )
    .json();
    assert_eq!(iad["worlds"][0]["publicName"], "First Light");
    let all = get(port, "/prod/game/getlogininfo/jwt/omni").json();
    assert_eq!(all["worlds"].as_array().map_or(0, Vec::len), 5);
}

#[test]
fn getlogininfo_override_file() {
    let tmp = TempDir::new("override-getlogininfo");
    let server = start_gateway(gateway_config(&tmp));
    let override_path = tmp.path.join("discovery").join("getlogininfo.json");
    write_file(&override_path, b"{\"custom\":true}\n");
    let response = get(server.addr().port(), "/prod/game/getlogininfo/jwt/omni");
    assert_eq!(response.status, 200);
    assert_eq!(response.json(), json!({"custom": true}));
    fs::remove_file(override_path).expect("remove override");
}

#[test]
fn queue_v2_initial_and_refresh() {
    let tmp = TempDir::new("queue");
    let server = start_gateway(gateway_config(&tmp));
    let port = server.addr().port();
    let world = first_world();
    let initial = http_request(
        port,
        "POST",
        "/prod/game/login/queue/v2/enqueue",
        &[("Content-Type", "application/json")],
        Some(b"{}"),
    );
    assert_eq!(initial.status, 200);
    let doc = initial.json();
    let ticket = &doc["LoginQueueResponse"];
    let ticket_id = ticket["TicketId"].as_str().expect("TicketId");
    assert!(!ticket_id.is_empty());
    assert_eq!(
        ticket["Signature"],
        Value::String(format!("sig:{ticket_id}"))
    );
    assert_eq!(
        ticket["RepAddress"],
        Value::String("127.0.0.1:9000".to_owned())
    );
    assert_eq!(ticket["WorldName"], world["name"]);
    assert_eq!(ticket["WorldId"], world["id"]);
    assert_eq!(
        ticket["CharacterId"],
        Value::String(everfall_identity::FIRST_CHARACTER_ID.to_owned())
    );
    assert_eq!(ticket["PersonaId"], Value::String(AZOTH_PERSONA.to_owned()));
    assert_eq!(
        ticket["SteamUserId"],
        Value::String(AZOTH_STEAM_ID.to_owned())
    );
    assert_eq!(ticket["RefreshInterval"], Value::from(1));
    let refresh = get(
        port,
        "/prod/game/login/queue/v2/86ae8332-ed32-420e-985c-61011022847a/jwt/omni?tokenVersion=10",
    );
    let q = &refresh.json()["LoginQueueResponse"];
    assert_eq!(q["Position"], Value::from(0));
    assert_eq!(q["QueueName"], Value::String("eu-central-1".to_owned()));
    assert_eq!(
        q["Token"]["RepAddress"],
        Value::String("127.0.0.1:9000".to_owned())
    );
    assert!(
        q["Token"]["Signature"]
            .as_str()
            .is_some_and(|v| !v.is_empty())
    );
}

#[test]
fn queue_uses_the_requested_new_character_and_world() {
    let tmp = TempDir::new("queue-new-character");
    let server = start_gateway(gateway_config(&tmp));
    let port = server.addr().port();
    let new_id = "33333333-3333-4333-8333-333333333333";
    let old_id = everfall_identity::FIRST_CHARACTER_ID;
    let body = json!({
        "LoginQueueRequest": {
            "CharacterId": new_id,
            "ClientCapabilities": [],
            "IsTrialOwner": false,
            "SteamAppId": 1_063_730,
            "SteamAuthTicket": "ticket",
            "WorldId": "00000000-0000-4000-8000-000000000002"
        }
    });
    let bytes = json::dumps(&body).into_bytes();
    let initial = http_request(
        port,
        "POST",
        "/prod/game/login/queue/v2/jwt/omni?channelId=STEAM_APP_ID.1063730&tokenVersion=10",
        &[
            ("Content-Type", "application/json"),
            ("X-Forwarded-Host", "d1w0bfy6smo4d1.cloudfront.net"),
        ],
        Some(&bytes),
    );
    assert_eq!(initial.status, 200);
    let ticket = &initial.json()["LoginQueueResponse"];
    assert_eq!(ticket["CharacterId"], Value::String(new_id.to_owned()));
    assert_ne!(ticket["CharacterId"], Value::String(old_id.to_owned()));
    assert_eq!(
        ticket["WorldId"],
        Value::String("00000000-0000-4000-8000-000000000002".to_owned())
    );
    assert_eq!(ticket["WorldName"], Value::String("windsward".to_owned()));
    let ticket_id = ticket["TicketId"].as_str().expect("TicketId").to_owned();
    let refresh = http_request(
        port,
        "POST",
        &format!("/prod/game/login/queue/v2/{ticket_id}/jwt/omni?tokenVersion=10"),
        &[("Content-Type", "application/json")],
        Some(br#"{"ClientCapabilities":[]}"#),
    );
    let token = &refresh.json()["LoginQueueResponse"]["Token"];
    assert_eq!(token["CharacterId"], Value::String(new_id.to_owned()));
    assert_ne!(token["CharacterId"], Value::String(old_id.to_owned()));
    assert_eq!(
        token["WorldId"],
        Value::String("00000000-0000-4000-8000-000000000002".to_owned())
    );
    assert_eq!(token["WorldName"], Value::String("windsward".to_owned()));
}

#[test]
fn queue_without_a_requested_world_uses_the_gateways_region_world() {
    let tmp = TempDir::new("queue-region-world");
    let server = start_gateway(gateway_config(&tmp));
    let port = server.addr().port();
    let new_id = "33333333-3333-4333-8333-333333333333";
    let body = json!({
        "LoginQueueRequest": {
            "CharacterId": new_id,
            "ClientCapabilities": [],
            "IsTrialOwner": false,
            "SteamAppId": 1_063_730,
            "SteamAuthTicket": "ticket",
            "WorldId": ""
        }
    });
    let bytes = json::dumps(&body).into_bytes();
    let initial = http_request(
        port,
        "POST",
        "/prod/game/login/queue/v2/jwt/omni?channelId=STEAM_APP_ID.1063730&tokenVersion=10",
        &[
            ("Content-Type", "application/json"),
            ("X-Forwarded-Host", "d3bj4csovi1fe8.cloudfront.net"),
        ],
        Some(&bytes),
    );
    let ticket = &initial.json()["LoginQueueResponse"];
    assert_eq!(ticket["CharacterId"], Value::String(new_id.to_owned()));
    assert_eq!(
        ticket["WorldId"],
        Value::String("00000000-0000-4000-8000-000000000004".to_owned())
    );
    assert_eq!(
        ticket["WorldName"],
        Value::String("monarchs-bluffs".to_owned())
    );
}

#[test]
fn characters_list_and_validator() {
    let tmp = TempDir::new("characters");
    let server = start_gateway(gateway_config(&tmp));
    let port = server.addr().port();
    let response = get(port, "/characters");
    assert_eq!(response.status, 200);
    let doc = response.json();
    let list = doc.as_array().expect("list");
    assert_eq!(
        list[0]["characterId"],
        Value::String(everfall_identity::FIRST_CHARACTER_ID.to_owned())
    );
    assert!(list[0]["name"].as_str().is_some_and(|v| !v.is_empty()));
    assert_eq!(list[0]["worldId"], Value::String(WORLD_ID.to_owned()));
    let validator = get(port, "/characters/validator");
    assert_eq!(validator.status, 200);
    assert_eq!(validator.json()["valid"], Value::Bool(true));
    let validator_world = http_request(
        port,
        "POST",
        "/prod/game/worlds/00000000-0000-4000-8000-000000000004/characters/validator/jwt/omni?channelId=STEAM_APP_ID.1063730",
        &[("Content-Type", "application/json")],
        Some(br#"{"ValidateCharacterBody":{"Name":"NuevoDev"}}"#),
    );
    assert_eq!(validator_world.status, 200);
    assert_eq!(validator_world.json()["valid"], Value::Bool(true));
}

#[test]
fn create_persists_character_and_getlogininfo_lists_it() {
    let tmp = TempDir::new("characters-create");
    let config = gateway_config(&tmp);
    let server = start_gateway(config.clone());
    let port = server.addr().port();
    let body = json!({
        "CreateCharacterRequest": {
            "CharacterCreationParams": "e30=",
            "ClientCapabilities": [],
            "Name": "NuevoDev",
            "SkipFtue": false,
            "SteamAppId": 1_063_730,
            "SteamAuthTicket": "ticket"
        }
    });
    let bytes = json::dumps(&body).into_bytes();
    let create = http_request(
        port,
        "POST",
        "/prod/game/worlds/00000000-0000-4000-8000-000000000004/characters/jwt/omni?channelId=STEAM_APP_ID.1063730",
        &[("Content-Type", "application/json")],
        Some(&bytes),
    );
    assert_eq!(create.status, 200);
    let character = create.json()["Character"].clone();
    let new_id = character["CharacterId"]
        .as_str()
        .expect("CharacterId")
        .to_owned();
    assert_ne!(new_id, everfall_identity::FIRST_CHARACTER_ID);
    assert_eq!(character["Name"], Value::String("NuevoDev".to_owned()));
    assert_eq!(
        character["NormalizedName"],
        Value::String("nuevodev".to_owned())
    );
    assert_eq!(
        character["PersonaId"],
        Value::String(AZOTH_PERSONA.to_owned())
    );
    assert_eq!(
        character["WorldId"],
        Value::String("00000000-0000-4000-8000-000000000004".to_owned())
    );
    assert_eq!(character["FtueCompleted"], Value::Bool(false));
    assert_eq!(character["IsFreshStart"], Value::Bool(true));

    let login = get(port, "/prod/game/getlogininfo/jwt/omni").json();
    let list = login["LoginInfoList"]["Characters"]
        .as_array()
        .expect("Characters");
    assert_eq!(list.len(), 2);
    assert_eq!(
        list[0]["CharacterId"],
        Value::String(everfall_identity::FIRST_CHARACTER_ID.to_owned())
    );
    let stored = list
        .iter()
        .find(|character| character["CharacterId"] == Value::String(new_id.clone()))
        .expect("created character listed");
    assert_eq!(
        stored["WorldId"],
        Value::String("00000000-0000-4000-8000-000000000004".to_owned())
    );
    let list_route = get(port, "/characters").json();
    assert!(
        list_route
            .as_array()
            .expect("array")
            .iter()
            .any(|character| character["characterId"] == Value::String(new_id.clone()))
    );

    server.shutdown();
    let restarted = start_gateway(config);
    let login = get(restarted.addr().port(), "/prod/game/getlogininfo/jwt/omni").json();
    assert!(
        login["LoginInfoList"]["Characters"]
            .as_array()
            .expect("Characters")
            .iter()
            .any(|character| character["CharacterId"] == Value::String(new_id.clone()))
    );
}

#[test]
fn created_character_uses_its_own_world_in_the_queue_and_can_be_deleted() {
    let tmp = TempDir::new("characters-queue-world");
    let server = start_gateway(gateway_config(&tmp));
    let port = server.addr().port();
    let body = json!({
        "CreateCharacterRequest": {
            "Name": "NuevoDev",
            "SkipFtue": false
        }
    });
    let bytes = json::dumps(&body).into_bytes();
    let create = http_request(
        port,
        "POST",
        "/prod/game/worlds/00000000-0000-4000-8000-000000000004/characters/jwt/omni",
        &[("Content-Type", "application/json")],
        Some(&bytes),
    );
    let new_id = create.json()["Character"]["CharacterId"]
        .as_str()
        .expect("CharacterId")
        .to_owned();
    let queue_body = json!({
        "LoginQueueRequest": {
            "CharacterId": new_id,
            "ClientCapabilities": [],
            "IsTrialOwner": false,
            "SteamAppId": 1_063_730,
            "SteamAuthTicket": "ticket",
            "WorldId": ""
        }
    });
    let queue_bytes = json::dumps(&queue_body).into_bytes();
    let initial = http_request(
        port,
        "POST",
        "/prod/game/login/queue/v2/jwt/omni?channelId=STEAM_APP_ID.1063730&tokenVersion=10",
        &[
            ("Content-Type", "application/json"),
            ("X-Forwarded-Host", "d1w0bfy6smo4d1.cloudfront.net"),
        ],
        Some(&queue_bytes),
    );
    let ticket = &initial.json()["LoginQueueResponse"];
    assert_eq!(ticket["CharacterId"], Value::String(new_id.clone()));
    assert_eq!(
        ticket["WorldId"],
        Value::String("00000000-0000-4000-8000-000000000004".to_owned())
    );
    assert_eq!(
        ticket["WorldName"],
        Value::String("monarchs-bluffs".to_owned())
    );
    assert_eq!(ticket["PersonaId"], Value::String(AZOTH_PERSONA.to_owned()));
    let ticket_id = ticket["TicketId"].as_str().expect("TicketId").to_owned();
    let refresh = get(
        port,
        &format!("/prod/game/login/queue/v2/{ticket_id}/jwt/omni?tokenVersion=10"),
    );
    let token = &refresh.json()["LoginQueueResponse"]["Token"];
    assert_eq!(token["CharacterId"], Value::String(new_id.clone()));
    assert_eq!(
        token["WorldId"],
        Value::String("00000000-0000-4000-8000-000000000004".to_owned())
    );

    let delete = http_request(
        port,
        "DELETE",
        &format!("/prod/game/characters/{new_id}/jwt/omni"),
        &[],
        None,
    );
    assert_eq!(delete.status, 200);
    let login = get(port, "/prod/game/getlogininfo/jwt/omni").json();
    let list = login["LoginInfoList"]["Characters"]
        .as_array()
        .expect("Characters");
    assert_eq!(list.len(), 1);
    assert_eq!(
        list[0]["CharacterId"],
        Value::String(everfall_identity::FIRST_CHARACTER_ID.to_owned())
    );
}

#[test]
fn delete_removes_the_default_seed_and_keeps_it_gone_across_restart() {
    let tmp = TempDir::new("characters-delete-seed");
    let config = gateway_config(&tmp);
    let server = start_gateway(config.clone());
    let port = server.addr().port();
    let delete = http_request(
        port,
        "DELETE",
        &format!(
            "/prod/game/characters/{}/jwt/omni",
            everfall_identity::FIRST_CHARACTER_ID
        ),
        &[],
        None,
    );
    assert_eq!(delete.status, 200);
    let login = get(port, "/prod/game/getlogininfo/jwt/omni").json();
    assert!(
        login["LoginInfoList"]["Characters"]
            .as_array()
            .expect("Characters")
            .is_empty()
    );
    server.shutdown();
    let restarted = start_gateway(config);
    let login = get(restarted.addr().port(), "/prod/game/getlogininfo/jwt/omni").json();
    assert!(
        login["LoginInfoList"]["Characters"]
            .as_array()
            .expect("Characters")
            .is_empty()
    );
}

#[test]
fn motd_from_registry() {
    let tmp = TempDir::new("motd");
    let server = start_gateway(gateway_config(&tmp));
    let world = first_world();
    let response = get(
        server.addr().port(),
        "/motd/worlds_STEAM_APP_ID.1063730.json",
    );
    assert_eq!(response.status, 200);
    let doc = response.json();
    assert_eq!(
        doc["worlds"][WORLD_ID]["announcement"],
        Value::String(String::new())
    );
    let set_name = world["worldSet"].as_str().unwrap_or("");
    assert_eq!(doc["worldSets"][set_name]["setName"], world["displayName"]);
    assert_eq!(
        doc["globalAnnouncement"]["title"],
        Value::String(String::new())
    );
}

#[test]
fn channel_registry_display_name() {
    let tmp = TempDir::new("channel-name");
    let server = start_gateway(gateway_config(&tmp));
    let response = get(server.addr().port(), "/STEAM_APP_ID.1063730.json");
    assert_eq!(response.status, 200);
    let doc = response.json();
    assert_eq!(
        doc["fra-prod"]["displayName"],
        Value::String("EU Central".to_owned())
    );
    assert_eq!(
        doc["fra-prod"]["localizedName"],
        Value::String("EU Central".to_owned())
    );
    assert!(!String::from_utf8_lossy(&response.body).contains("@mm_"));
}

#[test]
fn images_dds_placeholder() {
    let tmp = TempDir::new("images");
    let server = start_gateway(gateway_config(&tmp));
    let response = get(server.addr().port(), "/images/newstile2.dds");
    assert_eq!(response.status, 200);
    assert_eq!(response.header("Content-Type"), Some("image/dds"));
    assert_eq!(&response.body[..4], b"DDS ");
    let size = u32::from_le_bytes([
        response.body[4],
        response.body[5],
        response.body[6],
        response.body[7],
    ]);
    assert_eq!(size, 124);
    assert_eq!(response.body.len(), 256 * 256 * 4 + 128);
}

#[test]
fn registry_override_hot_reload() {
    let tmp = TempDir::new("registry-override");
    let server = start_gateway(gateway_config(&tmp));
    let port = server.addr().port();
    let override_path = tmp.path.join("discovery").join("worlds.json");
    let custom = json!({
        "regions": [{
            "id": "azoth-1",
            "displayName": "Azoth-1",
            "awsRegion": "us-east-1",
            "status": "ACTIVE"
        }],
        "worlds": [{
            "id": WORLD_ID,
            "name": "azoth-1",
            "regionId": "azoth-1",
            "displayName": "Azoth-1",
            "worldSet": "Azoth",
            "status": "MAINTENANCE",
            "type": "eWorldType_OpenWorld",
            "maxPlayers": 500,
            "repAddress": "127.0.0.1:9000",
            "announcement": "Back at 21:00 UTC",
            "version": "1.0.0"
        }]
    });
    write_file(&override_path, json::dumps(&custom).as_bytes());
    let login = get(port, "/prod/game/getlogininfo/jwt/omni").json();
    let gate = &login["LoginInfoList"]["Worlds"][0];
    assert_eq!(gate["WorldStatus"], "MAINTENANCE");
    assert_eq!(gate["IsRecommended"], Value::Bool(false));
    assert_eq!(gate["WorldType"], "OpenWorld");
    let worlds = get(port, "/prod/game/worlds/list/jwt/omni").json();
    assert_eq!(worlds["worlds"][0]["status"], "MAINTENANCE");
    let motd = get(port, "/motd/worlds_STEAM_APP_ID.1063730.json").json();
    assert_eq!(
        motd["worlds"][WORLD_ID]["announcement"],
        "Back at 21:00 UTC"
    );
    let queue = get(port, "/prod/game/login/queue/v2/enqueue").json();
    assert_eq!(queue["LoginQueueResponse"]["WorldName"], "azoth-1");
    fs::remove_file(&override_path).expect("remove override");
    let login = get(port, "/prod/game/getlogininfo/jwt/omni").json();
    assert_eq!(login["LoginInfoList"]["Worlds"][0]["WorldStatus"], "ACTIVE");
    let motd = get(port, "/motd/worlds_STEAM_APP_ID.1063730.json").json();
    assert_eq!(motd["worlds"][WORLD_ID]["announcement"], "");
}

#[test]
fn platform_user_code_and_privacy_and_entitlements() {
    let tmp = TempDir::new("extras");
    let server = start_gateway(gateway_config(&tmp));
    let port = server.addr().port();
    let code = http_request(
        port,
        "POST",
        "/auth/platform/user/code",
        &[("Content-Type", "application/json")],
        Some(br#"{"token":"x","type":"ags"}"#),
    );
    assert_eq!(code.status, 200);
    assert_eq!(
        code.json(),
        json!({"code": "AZOTH-PRIVATE", "statusCode": 0})
    );
    let privacy = get(port, "/players/amzn1.x/games/new-world/privacy-settings").json();
    assert_eq!(privacy["PlayerId"], AZOTH_PERSONA);
    assert_eq!(privacy["settings"]["isMasterPlayer"], Value::Bool(true));
    let list = get(
        port,
        "/players/amzn1.developerPersonaId.fc906c07-42a2-2dd1-f59f-9c56cf4f212c/games/new-world/platforms/steam/entitlements",
    )
    .json();
    assert_eq!(list["lineItems"][0]["productId"], "STEAM_APP_ID.1063730");
    assert_eq!(list["lineItems"][0]["amount"], Value::from(1));
    let sync = http_request(
        port,
        "POST",
        "/players/amzn1.developerPersonaId.fc906c07-42a2-2dd1-f59f-9c56cf4f212c/games/new-world/platforms/steam/entitlements/sync",
        &[],
        Some(b"{}"),
    );
    assert_eq!(sync.body, b"{}\n");
    let worlds = get(port, "/prod/game/worlds/list/jwt/omni");
    assert_eq!(
        worlds.header("Content-Type"),
        Some("application/x-amz-json-1.1")
    );
}
