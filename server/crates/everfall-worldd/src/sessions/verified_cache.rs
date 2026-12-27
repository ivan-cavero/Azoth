//! Bounded cache of the latest verified session UUID per (world, character).
//!
//! A verified UUID is kept for a reconnect shortly after its session ends, then
//! dropped. A newer verification for the same character replaces the older UUID,
//! and filling the cache evicts ended entries before connected ones.

use std::collections::HashMap;

use crate::identity::VerifiedCharacter;

/// How long a verified UUID stays usable after its session ends.
///
/// Measured reconnects: network cut closed at 10 s silence and reconnected
/// 2.1 s later; idle menu re-entry reconnected 62.8 s after close (and an old
/// ticket can return after the 30 s TTL). 90 s covers the longest measured
/// return with ~27 s margin and bounds a leaked UUID.
pub(crate) const VERIFIED_CACHE_TTL_MS: u64 = 90_000;

/// Maximum cached (world, character) entries.
pub(crate) const VERIFIED_CACHE_CAPACITY: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct CacheKey {
    world_id: [u8; 16],
    character_id: [u8; 16],
}

#[derive(Debug)]
struct CacheEntry {
    session_uuid: [u8; 16],
    verified: VerifiedCharacter,
    /// Session generation that produced this verification; a late older result
    /// does not replace a newer one.
    generation: u64,
    /// When no live peer held the session UUID; None while connected.
    ended_at_ms: Option<u64>,
    /// Insertion order, the fallback when every cached entry is connected.
    order: u64,
}

/// Latest verified UUID per (world, character), with a retention limit after
/// the session ends and a total entry cap.
#[derive(Debug)]
pub(crate) struct VerifiedCache {
    entries: HashMap<CacheKey, CacheEntry>,
    next_order: u64,
}

impl VerifiedCache {
    pub(crate) fn new() -> Self {
        Self {
            entries: HashMap::new(),
            next_order: 0,
        }
    }

    /// Drop entries whose session ended at least the retention limit ago, mark
    /// entries whose session just ended, and clear the ended marker for connected
    /// entries whose reconnect arrived inside the limit.
    pub(crate) fn sweep(&mut self, now_ms: u64, live: impl Fn([u8; 16]) -> bool) {
        self.entries.retain(|_, entry| {
            if entry
                .ended_at_ms
                .is_some_and(|ended| now_ms.saturating_sub(ended) >= VERIFIED_CACHE_TTL_MS)
            {
                return false;
            }
            if live(entry.session_uuid) {
                entry.ended_at_ms = None;
            } else if entry.ended_at_ms.is_none() {
                entry.ended_at_ms = Some(now_ms);
            }
            true
        });
    }

    /// Return the cached identity when the presented UUID is the latest verified
    /// one for (world, character) and has not outlived the retention limit.
    pub(crate) fn lookup(
        &mut self,
        session_uuid: [u8; 16],
        character_id: [u8; 16],
        world_id: Option<[u8; 16]>,
        now_ms: u64,
        live: impl Fn([u8; 16]) -> bool,
    ) -> Option<VerifiedCharacter> {
        self.sweep(now_ms, &live);
        let world_id = world_id?;
        let key = CacheKey {
            world_id,
            character_id,
        };
        let entry = self.entries.get_mut(&key)?;
        if entry.session_uuid != session_uuid
            || entry.verified.character_id() != character_id
            || entry.verified.world_id() != world_id
        {
            return None;
        }
        entry.ended_at_ms = None;
        Some(entry.verified)
    }

