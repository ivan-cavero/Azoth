//! One file per inventory source, each inserting into the shared Entries
//! map so `map::build` can merge everything by id in one place.

pub(crate) mod cards;
pub(crate) mod data_tables;
pub(crate) mod facets;
pub(crate) mod field_tables;
pub(crate) mod functions;
pub(crate) mod reflected;
pub(crate) mod routes;
pub(crate) mod traits;
pub(crate) mod wire_and_type;
