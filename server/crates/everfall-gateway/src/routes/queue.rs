//! POST/GET /prod/game/login/queue/v2/... (Azoth-local mock).
//!
//! Ticket envelope RE'd by nw-private-server/first-light (Codex/Ghidra trace
//! 2026-04-19): the parser reads the top-level "LoginQueueResponse" key and then
//! PascalCase fields inside - the old flat {ticket, worldId, ...} object is
//! ignored ("No login ticket received"). Signature is the queue handoff gate
//! (FUN_14643d110 -> FUN_14114b200 compares the transformed token's leading
//! string field, which comes from Signature): an empty string never triggers the
//! next-stage handoff, so it must be non-empty. QueueName maps through the
//! client's @mm_loginservices_location_ table; the AWS region token parses.
//!
//! RepAddress points at the world server, `everfall-worldd`.
//! Override: <discovery_dir>/queue.json is served verbatim (no restart).

use std::collections::HashMap;
use std::fmt::{self, Write as _};
use std::path::Path;
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value, json};

use crate::character_store::CharacterStore;
use crate::identity::{
    AZOTH_STEAM_APP_ID, AZOTH_STEAM_ID, character_for_instance, persona_for_instance,
};
use crate::json;
use crate::registry::{Registry, load, queue_fields};
use crate::routes::characters::{character_field, override_character_records};
use crate::routes::override_bytes;
use crate::timefmt::unix_seconds;

pub(crate) const OVERRIDE_NAME: &str = "queue.json";

/// How long a login ticket is kept after it is issued.
///
/// Measured entry records: initial queue to V3 answer was at most about 2.2 s
/// (22:33:09Z -> 22:33:11.197Z in `run-20261225-new-character-id-live`;
/// 19:31:41Z -> 19:31:43.170Z in `run-20261225-new-character-prologue`), and
/// refresh to V3 about 1.2 s. 30 s is about 13x the slowest recorded entry and
/// still short enough for a single-use ticket.
pub(crate) const TICKET_TTL_SECS: i64 = 30;

/// Maximum ticket records kept in gateway memory.
const MAX_TICKETS: usize = 1024;

/// Which issue of a queue login a ticket id belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TicketKind {
    /// The id from the initial enqueue response.
    Initial,
    /// An id from a refresh response.
    Refreshed,
}

/// The ticket id's relation to a V3 session uuid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TicketMatch {
    Initial,
    Refreshed,
}

impl TicketMatch {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Initial => "initial",
            Self::Refreshed => "refreshed",
        }
    }
}

/// The identity bound to a ticket, returned to worldd.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TicketIdentityView {
    pub(crate) kind: TicketMatch,
    pub(crate) character_id: [u8; 16],
    pub(crate) world_id: [u8; 16],
}

/// Lookup result for a non-consuming compare; no ticket ids are exposed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LookupOutcome {
    Ok(TicketIdentityView),
    Unknown,
    Expired,
}

/// Single-use redeem result. A different worldd process may rebind an
/// unexpired chain after a worldd restart; the same process gets Reused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RedeemOutcome {
    Ok(TicketIdentityView),
    Unknown,
    Expired,
    Reused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TicketState {
    Active,
    Superseded,
}

/// What the client chose on the initial enqueue, kept for its ticket refresh.
#[derive(Debug, Clone)]
pub(crate) struct TicketIdentity {
    pub(crate) character_id: String,
    pub(crate) persona_id: String,
    pub(crate) rep: Value,
    pub(crate) world_id: Value,
    pub(crate) world_name: Value,
}

#[derive(Debug, Clone)]
struct TicketRecord {
    identity: TicketIdentity,
    issued_at: i64,
    expires_at: i64,
    kind: TicketKind,
    state: TicketState,
    chain: u64,
    redeemed_by: Option<u64>,
}

#[derive(Debug, Clone)]
struct StoredTicket {
    record: TicketRecord,
}

#[derive(Default)]
struct TicketStore {
    by_id: HashMap<String, StoredTicket>,
    next_chain: u64,
}

