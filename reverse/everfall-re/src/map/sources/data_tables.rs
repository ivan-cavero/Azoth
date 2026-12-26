//! Data and config files listed by the pak inventory
//! (`research/derived/gamedata_listing.txt`): one path per line, names only.

use std::path::Path;

use crate::error::{Error, Result};
use crate::map::entry::{Entries, Entry, upsert};
use crate::map::kind::Kind;

const SOURCE_REF: &str = "source research/derived/gamedata_listing.txt";

pub(crate) fn build(derived: &Path, entries: &mut Entries) -> Result<()> {
    let path = derived.join("gamedata_listing.txt");
    let text = std::fs::read_to_string(&path)
        .map_err(|e| Error::new(format!("cannot read {}: {e}", path.display())))?;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut entry = Entry::new(Kind::DataTable, line, Some(line.to_owned()));
        entry.refs.push(SOURCE_REF.to_owned());
        upsert(entries, entry);
    }
    Ok(())
}
