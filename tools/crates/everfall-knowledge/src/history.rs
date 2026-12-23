//! One dated line of totals per day, so progress can be drawn over time.

use std::collections::BTreeMap;
use std::fs;
use std::io;

use crate::base::{HISTORY, KnowledgeBase};
use crate::record::{Capability, Date, Knowledge, PendingState, Server, Snapshot};

/// What happened to the history.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recorded {
    /// The day has a line with the current totals.
    Saved,
    /// The totals are the same as in the last line, so there is no new one.
    Unchanged,
}

impl KnowledgeBase {
    /// The totals as they are now.
    pub fn snapshot(&self, date: Date) -> Snapshot {
        let capabilities: Vec<&Capability> = self
            .systems
            .values()
            .flat_map(|system| &system.capabilities)
            .collect();
        let mut knowledge: BTreeMap<_, _> = Knowledge::ALL.map(|state| (state, 0)).into();
        let mut server: BTreeMap<_, _> = Server::ALL.map(|state| (state, 0)).into();
        for capability in &capabilities {
            *knowledge.entry(capability.knowledge).or_default() += 1;
            *server.entry(capability.server).or_default() += 1;
        }
        let unfinished = [PendingState::Open, PendingState::Blocked];
        Snapshot {
            date,
            systems: self.systems.len(),
            capabilities: capabilities.len(),
            reviewed: capabilities.iter().filter(|c| c.reviewed).count(),
            knowledge,
            server,
            components: self.components.len(),
            components_classified: self.classified.len(),
            cards: self.cards.len(),
            findings: self.findings.len(),
            runs: self.runs.len(),
            pending: self
                .pending
                .values()
                .filter(|item| unfinished.contains(&item.record.state))
                .count(),
        }
    }

    /// Writes the totals of `date`, replacing the line of that day if it exists.
    ///
    /// # Errors
    ///
    /// Fails when `date` is older than the last line, or the file cannot be written.
    pub fn record(&mut self, date: Date) -> io::Result<Recorded> {
        let snapshot = self.snapshot(date);
        if let Some(last) = self.history.last() {
            if snapshot.date < last.date {
                let message = format!("the history already reaches {}", last.date.as_str());
                return Err(io::Error::new(io::ErrorKind::InvalidInput, message));
            }
            let same_totals = Snapshot {
                date: snapshot.date.clone(),
                ..last.clone()
            };
            if same_totals == snapshot {
                return Ok(Recorded::Unchanged);
            }
            if snapshot.date == last.date {
                self.history.pop();
            }
        }
        self.history.push(snapshot);
        let mut text = String::new();
        for line in &self.history {
            text.push_str(&serde_json::to_string(line)?);
            text.push('\n');
        }
        fs::write(self.root.join(HISTORY), text)?;
        Ok(Recorded::Saved)
    }
}