impl fmt::Debug for TicketStore {
    /// Redacted: the map keys are ticket ids, so show only the count.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TicketStore")
            .field("count", &self.by_id.len())
            .field("next_chain", &self.next_chain)
            .finish()
    }
}

impl TicketStore {
    fn prune(&mut self, now: i64) {
        self.by_id
            .retain(|_, ticket| now < ticket.record.expires_at);
    }

    /// Make room for one more ticket without dropping another player's active one.
    ///
    /// At MAX_TICKETS the oldest record of the same persona and character goes
    /// first (so one player issuing many tickets only evicts their own), then
    /// the oldest superseded record, then the oldest active record (which can be
    /// another player's only when MAX_TICKETS distinct active players overlap).
    fn make_room(&mut self, identity: &TicketIdentity, now: i64) {
        self.prune(now);
        while self.by_id.len() >= MAX_TICKETS {
            let same = |ticket: &StoredTicket| {
                ticket.record.identity.persona_id == identity.persona_id
                    && ticket.record.identity.character_id == identity.character_id
            };
            let oldest = |filter: &dyn Fn(&StoredTicket) -> bool| {
                self.by_id
                    .iter()
                    .filter(|(_, ticket)| filter(ticket))
                    .min_by_key(|(_, ticket)| (ticket.record.issued_at, ticket.record.chain))
                    .map(|(id, _)| id.clone())
            };
            let victim = oldest(&same)
                .or_else(|| oldest(&|ticket| ticket.record.state == TicketState::Superseded))
                .or_else(|| oldest(&|_| true));
            let Some(victim) = victim else {
                break;
            };
            self.by_id.remove(&victim);
        }
    }

    fn remember(
        &mut self,
        id: String,
        identity: TicketIdentity,
        kind: TicketKind,
        chain: u64,
        now: i64,
    ) {
        self.make_room(&identity, now);
        self.by_id.insert(
            id,
            StoredTicket {
                record: TicketRecord {
                    identity,
                    issued_at: now,
                    expires_at: now.saturating_add(TICKET_TTL_SECS),
                    kind,
                    state: TicketState::Active,
                    chain,
                    redeemed_by: None,
                },
            },
        );
    }
}

/// Issued tickets by id, so a refresh keeps the character and world of its enqueue.
#[derive(Default)]
pub(crate) struct QueueTickets {
    inner: Mutex<TicketStore>,
}

impl fmt::Debug for QueueTickets {
    /// Redacted: shows the count, never ticket ids.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("QueueTickets")
            .field("count", &self.lock().by_id.len())
            .finish()
    }
}