    /// Remember a successful verification as the latest UUID for its
    /// (world, character), ready for reconnects after this session ends.
    pub(crate) fn remember(
        &mut self,
        session_uuid: [u8; 16],
        verified: VerifiedCharacter,
        generation: u64,
        now_ms: u64,
        live: impl Fn([u8; 16]) -> bool,
    ) {
        self.sweep(now_ms, &live);
        let key = CacheKey {
            world_id: verified.world_id(),
            character_id: verified.character_id(),
        };
        if let Some(existing) = self.entries.get(&key)
            && existing.generation > generation
        {
            return;
        }
        if !self.entries.contains_key(&key) && self.entries.len() >= VERIFIED_CACHE_CAPACITY {
            // Evict only an ended entry; a connected player keeps its reconnect help.
            let victim = self
                .entries
                .iter()
                .filter(|(_, entry)| entry.ended_at_ms.is_some())
                .min_by_key(|(_, entry)| (entry.ended_at_ms.unwrap_or(0), entry.order))
                .map(|(key, _)| *key);
            let Some(victim) = victim else {
                return;
            };
            self.entries.remove(&victim);
        }
        let order = self.next_order;
        self.next_order = self.next_order.wrapping_add(1);
        self.entries.insert(
            key,
            CacheEntry {
                session_uuid,
                verified,
                generation,
                ended_at_ms: None,
                order,
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verified(character: u8, world: u8) -> VerifiedCharacter {
        VerifiedCharacter::for_test([character; 16], [world; 16])
    }

    #[test]
    fn old_uuid_is_rejected_while_newer_is_connected_or_disconnected() {
        let mut cache = VerifiedCache::new();
        let character = [0x44; 16];
        let world = [0x22; 16];
        let old = [1; 16];
        let new = [2; 16];
        let identity = verified(0x44, 0x22);
        cache.remember(old, identity, 1, 1_000, |_| true);
        cache.remember(new, identity, 2, 2_000, |uuid| uuid == new);
        cache.remember(old, identity, 1, 2_050, |_| false);

        assert_eq!(
            cache.lookup(old, character, Some(world), 2_100, |uuid| uuid == new),
            None,
            "old UUID while the owner is connected with a newer one"
        );
        cache.sweep(3_000, |_| false);
        assert_eq!(
            cache.lookup(old, character, Some(world), 3_100, |_| false),
            None,
            "old UUID after the owner disconnects, while the newer entry remains"
        );
        assert_eq!(
            cache.lookup(new, character, Some(world), 3_100, |uuid| uuid == new),
            Some(identity)
        );
    }

    #[test]
    fn reconnect_inside_retention_works_and_at_the_limit_drops() {
        let mut cache = VerifiedCache::new();
        let character = [0x44; 16];
        let world = [0x22; 16];
        let uuid = [7; 16];
        let identity = verified(0x44, 0x22);
        cache.remember(uuid, identity, 1, 1_000, |_| true);
        cache.sweep(2_000, |_| false);

        let inside = 2_000 + VERIFIED_CACHE_TTL_MS - 1;
        assert_eq!(
            cache.lookup(uuid, character, Some(world), inside, |value| value == uuid),
            Some(identity),
            "reconnect just inside the limit"
        );
        cache.sweep(5_000, |_| false);
        assert_eq!(
            cache.lookup(uuid, character, Some(world), 5_100, |value| value == uuid),
            Some(identity),
            "second reconnect inside the limit"
        );
        cache.sweep(8_000, |_| false);
        assert_eq!(
            cache.lookup(
                uuid,
                character,
                Some(world),
                8_000 + VERIFIED_CACHE_TTL_MS,
                |value| value == uuid
            ),
            None,
            "reconnect at the limit drops the entry"
        );
    }

    #[test]
    fn full_cache_keeps_a_connected_player() {
        let mut cache = VerifiedCache::new();
        let world = [9; 16];
        let connected_character = [0xAA; 16];
        let connected_uuid = [0xBB; 16];
        let connected = verified(0xAA, 9);
        let live = |uuid: [u8; 16]| uuid == connected_uuid;
        cache.remember(connected_uuid, connected, 1, 1_000, live);
        for n in 1..VERIFIED_CACHE_CAPACITY {
            let bytes = u128::from(n as u32).to_be_bytes();
            cache.remember(
                bytes,
                VerifiedCharacter::for_test(bytes, world),
                n as u64 + 1,
                1_000,
                live,
            );
        }
        cache.sweep(2_000, live);
        assert_eq!(cache.entries.len(), VERIFIED_CACHE_CAPACITY);

        let extra_uuid = [0xEE; 16];
        cache.remember(extra_uuid, verified(0, 9), 1_000, 3_000, live);
        assert_eq!(cache.entries.len(), VERIFIED_CACHE_CAPACITY);
        assert_eq!(
            cache.lookup(
                connected_uuid,
                connected_character,
                Some(world),
                3_000,
                live
            ),
            Some(connected),
            "the connected player was not the evicted entry"
        );
    }

    #[test]
    fn full_cache_of_connected_entries_refuses_new_entry_without_evicting() {
        let mut cache = VerifiedCache::new();
        let world = [9; 16];
        let mut first_uuid = [0u8; 16];
        for n in 1..=VERIFIED_CACHE_CAPACITY {
            let bytes = u128::from(n as u32).to_be_bytes();
            if n == 1 {
                first_uuid = bytes;
            }
            cache.remember(
                bytes,
                VerifiedCharacter::for_test(bytes, world),
                n as u64,
                1_000,
                |_| true,
            );
        }
        cache.sweep(2_000, |_| true);
        assert_eq!(cache.entries.len(), VERIFIED_CACHE_CAPACITY);
        let extra_uuid = [0xEE; 16];
        let extra_character = [0xEF; 16];
        cache.remember(
            extra_uuid,
            VerifiedCharacter::for_test(extra_character, world),
            1_000,
            3_000,
            |_| true,
        );
        assert_eq!(
            cache.entries.len(),
            VERIFIED_CACHE_CAPACITY,
            "refused, not evicted"
        );
        assert_eq!(
            cache.lookup(extra_uuid, extra_character, Some(world), 3_100, |_| true),
            None
        );
        assert!(
            cache
                .lookup(first_uuid, first_uuid, Some(world), 3_100, |_| true)
                .is_some(),
            "oldest connected entry remains"
        );
    }
}
