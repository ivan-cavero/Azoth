//! The records themselves. A value that breaks its format cannot be built.

use std::collections::BTreeMap;
use std::ops::Range;

use serde::{Deserialize, Serialize};

/// Declares a text type that is validated once, when it is read.
macro_rules! checked_text {
    ($(#[$doc:meta])* $name:ident, $expected:literal, $check:expr) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(String);

        impl $name {
            /// The text as written in the record.
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl TryFrom<String> for $name {
            type Error = String;

            fn try_from(text: String) -> Result<Self, Self::Error> {
                let check: fn(&str) -> bool = $check;
                if check(&text) {
                    Ok(Self(text))
                } else {
                    Err(format!(concat!("{:?} is not ", $expected), text))
                }
            }
        }

        impl From<$name> for String {
            fn from(value: $name) -> Self {
                value.0
            }
        }
    };
}

checked_text!(
    /// The full SHA-256 of a binary.
    Sha256,
    "a full lowercase SHA-256",
    |text| text.len() == 64 && is_lower_hex(text)
);
checked_text!(
    /// A wire id or an address.
    Hex,
    "a lowercase hex number such as 0xf7f",
    |text| text
        .strip_prefix("0x")
        .is_some_and(|digits| !digits.is_empty() && is_lower_hex(digits))
);
checked_text!(
    /// A calendar day.
    Date,
    "a date such as 2026-12-22",
    is_date
);

fn is_lower_hex(text: &str) -> bool {
    text.bytes()
        .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_date(text: &str) -> bool {
    let bytes = text.as_bytes();
    let shaped = bytes.len() == 10
        && bytes.iter().enumerate().all(|(index, byte)| match index {
            4 | 7 => *byte == b'-',
            _ => byte.is_ascii_digit(),
        });
    if !shaped {
        return false;
    }
    let number = |range: Range<usize>| text[range].parse::<u32>().unwrap_or(0);
    let (year, month, day) = (number(0..4), number(5..7), number(8..10));
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let last_day = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=last_day).contains(&day)
}

/// Something we discovered.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Finding {
    /// `finding-` plus the file name.
    pub id: String,
    /// When it was found.
    pub date: Date,
    /// One sentence that states the fact.
    pub title: String,
    /// Whether it still holds.
    pub status: FindingStatus,
    /// The finding to read instead, when superseded.
    pub replaced_by: Option<String>,
    /// How we know.
    pub evidence: Vec<EvidenceKind>,
    /// The client builds it was read from. Empty when its text does not say.
    pub builds: Vec<Sha256>,
    /// Wire ids it is about.
    pub wires: Vec<Hex>,
    /// Client functions it is about.
    pub functions: Vec<Hex>,
    /// Cards it supports.
    pub cards: Vec<String>,
    /// Runs that produced it.
    pub runs: Vec<String>,
    /// Where it was written before the migration.
    pub source: Option<String>,
}

/// Whether a finding still holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FindingStatus {
    /// Nothing contradicts it.
    Current,
    /// The conclusion holds, a detail was wrong.
    Corrected,
    /// Another finding replaces it.
    Superseded,
}

/// How a finding is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EvidenceKind {
    /// Read from the client's code.
    Decompile,
    /// Read from captured traffic.
    Capture,
    /// Seen in a live client.
    Live,
    /// Two runs that differ in one thing.
    Ab,
    /// Read from the game's data files.
    StaticData,
    /// Deduced, not observed.
    Inference,
}

/// Something we tried.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Run {
    /// The file name, which is also the name of the local folder.
    pub id: String,
    /// When it ran.
    pub date: Date,
    /// The question it asked.
    pub title: String,
    /// The answer.
    pub result: RunResult,
    /// The installed client build.
    pub build: Sha256,
    /// Which client ran.
    pub client: Client,
    /// The server binary. Empty when nobody wrote it down.
    pub server: Option<Sha256>,
    /// Where its logs and photos are, on the machine that ran it.
    pub folder: String,
    /// Findings that came out of it.
    pub findings: Vec<String>,
}

/// The answer a run gave.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RunResult {
    /// Yes.
    Confirmed,
    /// No.
    Refuted,
    /// It ran, and the answer is not clear.
    Inconclusive,
    /// It could not answer.
    Failed,
}

/// The client a run used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Client {
    /// As shipped.
    Stock,
    /// The private copy with our patches.
    PrivatePatched,
}

/// Something left to do or to answer.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pending {
    /// `pending-` plus the file name.
    pub id: String,
    /// What has to be done or answered.
    pub title: String,
    /// The part of the project it belongs to.
    pub area: String,
    /// When it should be done.
    pub priority: Priority,
    /// Where it stands.
    pub state: PendingState,
    /// What it waits for, when blocked.
    pub blocked_by: Option<String>,
    /// The system it unblocks.
    pub system: Option<String>,
    /// Every place it was written down.
    pub sources: Vec<String>,
}