impl QueueTickets {
    fn lock(&self) -> std::sync::MutexGuard<'_, TicketStore> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(crate) fn issue_at(
        &self,
        identity: &TicketIdentity,
        kind: TicketKind,
        now: i64,
    ) -> Result<String, String> {
        let id = ticket_id()?;
        let mut store = self.lock();
        let chain = store.next_chain;
        store.next_chain = store.next_chain.saturating_add(1);
        store.remember(id.clone(), identity.clone(), kind, chain, now);
        Ok(id)
    }

    /// Issue the refreshed ticket for the chain of `previous_id`.
    ///
    /// The earlier id stays in the map as `Superseded` (still recognized for
    /// comparison until both expire); the refreshed id is the new active one.
    /// Returns `None` when `previous_id` is unknown or expired, so the caller
    /// can fall back to an initial issue.
    pub(crate) fn refresh_at(
        &self,
        previous_id: &str,
        now: i64,
    ) -> Result<Option<(String, TicketIdentity)>, String> {
        let mut store = self.lock();
        store.prune(now);
        let Some(previous) = store
            .by_id
            .get(previous_id)
            .map(|ticket| ticket.record.clone())
        else {
            return Ok(None);
        };
        for ticket in store.by_id.values_mut() {
            if ticket.record.chain == previous.chain && ticket.record.state == TicketState::Active {
                ticket.record.state = TicketState::Superseded;
            }
        }
        let id = ticket_id()?;
        store.remember(
            id.clone(),
            previous.identity.clone(),
            TicketKind::Refreshed,
            previous.chain,
            now,
        );
        if let Some(worldd) = previous.redeemed_by
            && let Some(ticket) = store.by_id.get_mut(&id)
        {
            ticket.record.redeemed_by = Some(worldd);
        }
        Ok(Some((id, previous.identity)))
    }

    /// Look up the identity bound to a ticket without consuming it.
    pub(crate) fn lookup_at(&self, ticket_id: &str, now: i64) -> LookupOutcome {
        let mut store = self.lock();
        let Some(record) = store
            .by_id
            .get(ticket_id)
            .map(|ticket| ticket.record.clone())
        else {
            return LookupOutcome::Unknown;
        };
        if now >= record.expires_at {
            store.by_id.remove(ticket_id);
            return LookupOutcome::Expired;
        }
        match identity_view(&record) {
            Some(view) => LookupOutcome::Ok(view),
            None => LookupOutcome::Unknown,
        }
    }

    /// Consume the ticket chain once for `worldd`. A different worldd process
    /// may rebind the same unexpired chain after a restart; the same process
    /// asking again gets `Reused`.
    pub(crate) fn redeem_at(&self, ticket_id: &str, worldd: u64, now: i64) -> RedeemOutcome {
        let mut store = self.lock();
        let Some(record) = store
            .by_id
            .get(ticket_id)
            .map(|ticket| ticket.record.clone())
        else {
            return RedeemOutcome::Unknown;
        };
        if now >= record.expires_at {
            store.by_id.remove(ticket_id);
            return RedeemOutcome::Expired;
        }
        if record.redeemed_by == Some(worldd) {
            return RedeemOutcome::Reused;
        }
        let Some(view) = identity_view(&record) else {
            return RedeemOutcome::Unknown;
        };
        for ticket in store.by_id.values_mut() {
            if ticket.record.chain == record.chain {
                ticket.record.redeemed_by = Some(worldd);
            }
        }
        RedeemOutcome::Ok(view)
    }

    #[cfg(test)]
    fn count(&self) -> usize {
        self.lock().by_id.len()
    }
}

fn uuid_bytes(value: &str) -> Option<[u8; 16]> {
    let hex: Vec<u8> = value
        .bytes()
        .filter(|byte| *byte != b'-')
        .map(|byte| match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            b'A'..=b'F' => Some(byte - b'A' + 10),
            _ => None,
        })
        .collect::<Option<Vec<u8>>>()?;
    if hex.len() != 32 {
        return None;
    }
    let mut bytes = [0_u8; 16];
    let (pairs, _) = hex.as_chunks::<2>();
    for (index, pair) in pairs.iter().enumerate() {
        bytes[index] = (pair[0] << 4) | pair[1];
    }
    Some(bytes)
}

fn identity_view(record: &TicketRecord) -> Option<TicketIdentityView> {
    Some(TicketIdentityView {
        kind: match record.kind {
            TicketKind::Initial => TicketMatch::Initial,
            TicketKind::Refreshed => TicketMatch::Refreshed,
        },
        character_id: uuid_bytes(&record.identity.character_id)?,
        world_id: uuid_bytes(record.identity.world_id.as_str()?)?,
    })
}

/// Dashed UUID v4-shaped ticket id filled from OpenSSL's cryptographic random generator.
fn ticket_id() -> Result<String, String> {
    let mut bytes = [0_u8; 16];
    everfall_net::random_bytes(&mut bytes).map_err(|error| error.to_string())?;
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let mut hex = String::with_capacity(32);
    for byte in bytes {
        let _ = write!(hex, "{byte:02x}");
    }
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    ))
}

