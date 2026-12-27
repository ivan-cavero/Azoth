//! Coalesced Carrier acknowledgements that cover only received envelopes.

use std::collections::BTreeSet;

use everfall_wire::{
    CarrierError, Compression, Datagram, Envelope, MessageRecord, SM_CT_ACKS, SYSTEM_CHANNEL,
};

/// Bitmap flag prefix in an `SM_CT_ACKS` payload.
const BITMAP_FLAG: u8 = 0x80;
/// Continuous range flag prefix in an `SM_CT_ACKS` payload.
const RANGE_FLAG: u8 = 0x40;
/// Maximum bitmap width the flag's low seven bits can carry.
const MAX_BITMAP_BYTES: usize = 0x7f;
/// Maximum bits covered after `last` by one bitmap payload.
const MAX_BITMAP_SPAN: usize = MAX_BITMAP_BYTES * 8;
/// Maximum count in one continuous range the server decoder accepts (`span < 4096`).
const MAX_RANGE_COUNT: usize = 4096;

/// Pending received envelope sequences and the latest one seen.
#[derive(Debug, Default)]
pub(crate) struct AckSet {
    pending: BTreeSet<u16>,
    latest: Option<u16>,
}

impl AckSet {
    /// Record one received envelope sequence; duplicates are ignored.
    pub(crate) fn receive(&mut self, sequence: u16) {
        if !self.pending.insert(sequence) {
            return;
        }
        self.latest = Some(match self.latest {
            None => sequence,
            Some(latest) => {
                let delta = sequence.wrapping_sub(latest);
                if delta != 0 && delta < 0x8000 {
                    sequence
                } else {
                    latest
                }
            }
        });
    }

    /// Whether no received envelope is waiting for an acknowledgement.
    pub(crate) fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    /// Split the received sequences into payloads the server decoder accepts.
    ///
    /// Every returned payload acknowledges only received sequences and the union
    /// is exactly the pending set. Nothing is dropped; large spans become several
    /// ranges or bitmaps, one payload per datagram at the caller.
    pub(crate) fn drain_payloads(&mut self) -> Vec<Vec<u8>> {
        let pending = std::mem::take(&mut self.pending);
        let Some(latest) = self.latest else {
            return Vec::new();
        };
        if pending.is_empty() {
            return Vec::new();
        }
        let mut entries: Vec<(u16, u16)> = pending
            .into_iter()
            .map(|sequence| (latest.wrapping_sub(sequence), sequence))
            .collect();
        entries.sort_unstable_by_key(|(back, _)| *back);
        let mut payloads = Vec::new();
        let mut at = 0;
        while at < entries.len() {
            let start_back = u32::from(entries[at].0);
            let mut run = 1_usize;
            while at + run < entries.len() && run < MAX_RANGE_COUNT {
                let expected = start_back + run as u32;
                if u32::from(entries[at + run].0) == expected {
                    run += 1;
                } else {
                    break;
                }
            }
            if run > 1 {
                let last = entries[at].1;
                let first = entries[at + run - 1].1;
                let mut payload = Vec::with_capacity(6);
                payload.push(RANGE_FLAG);
                payload.extend_from_slice(&last.to_be_bytes());
                payload.extend_from_slice(&first.to_be_bytes());
                payload.push(SM_CT_ACKS);
                payloads.push(payload);
                at += run;
                continue;
            }
            let anchor_back = u32::from(entries[at].0);
            let mut end = at + 1;
            while end < entries.len()
                && u32::from(entries[end].0) - anchor_back <= MAX_BITMAP_SPAN as u32
            {
                end += 1;
            }
            let group = &entries[at..end];
            let last = group[0].1;
            let max_relative = u32::from(group[group.len() - 1].0) - anchor_back;
            let width = usize::try_from(max_relative)
                .unwrap_or(MAX_BITMAP_SPAN)
                .div_ceil(8);
            let mut bitmap = vec![0_u8; width];
            for (back, _) in group {
                let relative = u32::from(*back) - anchor_back;
                if relative == 0 {
                    continue;
                }
                let bit = usize::try_from(relative - 1).unwrap_or(0);
                if let Some(slot) = bitmap.get_mut(bit / 8) {
                    *slot |= 1 << (bit % 8);
                }
            }
            let flags = BITMAP_FLAG | bitmap.len() as u8;
            let mut payload = Vec::with_capacity(3 + bitmap.len() + 1);
            payload.push(flags);
            payload.extend_from_slice(&last.to_be_bytes());
            payload.extend_from_slice(&bitmap);
            payload.push(SM_CT_ACKS);
            payloads.push(payload);
            at = end;
        }
        payloads
    }
}

