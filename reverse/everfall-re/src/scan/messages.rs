//! Javelin message registry: message name, AZ GUID and wire type.
//!
//! The image holds `'XxxMsg'\0<dashed GUID>`; the wire carries the GUID's
//! position in the per-build type table.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::bytes::{GUID_LEN, find_all, guid_at, latin1};
use crate::pe::Pe;
use crate::typeindex;

const COMMENT: &str = "Every Javelin message type this client build ships, with its AZ type GUID and the wire type number that actually goes on the wire. Source: a scan of NewWorld.exe for the packed 'XxxMsg' name + dashed-GUID descriptor region, then each GUID resolved to its POSITION in the per-build type table (<private root>/runtime/typeindex.json; disk.py copies it from the install). The wire carries the table index, not the GUID, so this table is what turns a message name into bytes. Validated independently: all 12 previously-known movement-family wire types reproduce exactly. A null wire_type means the GUID is registered in the binary but absent from the type table, so it cannot be addressed on the wire. Regenerate on a client update with `everfall-re messages`.";

/// Wire types derived from captured bytes before this scan existed.
const KNOWN_MOVEMENT: [(&str, usize); 12] = [
    ("StartMovementCommunicationMsg", 0x2D6),
    ("AckMovementMsg", 0x2E3),
    ("CommitMovementMsg", 0x2E4),
    ("MoveActorMsg", 0x2C6),
    ("CheckMovementStatusMsg", 0x2EB),
    ("ReceivePlayerPositionClientMsg", 0x1078),
    ("MoveAnActorMsg", 0x54),
    ("AbortMovementMsg", 0x2E9),
    ("CancelMovementMsg", 0x14DE),
    ("MoveActorToHubMsg", 0x2CE),
    ("MovementTimeoutMsg", 0x2E0),
    ("ProcessDeferredMovementRequestsMsg", 0x2D3),
];

/// Order matters: the first family that matches wins.
const FAMILIES: [(&str, &[&str]); 5] = [
    (
        "movement",
        &[
            "MovementMsg",
            "MovementTimeoutMsg",
            "MoveActorMsg",
            "MoveActorToHubMsg",
            "MoveAnActorMsg",
            "StartMovementCommunicationMsg",
            "ReceivePlayerPositionClientMsg",
            "ProcessDeferredMovementRequestsMsg",
            "CrashMoveActorToHubMsg",
            "OnMoveCoordinatorChangedMsg",
        ],
    ),
    (
        "record_fragment",
        &[
            "FragmentUpdateMsg",
            "FragmentUpdatesMsg",
            "UpdateRecordsMsg",
            "RequestRecordsMsg",
            "ResetRecordMsg",
            "ConfirmRecordRequestMsg",
            "ConfirmRecordResponseMsg",
            "StartObservingFragmentMsg",
            "StopObservingFragmentMsg",
            "RegisterFragmentAccessMsg",
            "UnregisterFragmentAccessMsg",
            "NoFragmentsPresentMsg",
        ],
    ),
    (
        "actor_spawn",
        &[
            "SpawnActorsMsg",
            "ReceiveActorMsg",
            "SpawnRestoredSpatialActorMsg",
            "SpawnRestoredMonikerActorMsg",
            "OnTargetSpawnedMsg",
            "RequestSpawnTargetMsg",
            "ActorQueryMsg",
            "ConfigureTestActorsMsg",
            "CrashReceiveActorMsg",
            "OnActorMigratedMsg",
        ],
    ),
    (
        "session",
        &[
            "RegistrationRequestMsg",
            "RegistrationRequestV2Msg",
            "RegistrationRequestV3Msg",
            "RegistrationResponseMsg",
            "TimeSynchMsg",
            "SendClockSyncMsg",
            "PingRequestMsg",
            "PingResponseMsg",
            "ClientAliveMsg",
            "ClientConnectionMsg",
            "ClientDisconnectionMsg",
            "KickClientMsg",
            "KickClientFromRepMsg",
            "GoodbyeMsg",
            "InitMsg",
            "TargetInitMsg",
            "OnInitCompletedMessageMsg",
        ],
    ),
    (
        "hub_routing",
        &[
            "ReceiveHubInfoForActorsMsg",
            "ReceiveAllHubNamesMsg",
            "RequestHubInfoForActorsMsg",
            "RequestAllHubNamesMsg",
            "OnNewHubInfoMsg",
            "OnHubCrashMsg",
            "ExitPeeringMsg",
            "OnPeerChangedMsg",
            "VerifyPeersAckedStepUpdateMsg",
            "AckHubLifecycleStepUpdateMsg",
            "UpdateHubLifecycleStepMsg",
            "ContinueLifecycleStartupMsg",
        ],
    ),
];

