//! Encode a supplied local-player snapshot. Typed coverage describes the codec;
//! it does not establish who chose the values in that snapshot.
//!
//! The measured objectives body has active objectives and task states. A
//! tracking correction carries counts, not identities, and cannot edit either.

use core::fmt;
use core::ops::Range;

use everfall_sim::Decision;
use everfall_wire::{
    Bundle, BundleError, FragmentExtent, FragmentPayload, LocalPlayerState, StateComponent,
    WireError, Writer, chunk_ranges,
};

/// Why a snapshot could not be assembled.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum EmitError {
    /// The local-player snapshot lacks the objectives component.
    MissingObjectives,
    /// Dropped request counts cannot specify a tracked-objective snapshot.
    UnsupportedTrackingCorrection,
    /// The bundle framing refused to decode or encode.
    Bundle(BundleError),
    /// A card's codec refused a value.
    Codec(WireError),
}

impl From<BundleError> for EmitError {
    fn from(source: BundleError) -> Self {
        Self::Bundle(source)
    }
}

impl From<WireError> for EmitError {
    fn from(source: WireError) -> Self {
        Self::Codec(source)
    }
}

impl fmt::Display for EmitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingObjectives => write!(f, "missing objectives component"),
            Self::UnsupportedTrackingCorrection => {
                write!(f, "cannot replicate tracking corrections from counts alone")
            }
            Self::Bundle(source) => write!(f, "bundle: {source}"),
            Self::Codec(source) => write!(f, "codec: {source}"),
        }
    }
}

impl std::error::Error for EmitError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Bundle(source) => Some(source),
            Self::Codec(source) => Some(source),
            _ => None,
        }
    }
}

/// A supplied snapshot ready for encoding.
#[derive(Debug, Clone, PartialEq)]
pub struct Emission {
    state: Bundle<LocalPlayerState>,
}

/// Preserve the supplied snapshot for accepted or rejected decisions.
///
/// # Errors
/// A tracking correction requires the resolved tracked IDs and a proven
/// mapping. The count alone must never remove an active objective.
pub fn emit(state: Bundle<LocalPlayerState>, decision: &Decision) -> Result<Emission, EmitError> {
    if matches!(decision, Decision::Corrected(_)) {
        return Err(EmitError::UnsupportedTrackingCorrection);
    }
    if state
        .components()
        .find_map(LocalPlayerState::objectives)
        .is_none()
    {
        return Err(EmitError::MissingObjectives);
    }
    Ok(Emission { state })
}

impl Emission {
    /// The supplied snapshot before encoding.
    pub const fn state(&self) -> &Bundle<LocalPlayerState> {
        &self.state
    }

    /// Payload bytes encoded through typed codecs, including recorded values.
    ///
    /// # Errors
    /// Returns [`EmitError`] when a component's card refuses to encode.
    pub fn typed_payload_bytes(&self) -> Result<usize, EmitError> {
        let mut typed = 0;
        for record in self.state.records() {
            for fragment in record.fragments() {
                if let FragmentPayload::Component(component) = fragment.payload() {
                    let mut body = Vec::new();
                    component.write_body(&mut Writer::new(&mut body))?;
                    typed += body.len();
                }
            }
        }
        Ok(typed)
    }

    /// Total fragment payload bytes the emission carries.
    ///
    /// # Errors
    /// Returns [`EmitError`] when a component's card refuses to encode.
    pub fn total_payload_bytes(&self) -> Result<usize, EmitError> {
        Ok(self
            .extents()?
            .iter()
            .map(|extent| extent.payload_len)
            .sum())
    }

    /// Fragments without typed codecs, as `(key, type, bytes)`.
    pub fn opaque_fragments(&self) -> Vec<(u64, u64, usize)> {
        let mut out = Vec::new();
        for record in self.state.records() {
            for fragment in record.fragments() {
                if let FragmentPayload::Unrecovered { type_index, run } = fragment.payload() {
                    out.push((fragment.key(), *type_index, run.len()));
                }
            }
        }
        out
    }

    /// The bytes, marker and prologue included.
    ///
    /// # Errors
    /// Returns [`EmitError`] when the framing refuses to encode the bundle.
    pub fn encode(&self) -> Result<Vec<u8>, EmitError> {
        self.state.encode().map_err(EmitError::from)
    }

    /// The fragment extents this emission's own bytes declare.
    ///
    /// A fragment has no length field, so decoding the emitted bytes needs the
    /// widths: each typed component states its own (its codec's body length), and
    /// an unrecovered fragment keeps the measured width of the run it carries.
    ///
    /// # Errors
    /// Returns [`EmitError`] when a component's card refuses to encode.
    pub fn extents(&self) -> Result<Vec<FragmentExtent>, EmitError> {
        let mut out = Vec::new();
        for record in self.state.records() {
            for fragment in record.fragments() {
                let (type_index, payload_len) = match fragment.payload() {
                    FragmentPayload::Component(component) => {
                        let mut body = Vec::new();
                        component.write_body(&mut Writer::new(&mut body))?;
                        (component.type_index(), body.len())
                    }
                    FragmentPayload::Unrecovered { type_index, run } => (*type_index, run.len()),
                };
                out.push(FragmentExtent {
                    key: fragment.key(),
                    type_index,
                    payload_len,
                });
            }
        }
        Ok(out)
    }

    /// The chunk offsets a transport would need to carry this emission.
    ///
    /// # Errors
    /// Returns [`EmitError`] when the framing refuses to encode the bundle.
    pub fn chunk_ranges(&self) -> Result<Vec<Range<usize>>, EmitError> {
        Ok(chunk_ranges(self.encode()?.len()))
    }
}
