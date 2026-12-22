//! The list of what is left, for reading in a terminal.

use std::fmt;

use crate::base::KnowledgeBase;
use crate::record::{Pending, PendingState, Priority};

/// Unfinished items, the most urgent first.
#[derive(Debug)]
pub struct PendingList<'base>(Vec<&'base Pending>);

impl KnowledgeBase {
    /// Everything that is open or blocked.
    pub fn pending_list(&self) -> PendingList<'_> {
        let mut items: Vec<&Pending> = self
            .pending
            .values()
            .map(|text| &text.record)
            .filter(|item| matches!(item.state, PendingState::Open | PendingState::Blocked))
            .collect();
        items.sort_by_key(|item| (item.priority, &item.area, &item.id));
        PendingList(items)
    }
}

impl fmt::Display for PendingList<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for priority in [Priority::Next, Priority::Normal, Priority::Later] {
            let items = || self.0.iter().filter(move |item| item.priority == priority);
            writeln!(f, "\n{priority:?}: {}", items().count())?;
            for item in items() {
                write!(f, "  {:<15}{}", item.area, item.title)?;
                if let Some(cause) = &item.blocked_by {
                    write!(f, " (blocked by {cause})")?;
                }
                writeln!(f, "\n  {:<15}{}", "", item.id)?;
            }
        }
        Ok(())
    }
}