#[derive(Serialize)]
pub(crate) struct Registry {
    #[serde(rename = "$comment")]
    comment: &'static str,
    pub(crate) build_sha256: String,
    type_table_entries: usize,
    pub(crate) messages: Vec<Message>,
}

#[derive(Serialize)]
pub(crate) struct Message {
    pub(crate) name: String,
    guid: String,
    pub(crate) wire_type: Option<usize>,
    family: &'static str,
}

fn family(name: &str) -> &'static str {
    FAMILIES
        .iter()
        .find(|(_, names)| {
            names
                .iter()
                .any(|c| name == *c || (c.len() > 6 && name.contains(c)))
        })
        .map_or("other", |(family, _)| family)
}

/// Name, one to ten NULs, dashed GUID. The first GUID of a name wins.
fn names(data: &[u8]) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    let mut consumed = 0;
    for msg in find_all(data, b"Msg\0") {
        let end = msg + 3;
        let guid = end + data[end..].iter().take(11).take_while(|&&b| b == 0).count();
        if msg < consumed || guid - end > 10 || !guid_at(data, guid) {
            continue;
        }
        // A letter, then 2 to 70 name bytes, then `Msg`.
        let floor = consumed.max(end.saturating_sub(74));
        let mut run = end;
        while run > floor && (data[run - 1].is_ascii_alphanumeric() || data[run - 1] == b'_') {
            run -= 1;
        }
        let start = (run..end.saturating_sub(5)).find(|&i| data[i].is_ascii_alphabetic());
        if let Some(start) = start {
            consumed = guid + GUID_LEN;
            found
                .entry(latin1(&data[start..end]))
                .or_insert_with(|| latin1(&data[guid..consumed]).to_ascii_lowercase());
        }
    }
    found
}

pub(crate) fn scan(pe: &Pe, table: &[String]) -> Registry {
    let positions = typeindex::positions(table);
    let messages = names(pe.data())
        .into_iter()
        .map(|(name, guid)| Message {
            wire_type: positions.get(typeindex::bare(&guid).as_str()).copied(),
            family: family(&name),
            name,
            guid,
        })
        .collect();
    Registry {
        comment: COMMENT,
        build_sha256: pe.sha256().to_owned(),
        type_table_entries: table.len(),
        messages,
    }
}

impl Registry {
    pub(crate) fn problems(&self) -> Vec<String> {
        KNOWN_MOVEMENT
            .iter()
            .filter_map(
                |&(name, wire)| match self.messages.iter().find(|m| m.name == name) {
                    None => Some(format!("{name}: missing from the scan")),
                    Some(m) if m.wire_type != Some(wire) => Some(format!(
                        "{name}: wire type {:?}, expected {wire:#x}",
                        m.wire_type
                    )),
                    Some(_) => None,
                },
            )
            .collect()
    }

    pub(crate) fn summary(&self) -> String {
        let resolved = self
            .messages
            .iter()
            .filter(|m| m.wire_type.is_some())
            .count();
        format!(
            "{resolved}/{} messages resolve to a wire type",
            self.messages.len()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pe::synthetic::pe;

    const A: &str = "0bcab3ac-6abb-4462-9253-44565e6bd8d8";

    #[test]
    fn pairs_names_with_guids_and_resolves_wire_types() {
        let text = format!(
            "\0MoveActorMsg\0\0{A}\0KickClientMsg\0{A}\0XMsg\0{A}\0TooFarMsg{}{A}\0",
            "\0".repeat(11)
        );
        let registry = scan(
            &pe(&[(".rdata", 0x1000, text.into_bytes())]),
            &[String::new(), typeindex::bare(A)],
        );
        let got: Vec<_> = registry
            .messages
            .iter()
            .map(|m| (m.name.as_str(), m.wire_type, m.family))
            .collect();
        assert_eq!(
            got,
            [
                ("KickClientMsg", Some(1), "session"),
                ("MoveActorMsg", Some(1), "movement")
            ]
        );
    }
}
