//! One row of notes.jsonl: what is known about one entry, written only
//! through 'map put'.

use serde::{Deserialize, Serialize};

/// What is stored about one entry's readiness. There is no 'unseen' variant:
/// an id with no row in notes.jsonl is unseen, and 'proven' is never accepted
/// from an agent's submission (see `map::put::validate`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum State {
    /// One pass explained it.
    Read,
    /// A second, independent pass agreed.
    Checked,
    /// A finding, card or run proves it. Only 'map build' writes this state.
    Proven,
}

/// One function the note names, with its role in understanding the entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct FunctionRef {
    pub(crate) va: String,
    pub(crate) role: String,
}

/// One piece of evidence: an address and a short quote that must appear
/// there, checked by `map::quotes` before the note is stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Evidence {
    pub(crate) va: String,
    pub(crate) quote: String,
}

/// One model's verdict on a note, recorded by a check pass or a review.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Pass {
    pub(crate) model: String,
    pub(crate) date: String,
    pub(crate) verdict: String,
}

/// What is known about one entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Note {
    pub(crate) id: String,
    pub(crate) state: State,
    pub(crate) what: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) known: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) unknown: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) children: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) functions: Vec<FunctionRef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) evidence: Vec<Evidence>,
    pub(crate) server: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) passes: Vec<Pass>,
}

impl Note {
    /// 'checked' or 'proven', with nothing left unknown.
    pub(crate) fn understood(&self) -> bool {
        matches!(self.state, State::Checked | State::Proven) && self.unknown.is_empty()
    }

    /// How many disagreement pairs a check pass has recorded (see `map::put`).
    /// Each disagreement appends two 'disagreement: ...' lines to 'unknown'.
    pub(crate) fn disagreements(&self) -> usize {
        self.unknown
            .iter()
            .filter(|line| line.starts_with("disagreement: "))
            .count()
            / 2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(state: State, unknown: &[&str]) -> Note {
        Note {
            id: "wire:1".into(),
            state,
            what: "text".into(),
            known: vec![],
            unknown: unknown.iter().map(|s| (*s).to_owned()).collect(),
            children: vec![],
            functions: vec![],
            evidence: vec![],
            server: None,
            passes: vec![],
        }
    }

    #[test]
    fn understood_needs_a_second_pass_and_no_open_questions() {
        assert!(!note(State::Read, &[]).understood());
        assert!(note(State::Checked, &[]).understood());
        assert!(note(State::Proven, &[]).understood());
        assert!(!note(State::Checked, &["still open"]).understood());
    }

    #[test]
    fn counts_disagreement_pairs() {
        let n = note(
            State::Read,
            &[
                "disagreement: a",
                "disagreement: b",
                "disagreement: c",
                "disagreement: d",
            ],
        );
        assert_eq!(n.disagreements(), 2);
    }
}
