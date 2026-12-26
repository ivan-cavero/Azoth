//! Encode and decode the named fields of the Everfall wire protocol.
//!
//! `everfall-wire` turns named state into bytes and back. Every struct in
//! [`generated`] is one Atlas card: its fields are that card's `fields[]` under
//! the card's own names, and a raw byte run is an [`Opaque`] that carries its
//! Atlas id instead of a bare byte vector. A card that declares a two-level
//! presence mask gets a group/member structure instead of a flat struct, and a
//! card that names a nested record gets that record's generated type.
//!
//! [`state_bundle`] is the other half: the type-0x08 replicated-state envelope
//! that carries those cards as fragments. It is generic over
//! [`StateComponent`], so the assembly names no message, and a fragment whose
//! type payload is not recovered stays an [`Opaque`] run.
//!
//! [`carrier`] is the layer between a message and a datagram: the 4-byte
//! Carrier envelope and the run of message records it wraps, with their flags,
//! per-channel sequences and chunk counts. It is hand-written framing, like
//! [`framing`], and it never decompresses a compressed body; [`lz4`] is the
//! separate layer that turns a `0x81` block back into a record stream.
//!
//! [`system`] frames the Carrier's system-channel transport messages (the
//! connection-acceptance flight and its ACK), which the Atlas gives no card.
//!
//! The crate owns no game rules and no I/O: it never reads a file, opens a
//! socket, or plays back a recording. The record envelope (`00 01` then the
//! prefix-varint message type) is framing owned by [`framing`] and is never a
//! field.

mod action_list_input;
mod alc_pose;
mod carrier;
mod framing;
mod input_action;
mod input_frame;
mod lz4;
mod opaque;
mod registration_request;
mod state_bundle;
mod state_component;
mod system;
mod typed_message;

pub mod generated;
mod items;
mod remote_look;
mod weapon_in_hand;
mod world_height;

pub use items::{Item, ItemStack};
pub use remote_look::RemoteLook;
pub use weapon_in_hand::{WeaponInHand, WeaponSlot};
pub use world_height::{height_from_wire, height_to_wire};

pub use crate::action_list_input::{
    ACTION_LIST_INPUT_BODY_ID, ACTION_LIST_INPUT_WIRE_ID, ActionListInput, InputError,
    InputMovement, InputMovementSample, MOVEMENT_BLOCK_SIZE, MOVEMENT_BUFFER_MAX_SAMPLES,
    MOVEMENT_BUFFER_MAX_STEP, MOVEMENT_FRAME_OFFSET, MOVEMENT_MARKER, MOVEMENT_PITCH_OFFSET,
    MOVEMENT_X_OFFSET, MOVEMENT_Y_OFFSET, MOVEMENT_YAW_OFFSET, POSITION_MAX, POSITION_MIN,
    parse_action_list_input,
};
pub use crate::alc_pose::{PackedQuaternion, SequenceTime, SlayerLayer};
pub use crate::carrier::{
    CarrierError, Compression, Datagram, Envelope, MF_CHUNKS, MF_CONNECTING, MF_DATA_CHANNEL,
    MF_NO_LENGTH, MF_RELIABLE, MF_SEQUENTIAL_ID, MF_SEQUENTIAL_REL_ID, MessageRecord,
    decode_records, encode_records,
};
pub use crate::framing::{RECORD_TYPE_MARKER, Reader, WireError, Writer, typed_record};
pub use crate::input_action::{InputAction, InputActions};
pub use crate::input_frame::InputFrame;
pub use crate::lz4::{Lz4Error, decompress_block};
pub use crate::opaque::Opaque;
pub use crate::registration_request::{
    BuildTag, REGISTRATION_REQUEST_WIRE_ID, RegistrationRequest,
};
pub use crate::state_bundle::{
    Bundle, BundleError, CARRIER_HEADROOM, CHUNK_LIMIT, DATAGRAM_CEILING, Fragment, FragmentExtent,
    FragmentPayload, MAX_STOPPED_INTERESTS, PROLOGUE_HEAD, PROLOGUE_TAIL, Record,
    STATE_BUNDLE_TYPE, StateComponent, UNRECOVERED_FRAGMENT_PAYLOAD, chunk_ranges,
};
pub use crate::state_component::{
    LocalPlayerState, REMOTE_ACTOR_RECORD_ID, RemoteActorState, RemoteAlcState,
    SPAWN_BASELINE_EXTENTS, SpawnBaselineState, SpawnGdeMetadata, SpawnPlayerComponent,
};
pub use crate::system::{
    DEFAULT_WELCOME, SM_CLOCK_SYNC, SM_CONNECT_ACK, SM_CONNECT_REQUEST, SM_CT_ACKS, SM_DISCONNECT,
    SYSTEM_CHANNEL, acceptance_flight, acknowledged_envelopes, clock_sync, connect_request_welcome,
    ct_acks, is_connect_request,
};
pub use crate::typed_message::{
    MESSAGE_HEAD_LEN, TypedRequest, decode_typed_request, read_actor_frame,
};