// Refresh path carries the issued ticket: /prod/game/login/queue/v2/<id>/jwt/omni
fn refresh_ticket_id(path: &str) -> Option<&str> {
    let needle = "/queue/v2/";
    let mut cursor = 0;
    while let Some(relative) = path[cursor..].find(needle) {
        let pos = cursor + relative;
        let seg_start = pos + needle.len();
        if let Some(slash_rel) = path[seg_start..].find('/') {
            let slash = seg_start + slash_rel;
            if slash > seg_start && path[slash + 1..].starts_with("jwt") {
                return Some(&path[seg_start..slash]);
            }
        }
        cursor = pos + 1;
    }
    None
}

/// The inner request fields, tolerating both wrapped and bare JSON shapes.
fn request_fields(body: &[u8]) -> Option<Value> {
    let doc = json::parse_bytes(body)?;
    Some(doc.get("LoginQueueRequest").cloned().unwrap_or(doc))
}

fn request_string(fields: Option<&Value>, name: &str) -> Option<String> {
    fields
        .and_then(|value| value.get(name))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

fn stored_string(character: Option<&Value>, field: &str) -> Option<String> {
    character
        .and_then(|character| character.get(field))
        .and_then(Value::as_str)
        .map(str::to_owned)
}

/// Check that a queue request names a character that exists for the requesting
/// persona and fits the world, then return the identity the ticket carries.
///
/// The persona comes from `persona_for_instance(instance)`, where `instance`
/// may itself come from a client header or an unsigned JWT subject; see the
/// identity design document. This is consistency with what the gateway knows,
/// not proof of account ownership.
#[expect(
    clippy::too_many_arguments,
    reason = "request context plus the character sources and ticket identity"
)]
fn resolve_identity(
    discovery_dir: &Path,
    reg: &Registry,
    store: &CharacterStore,
    request_character: Option<&str>,
    request_world: Option<&str>,
    region_id: Option<&str>,
    instance: Option<i64>,
    rep_address: Option<&str>,
) -> Result<TicketIdentity, String> {
    let persona_id = persona_for_instance(instance);
    let seed_id = character_for_instance(instance);
    let character_id = request_character.unwrap_or(&seed_id).to_owned();
    let records = store.records();
    let deleted = records.deleted.iter().any(|id| id == &character_id);
    let override_records = override_character_records(discovery_dir);
    let override_record = override_records
        .iter()
        .find(|character| character_field(character, "CharacterId") == Some(character_id.as_str()));
    let stored_record = records.characters.iter().find(|character| {
        character.get("CharacterId").and_then(Value::as_str) == Some(character_id.as_str())
    });
    let (persona, world_choice) = if let Some(character) = override_record {
        let persona = character_field(character, "PersonaId").unwrap_or_default();
        let world = character_field(character, "WorldId");
        if !persona.is_empty() && persona != persona_id {
            return Err("persona-mismatch".to_owned());
        }
        if let (Some(requested), Some(character_world)) = (request_world, world)
            && requested != character_world
        {
            return Err("world-mismatch".to_owned());
        }
        (persona_id, world.map(str::to_owned))
    } else if deleted {
        return Err("deleted-character".to_owned());
    } else if let Some(character) = stored_record {
        let stored_persona = stored_string(Some(character), "PersonaId");
        let stored_world = stored_string(Some(character), "WorldId");
        if let Some(stored_persona) = stored_persona
            && stored_persona != persona_id
        {
            return Err("persona-mismatch".to_owned());
        }
        if let (Some(requested), Some(character_world)) = (request_world, stored_world.as_deref())
            && requested != character_world
        {
            return Err("world-mismatch".to_owned());
        }
        (
            persona_id,
            stored_world.or_else(|| request_world.map(str::to_owned)),
        )
    } else if character_id == seed_id {
        (persona_id, request_world.map(str::to_owned))
    } else {
        return Err("unknown-character".to_owned());
    };
    let (rep, world_id_value, world_name) =
        queue_fields(reg, world_choice.as_deref(), None, region_id, rep_address);
    let world_id = world_id_value.as_str().unwrap_or_default().to_owned();
    if let Some(choice) = world_choice
        && choice != world_id
    {
        return Err("world-mismatch".to_owned());
    }
    Ok(TicketIdentity {
        character_id,
        persona_id: persona,
        rep,
        world_id: Value::String(world_id),
        world_name,
    })
}

