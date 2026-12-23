//! Counting that remembers which key came first, so ties print in a stable order.

use std::collections::HashMap;
use std::hash::Hash;

#[derive(Debug)]
pub(crate) struct Tally<K> {
    entries: Vec<(K, usize)>,
    slots: HashMap<K, usize>,
}

impl<K> Default for Tally<K> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            slots: HashMap::new(),
        }
    }
}

impl<K: Hash + Eq + Clone> Tally<K> {
    pub(crate) fn add(&mut self, key: &K, count: usize) {
        if let Some(&at) = self.slots.get(key) {
            self.entries[at].1 += count;
        } else {
            self.slots.insert(key.clone(), self.entries.len());
            self.entries.push((key.clone(), count));
        }
    }

    pub(crate) fn get(&self, key: &K) -> usize {
        self.slots.get(key).map_or(0, |&at| self.entries[at].1)
    }

    pub(crate) fn entries(&self) -> &[(K, usize)] {
        &self.entries
    }

    /// Largest count first; equal counts in the order first seen.
    pub(crate) fn most_common(&self) -> Vec<(K, usize)> {
        let mut sorted = self.entries.clone();
        sorted.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        sorted
    }

    pub(crate) fn total(&self) -> usize {
        self.entries.iter().map(|(_, count)| count).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ties_keep_first_seen_order() {
        let mut tally = Tally::default();
        for key in [3, 1, 2, 2, 1] {
            tally.add(&key, 1);
        }
        assert_eq!(tally.most_common(), [(1, 2), (2, 2), (3, 1)]);
        assert_eq!((tally.get(&9), tally.total()), (0, 5));
    }
}