/// Build one `SM_CT_ACKS` datagram for one payload.
pub(crate) fn ack_datagram(envelope_seq: u16, payload: Vec<u8>) -> Result<Vec<u8>, CarrierError> {
    let record = MessageRecord::new(SYSTEM_CHANNEL, payload)
        .with_flags_override(0x20)
        .with_sequence(0)
        .with_reliable_sequence(0xFFFF);
    Datagram::new(
        Envelope::new(envelope_seq, Compression::Plaintext),
        vec![record],
    )
    .encode()
}

#[cfg(test)]
mod tests {
    use super::*;
    use everfall_wire::acknowledged_envelopes;

    fn decode_all(payloads: &[Vec<u8>]) -> Vec<u16> {
        let mut all = Vec::new();
        for payload in payloads {
            all.extend(acknowledged_envelopes(payload));
        }
        all
    }

    fn set(values: impl IntoIterator<Item = u16>) -> Vec<u16> {
        let mut values: Vec<u16> = values.into_iter().collect();
        values.sort_unstable();
        values.dedup();
        values
    }

    #[test]
    fn singleton_gap_pair_is_split_without_dropping() {
        let mut acks = AckSet::default();
        acks.receive(10);
        acks.receive(3000);
        let payloads = acks.drain_payloads();
        assert_eq!(payloads.len(), 2, "wide singleton gap needs two datagrams");
        assert_eq!(set(decode_all(&payloads)), vec![10, 3000]);
        assert!(acks.is_empty());
    }

    #[test]
    fn long_contiguous_range_splits_at_server_limit() {
        let mut acks = AckSet::default();
        for sequence in 0..=4097_u16 {
            acks.receive(sequence);
        }
        let payloads = acks.drain_payloads();
        assert_eq!(payloads.len(), 2, "4098 numbers exceed one 4096 range");
        assert_eq!(
            set(decode_all(&payloads)),
            (0..=4097_u16).collect::<Vec<_>>()
        );
    }

    #[test]
    fn sparse_set_wider_than_bitmap_is_covered_by_several_payloads() {
        let values = [1_u16, 300, 1000, 2000, 3000, 5000, 20_000];
        let mut acks = AckSet::default();
        for value in values {
            acks.receive(value);
        }
        let payloads = acks.drain_payloads();
        assert!(payloads.len() > 1, "span 19999 exceeds 127-byte bitmap");
        assert_eq!(set(decode_all(&payloads)), set(values));
        for payload in &payloads {
            if payload[0] & BITMAP_FLAG != 0 {
                let width = usize::from(payload[0] & 0x7f);
                assert!(width <= MAX_BITMAP_BYTES);
                assert_eq!(payload.len(), 3 + width + 1);
            } else {
                assert_eq!(payload[0], RANGE_FLAG);
            }
        }
    }

    #[test]
    fn duplicates_and_reorder_ack_once_with_server_decoder() {
        let mut acks = AckSet::default();
        for sequence in [12, 10, 12, 15, 10, 11] {
            acks.receive(sequence);
        }
        let payloads = acks.drain_payloads();
        let decoded = decode_all(&payloads);
        assert_eq!(set(decoded.clone()), vec![10, 11, 12, 15]);
        assert_eq!(decoded.len(), 4, "no duplicate acked: {decoded:?}");
    }

    #[test]
    fn wrap_across_u16_decodes_exactly_and_splits() {
        let mut acks = AckSet::default();
        for sequence in (0xfff0_u16..=0xffff).chain(0..=0x0010) {
            acks.receive(sequence);
        }
        let payloads = acks.drain_payloads();
        let expected = set((0xfff0_u16..=0xffff).chain(0..=0x0010));
        assert_eq!(set(decode_all(&payloads)), expected);
    }

    #[test]
    fn wrap_with_gap_does_not_ack_missing_number() {
        let mut acks = AckSet::default();
        for sequence in [0xffff, 1] {
            acks.receive(sequence);
        }
        let payloads = acks.drain_payloads();
        assert_eq!(set(decode_all(&payloads)), vec![1, 0xffff]);
    }

    #[test]
    fn a_gap_wider_than_bitmap_keeps_every_received_number() {
        let values = [10_u16, 12, 15, 3000, 3012, 10_000];
        let mut acks = AckSet::default();
        for value in values {
            acks.receive(value);
        }
        let payloads = acks.drain_payloads();
        assert!(payloads.len() >= 2);
        assert_eq!(set(decode_all(&payloads)), set(values));
    }
}