/// The login-ticket envelope (parser: FUN_1474e4f20 family).
fn ticket(identity: &TicketIdentity, ticket_id: &str, now: i64) -> Value {
    json!({
        "AccountAge": 0,
        "AccountIsLocked": false,
        "CharacterId": identity.character_id.clone(),
        "ClientCapabilities": "",
        "GenerateTime": now,
        "HostHash": "",
        "IsPermanentAppOwner": true,
        "IsTrialOwner": false,
        "IssueTime": now,
        "Location": "",
        "LocationGroupId": "",
        "LocationId": "",
        "PersonaId": identity.persona_id.clone(),
        "RepAddress": identity.rep.clone(),
        "Signature": format!("sig:{ticket_id}"), // handoff gate: must be non-empty
        "SteamAppId": AZOTH_STEAM_APP_ID,
        "SteamUserId": AZOTH_STEAM_ID,
        "TicketId": ticket_id,
        "TokenVersion": 10,
        "WorldId": identity.world_id.clone(),
        "WorldName": identity.world_name.clone(),
    })
}

/// Build the queue response, or name why the requested character/world is invalid.
///
/// # Errors
/// Returns a short reason when `CharacterId` is unknown or deleted, belongs to
/// another persona, or does not match the world.
#[expect(
    clippy::too_many_arguments,
    reason = "route context plus the request body and ticket store"
)]
pub(crate) fn queue_response(
    discovery_dir: &Path,
    path: &str,
    body: &[u8],
    region_id: Option<&str>,
    instance: Option<i64>,
    rep_address: Option<&str>,
    reg_cache: &Mutex<Option<Arc<Registry>>>,
    store: &CharacterStore,
    tickets: &QueueTickets,
) -> Result<Vec<u8>, String> {
    if let Some(bytes) = override_bytes(discovery_dir, OVERRIDE_NAME) {
        return Ok(bytes);
    }
    let reg = load(discovery_dir, reg_cache);
    let fields = request_fields(body);
    let request_character = request_string(fields.as_ref(), "CharacterId");
    let request_world = request_string(fields.as_ref(), "WorldId");
    let now = unix_seconds();
    let refresh_id = refresh_ticket_id(path).map(str::to_owned);
    if let Some(previous_id) = refresh_id.as_deref() {
        let refreshed = match tickets.refresh_at(previous_id, now) {
            Ok(Some(pair)) => Some(pair),
            Err(message) => return Err(message),
            Ok(None) => match resolve_identity(
                discovery_dir,
                &reg,
                store,
                request_character.as_deref(),
                request_world.as_deref(),
                region_id,
                instance,
                rep_address,
            ) {
                Ok(identity) => Some((
                    tickets.issue_at(&identity, TicketKind::Initial, now)?,
                    identity,
                )),
                Err(_) => None,
            },
        };
        if let Some((ticket_id, identity)) = refreshed {
            let ticket_doc = ticket(&identity, &ticket_id, now);
            let doc = json!({
                "LoginQueueResponse": {
                    "AllowQueueTransfer": false,
                    "EstimatedTime": 0,
                    "Position": 0,
                    "QueueName": "eu-central-1",
                    "RecommendedTransferWorldId": "",
                    "RefreshInterval": 15,
                    "TicketId": ticket_id,
                    "Token": ticket_doc,
                }
            });
            return Ok(format!("{}\n", json::dumps(&doc)).into_bytes());
        }
        return Err("unknown-ticket".to_owned());
    }
    let identity = resolve_identity(
        discovery_dir,
        &reg,
        store,
        request_character.as_deref(),
        request_world.as_deref(),
        region_id,
        instance,
        rep_address,
    )?;
    // Initial enqueue: issue a parseable ticket immediately (no real queue).
    // Without RefreshInterval the client waits 15 s before it asks for the ready envelope.
    let ticket_id = tickets.issue_at(&identity, TicketKind::Initial, now)?;
    let ticket_doc = ticket(&identity, &ticket_id, now);
    let mut inner = match ticket_doc {
        Value::Object(map) => map,
        _other => Map::new(),
    };
    inner.insert("RefreshInterval".to_owned(), Value::from(1));
    let doc = json!({ "LoginQueueResponse": Value::Object(inner) });
    Ok(format!("{}\n", json::dumps(&doc)).into_bytes())
}

