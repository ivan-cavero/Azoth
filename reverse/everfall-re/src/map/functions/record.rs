//! One row of the local function index: everything `map functions build`
//! learns about one zword sweep candidate. Kept at .azoth/client-map/
//! functions.jsonl (git-ignored: 612k rows do not belong in the repo).

use serde::{Deserialize, Serialize};

/// zword's own verdict on how well it decompiled the candidate. The sweep
/// that backs this index has no `unsupported` or `failed` candidate, so
/// those are not modelled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Status {
    Complete,
    Partial,
}

impl Status {
    pub(crate) fn parse(text: &str) -> Option<Self> {
        match text {
            "complete" => Some(Self::Complete),
            "partial" => Some(Self::Partial),
            _ => None,
        }
    }
}

/// One function candidate, classified. `va`/`end`/`callees` are hex text
/// (`0x...`), matching the `evidence`/`functions` address format `map put`
/// already uses, so an id built from `va` needs no reformatting.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct FunctionRecord {
    pub(crate) va: String,
    pub(crate) end: String,
    pub(crate) status: Status,
    /// Whether `.pdata` names this address a function start. A candidate
    /// with `pdata: false` is a mid-function candidate, a thunk, or a
    /// duplicate body zword found only through a direct call.
    pub(crate) pdata: bool,
    pub(crate) area: String,
    /// Why `area` was chosen: `string "..."`, `entry <id>`, `called by
    /// 0x...`, `calls 0x...`, `fan-in N callers`, or `no anchor`.
    pub(crate) reason: String,
    /// 1 (first) to 5 (last); see `map::priority`. A non-`pdata` candidate
    /// is always 5, regardless of `area`: it is not an independent function
    /// worth reviewing on its own.
    pub(crate) priority: u8,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) strings: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) callees: Vec<String>,
    pub(crate) callers: u32,
}

impl FunctionRecord {
    pub(crate) fn va(&self) -> Option<u64> {
        crate::map::functions::parse_va(&self.va)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_parses_the_two_outcomes_this_sweep_has() {
        assert_eq!(Status::parse("complete"), Some(Status::Complete));
        assert_eq!(Status::parse("partial"), Some(Status::Partial));
        assert_eq!(Status::parse("failed"), None);
    }
}
