//! Progress, computed from the records and never typed by hand.

use std::collections::BTreeMap;
use std::fmt;

use serde::Serialize;

use crate::base::KnowledgeBase;
use crate::record::{Capability, Knowledge, PendingState, Server, Sha256};

/// Where the project stands.
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    /// Systems listed so far.
    pub systems: usize,
    /// Capabilities in those systems. Every percentage is over this number.
    pub capabilities: usize,
    /// Capabilities a person has checked. The others are a draft.
    pub reviewed: usize,
    /// Components named in the client.
    pub components: usize,
    /// Components that have a place in the dictionary.
    pub components_classified: usize,
    /// Capabilities that only the Python lab has.
    pub lab_only: usize,
    /// How many capabilities are in each state of knowledge.
    pub knowledge: Vec<StateCount<Knowledge>>,
    /// How many capabilities are in each state of the server.
    pub server: Vec<StateCount<Server>>,
    /// Findings written down.
    pub findings: usize,
    /// Runs written down.
    pub runs: usize,
    /// Pending items in each state.
    pub pending: BTreeMap<PendingState, usize>,
    /// Functions in each measured client build.
    pub functions: Vec<FunctionTotal>,
}

/// How many capabilities are in one state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct StateCount<S> {
    /// The state.
    pub state: S,
    /// How many are in it.
    pub count: usize,
}

/// How many functions one client build has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FunctionTotal {
    /// The client executable.
    pub build: Sha256,
    /// Its number of functions.
    pub total: u64,
}

impl KnowledgeBase {
    /// Counts every state.
    pub fn report(&self) -> Report {
        let capabilities: Vec<&Capability> = self
            .systems
            .values()
            .flat_map(|system| &system.capabilities)
            .collect();
        let knowledge: Vec<Knowledge> = capabilities.iter().map(|c| c.knowledge).collect();
        let server: Vec<Server> = capabilities.iter().map(|c| c.server).collect();
        let mut pending = BTreeMap::new();
        for item in self.pending.values() {
            *pending.entry(item.record.state).or_insert(0) += 1;
        }
        Report {
            systems: self.systems.len(),
            capabilities: capabilities.len(),
            reviewed: capabilities.iter().filter(|c| c.reviewed).count(),
            components: self.components.len(),
            components_classified: self.classified.len(),
            lab_only: capabilities.iter().filter(|c| c.lab).count(),
            knowledge: count(&Knowledge::ALL, &knowledge),
            server: count(&Server::ALL, &server),
            findings: self.findings.len(),
            runs: self.runs.len(),
            pending,
            functions: self
                .functions
                .builds
                .iter()
                .map(|build| FunctionTotal {
                    build: build.build.clone(),
                    total: build.functions,
                })
                .collect(),
        }
    }
}

fn count<S: Copy + PartialEq>(states: &[S], found: &[S]) -> Vec<StateCount<S>> {
    states
        .iter()
        .map(|&state| StateCount {
            state,
            count: found.iter().filter(|&&other| other == state).count(),
        })
        .collect()
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "{} systems, {} capabilities ({} checked by a person)",
            self.systems, self.capabilities, self.reviewed
        )?;
        writeln!(
            f,
            "{} of {} client components classified",
            self.components_classified, self.components
        )?;
        writeln!(
            f,
            "The percentages cover what is listed, and the list keeps growing."
        )?;
        write_states(f, "knowledge", &self.knowledge, self.capabilities)?;
        write_states(f, "server", &self.server, self.capabilities)?;
        writeln!(f, "\nlab only: {}", self.lab_only)?;
        writeln!(f, "findings: {}, runs: {}", self.findings, self.runs)?;
        for (state, count) in &self.pending {
            writeln!(f, "pending, {state:?}: {count}")?;
        }
        for build in &self.functions {
            let short = &build.build.as_str()[..8];
            writeln!(f, "functions in client {short}: {}", build.total)?;
        }
        Ok(())
    }
}

fn write_states<S: fmt::Debug>(
    f: &mut fmt::Formatter<'_>,
    title: &str,
    states: &[StateCount<S>],
    total: usize,
) -> fmt::Result {
    writeln!(f, "\n{title}")?;
    for StateCount { state, count } in states {
        let per_mille = (count * 1000 + total / 2).checked_div(total).unwrap_or(0);
        let name = format!("{state:?}");
        let (whole, tenth) = (per_mille / 10, per_mille % 10);
        writeln!(f, "  {name:<12}{count:>4}  {whole:>3}.{tenth}%")?;
    }
    Ok(())
}