/// When a pending item should be done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Priority {
    /// The current goal needs it.
    Next,
    /// Useful, and nothing waits for it.
    Normal,
    /// Not worth starting yet.
    Later,
}

/// Where a pending item stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PendingState {
    /// Can be started.
    Open,
    /// Waits for something.
    Blocked,
    /// Finished, with evidence.
    Done,
    /// Will not be done.
    Dropped,
}

/// A part of the game.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct System {
    /// The file name.
    pub id: String,
    /// Its name.
    pub title: String,
    /// Why the game needs it.
    pub why: String,
    /// What the game does, one checkable thing each.
    pub capabilities: Vec<Capability>,
}

/// One thing the game does.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Capability {
    /// Unique inside its system.
    pub id: String,
    /// What the game does.
    pub title: String,
    /// How well we understand it.
    pub knowledge: Knowledge,
    /// How well the Rust server does it.
    pub server: Server,
    /// What proves both states.
    pub evidence: Vec<EvidenceRef>,
    /// What is still missing.
    pub missing: String,
    /// True when only the Python programs do it.
    #[serde(default)]
    pub lab: bool,
    /// True once a person has checked it. A new entry starts as a draft.
    #[serde(default)]
    pub reviewed: bool,
}

/// How well we understand something.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Knowledge {
    /// The game does it, we do not know how.
    None,
    /// We can name what is involved.
    Identified,
    /// We can read the data.
    Decoded,
    /// We know what each part means, and a live result agreed.
    Understood,
}

impl Knowledge {
    /// Every state, from least to most.
    pub const ALL: [Self; 4] = [
        Self::None,
        Self::Identified,
        Self::Decoded,
        Self::Understood,
    ];
}

/// How well the Rust server does something.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Server {
    /// Not at all.
    None,
    /// Some of it, or by replaying captured bytes.
    Partial,
    /// Yes, with tests.
    Implemented,
    /// Yes, and a real client confirmed it.
    Verified,
}

impl Server {
    /// Every state, from least to most.
    pub const ALL: [Self; 4] = [Self::None, Self::Partial, Self::Implemented, Self::Verified];
}

/// Points at the proof of a capability.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
#[serde(from = "String")]
pub enum EvidenceRef {
    /// `card:<uid>`
    Card(String),
    /// `finding:<id>`
    Finding(String),
    /// `run:<id>`
    Run(String),
    /// A path from the root of the repository.
    Path(String),
}

impl From<String> for EvidenceRef {
    fn from(text: String) -> Self {
        match text.split_once(':') {
            Some(("card", id)) => Self::Card(id.to_owned()),
            Some(("finding", id)) => Self::Finding(id.to_owned()),
            Some(("run", id)) => Self::Run(id.to_owned()),
            _ => Self::Path(text),
        }
    }
}

/// The names in the client's type registry.
#[derive(Debug, Clone, Deserialize)]
pub struct TypeRegistry {
    /// Every registered type.
    pub types: Vec<RegisteredType>,
}

/// One type the client registers.
#[derive(Debug, Clone, Deserialize)]
pub struct RegisteredType {
    /// Its name, when the binary has one.
    pub name: Option<String>,
}

impl RegisteredType {
    /// The component a facet message belongs to: `Mount` for
    /// `MountComponentServerFacet_SummonMount`.
    pub fn component(&self) -> Option<&str> {
        let name = self.name.as_deref()?;
        let end = ["ComponentServerFacet", "ComponentClientFacet"]
            .iter()
            .filter_map(|facet| name.find(facet))
            .min()?;
        name[..end]
            .rsplit("::")
            .next()
            .filter(|component| !component.is_empty())
    }
}

/// The totals of one day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    /// The day.
    pub date: Date,
    /// Systems listed.
    pub systems: usize,
    /// Capabilities listed.
    pub capabilities: usize,
    /// Capabilities a person has checked.
    pub reviewed: usize,
    /// Capabilities in each state of knowledge.
    pub knowledge: BTreeMap<Knowledge, usize>,
    /// Capabilities in each state of the server.
    pub server: BTreeMap<Server, usize>,
    /// Components in the client.
    pub components: usize,
    /// Components that have a place in the dictionary.
    pub components_classified: usize,
    /// Cards written down.
    pub cards: usize,
    /// Findings written down.
    pub findings: usize,
    /// Runs written down.
    pub runs: usize,
    /// Pending items that are not finished.
    pub pending: usize,
}

/// How many functions each client build has.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FunctionInventory {
    /// The measured builds.
    pub builds: Vec<MeasuredBuild>,
}

/// The size of one client build.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeasuredBuild {
    /// The client executable.
    pub build: Sha256,
    /// Its public version.
    pub version: String,
    /// When it was measured.
    pub measured: Date,
    /// How many functions it has.
    pub functions: u64,
    /// How many bytes of code they cover.
    pub code_bytes: u64,
    /// How it was measured, and what the number leaves out.
    pub method: String,
}
