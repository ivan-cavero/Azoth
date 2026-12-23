//! CMS (news / tiles). ETag is mandatory: the client crashes without it.
//!
//! Bodies are preloaded from research/schemas/live at startup; requests never
//! touch disk. MOTD is registry-driven and no longer loaded here. Unknown CMS
//! subpaths fall through to discovery (404).

use std::fs;
use std::path::Path;

use crate::etag::etag_for;

#[derive(Debug)]
pub(crate) struct CmsDoc {
    pub(crate) body: Vec<u8>,
    pub(crate) etag: String,
}

#[derive(Debug)]
pub(crate) struct CmsDocs {
    pub(crate) news: CmsDoc,
    pub(crate) tiles: CmsDoc,
}

impl CmsDocs {
    pub(crate) fn get(&self, key: &str) -> Option<&CmsDoc> {
        match key {
            "news" => Some(&self.news),
            "tiles" => Some(&self.tiles),
            _ => None,
        }
    }
}

#[expect(
    clippy::case_sensitive_file_extension_comparisons,
    reason = "Python str.endswith('.json') is case-sensitive; the extension check is wire routing"
)]
pub(crate) fn is_cms_path(path: &str) -> Option<&'static str> {
    let p = path.split_once('?').map_or(path, |(before, _)| before);
    if p.contains("newsstories") && p.ends_with("metadata.json") {
        return Some("news");
    }
    if p.contains("marketingtiles") && p.ends_with("metadata.json") {
        return Some("tiles");
    }
    if p.contains("/motd/") && p.ends_with(".json") {
        return Some("motd");
    }
    None
}

fn load_doc(schemas: &Path, file: &str) -> Result<CmsDoc, String> {
    let fp = schemas.join(file);
    let body = fs::read(&fp)
        .map_err(|error| format!("cms file unreadable: {} ({error})", fp.display()))?;
    let etag = etag_for(&body);
    Ok(CmsDoc { body, etag })
}

pub(crate) fn load_cms(schemas: &Path) -> Result<CmsDocs, String> {
    Ok(CmsDocs {
        news: load_doc(schemas, "cms_news.json")?,
        tiles: load_doc(schemas, "cms_tiles.json")?,
    })
}