pub(crate) fn is_queue_path(path: &str) -> bool {
    path.split_once('?')
        .map_or(path, |(before, _)| before)
        .contains("/prod/game/login/queue/v2")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity(character: &str, world: &str) -> TicketIdentity {
        TicketIdentity {
            character_id: character.to_owned(),
            persona_id: "persona".to_owned(),
            rep: Value::String("127.0.0.1:9000".to_owned()),
            world_id: Value::String(world.to_owned()),
            world_name: Value::String("w".to_owned()),
        }
    }

    const CHARACTER: &str = "11111111-1111-1111-1111-111111111111";
    const WORLD: &str = "00000000-0000-4000-8000-000000000001";

    fn view(character: &str, world: &str) -> TicketIdentityView {
        TicketIdentityView {
            kind: TicketMatch::Initial,
            character_id: uuid_bytes(character).expect("character"),
            world_id: uuid_bytes(world).expect("world"),
        }
    }

    #[test]
    fn ticket_id_is_cryptographic_uuid_v4_shaped_and_changes() {
        let first = ticket_id().expect("first id");
        let second = ticket_id().expect("second id");
        assert_eq!(first.len(), 36);
        assert_ne!(first, second);
        assert_eq!(first.as_bytes()[8], b'-');
        assert_eq!(first.as_bytes()[13], b'-');
        assert_eq!(first.as_bytes()[14], b'4');
        assert!(b"89ab".contains(&first.as_bytes()[19]));
    }

    #[test]
    fn refresh_keeps_chain_and_earlier_id_classified() {
        let tickets = QueueTickets::default();
        let id = identity(CHARACTER, WORLD);
        let initial = tickets
            .issue_at(&id, TicketKind::Initial, 100)
            .expect("initial");
        let (refreshed, _) = tickets
            .refresh_at(&initial, 101)
            .expect("refresh")
            .expect("known");
        assert_ne!(initial, refreshed);
        assert_eq!(
            tickets.lookup_at(&initial, 102),
            LookupOutcome::Ok(view(CHARACTER, WORLD))
        );
        assert_eq!(
            tickets.lookup_at(&refreshed, 102),
            LookupOutcome::Ok(TicketIdentityView {
                kind: TicketMatch::Refreshed,
                ..view(CHARACTER, WORLD)
            })
        );
        assert_eq!(tickets.count(), 2, "earlier id remains until expiry");
    }

    #[test]
    fn expired_tickets_are_removed_and_count_is_bounded() {
        let tickets = QueueTickets::default();
        let id = identity(CHARACTER, WORLD);
        let first = tickets
            .issue_at(&id, TicketKind::Initial, 100)
            .expect("ticket");
        assert_eq!(
            tickets.lookup_at(&first, 100 + TICKET_TTL_SECS),
            LookupOutcome::Expired
        );
        assert_eq!(tickets.count(), 0);
        for n in 0..=MAX_TICKETS {
            let offset = i64::try_from(n).unwrap_or(0);
            let _ = tickets.issue_at(&id, TicketKind::Initial, 200 + offset);
        }
        assert!(tickets.count() <= MAX_TICKETS);
    }

    #[test]
    fn redeem_consumes_chain_once_and_rebinds_only_to_another_worldd() {
        let tickets = QueueTickets::default();
        let id = identity(CHARACTER, WORLD);
        let initial = tickets
            .issue_at(&id, TicketKind::Initial, 100)
            .expect("initial");
        let (refreshed, _) = tickets
            .refresh_at(&initial, 101)
            .expect("refresh")
            .expect("known");
        assert_eq!(
            tickets.redeem_at(&refreshed, 7, 102),
            RedeemOutcome::Ok(TicketIdentityView {
                kind: TicketMatch::Refreshed,
                ..view(CHARACTER, WORLD)
            })
        );
        assert_eq!(tickets.redeem_at(&refreshed, 7, 102), RedeemOutcome::Reused);
        assert_eq!(tickets.redeem_at(&initial, 7, 102), RedeemOutcome::Reused);
        assert_eq!(
            tickets.redeem_at(&initial, 8, 103),
            RedeemOutcome::Ok(view(CHARACTER, WORLD)),
            "a restarted worldd rebinds an unexpired chain"
        );
        assert_eq!(
            tickets.redeem_at(&initial, 8, 100 + TICKET_TTL_SECS),
            RedeemOutcome::Expired
        );
        assert_eq!(tickets.redeem_at(&initial, 9, 104), RedeemOutcome::Unknown);
        assert_eq!(
            tickets.redeem_at("99999999-9999-4999-8999-999999999999", 7, 104),
            RedeemOutcome::Unknown
        );
    }

    const A_CHARACTER: &str = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
    const A_WORLD: &str = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb";
    const B_CHARACTER: &str = "cccccccc-cccc-4ccc-8ccc-cccccccccccc";
    const B_WORLD: &str = "dddddddd-dddd-4ddd-8ddd-dddddddddddd";

    #[test]
    fn many_tickets_for_one_player_keep_another_active_ticket() {
        let tickets = QueueTickets::default();
        let a = identity(A_CHARACTER, A_WORLD);
        let b = identity(B_CHARACTER, B_WORLD);
        let a_ticket = tickets.issue_at(&a, TicketKind::Initial, 100).expect("a");
        for _ in 0..=MAX_TICKETS {
            let _ = tickets.issue_at(&b, TicketKind::Initial, 100);
        }
        assert_eq!(tickets.count(), MAX_TICKETS, "same-player oldest evicted");
        assert_eq!(
            tickets.lookup_at(&a_ticket, 120),
            LookupOutcome::Ok(view(A_CHARACTER, A_WORLD))
        );
    }

    #[test]
    fn at_the_limit_a_new_distinct_player_evicts_the_oldest_active_record() {
        let tickets = QueueTickets::default();
        let mut issued = Vec::new();
        for n in 0..MAX_TICKETS {
            let character = format!("{n:08x}-0000-4000-8000-000000000000");
            let identity = identity(&character, WORLD);
            issued.push(
                tickets
                    .issue_at(&identity, TicketKind::Initial, 100)
                    .expect("ticket"),
            );
        }
        assert_eq!(tickets.count(), MAX_TICKETS);
        let extra_character = "ffffffff-ffff-4fff-8fff-ffffffffffff";
        let extra = tickets
            .issue_at(&identity(extra_character, WORLD), TicketKind::Initial, 100)
            .expect("extra");
        assert_eq!(tickets.count(), MAX_TICKETS, "oldest active evicted");
        assert_eq!(tickets.lookup_at(&issued[0], 120), LookupOutcome::Unknown);
        assert_eq!(
            tickets.lookup_at(&extra, 120),
            LookupOutcome::Ok(view(extra_character, WORLD))
        );
        assert_eq!(
            tickets.lookup_at(&issued[1], 120),
            LookupOutcome::Ok(view("00000001-0000-4000-8000-000000000000", WORLD))
        );
    }

    #[test]
    fn debug_does_not_show_ticket_ids() {
        let tickets = QueueTickets::default();
        let id = identity("character", "world");
        let ticket = tickets
            .issue_at(&id, TicketKind::Initial, 100)
            .expect("ticket");
        let shown = format!("{tickets:?}");
        assert!(shown.contains("count: 1"));
        assert!(!shown.contains(&ticket));
    }
}
