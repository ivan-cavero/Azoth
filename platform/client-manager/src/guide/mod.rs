//! Closed-loop movement, named places and routes, meeting, ensuring and server place.
mod ensure;
mod meet;
mod place;
mod places;
mod walk;

pub(crate) use ensure::ensure_many;
pub(crate) use meet::meet;
pub(crate) use place::place_on_server;
pub(crate) use places::{
    PlaceMark, load_places, load_routes, places_json, resolve_place, routes_json,
};
pub(crate) use walk::{face, face_slot, go_via};
