//! Classify `LyShine` UI assets directly from PAK central directories.
//!
//! UI lives under `lyshineui/` (canvas/luac/dds/other) plus `*.loc.xml`
//! localization files (loc). Measured 2026-11-01 on client
//! 1.460.6033.6024067: exactly 164 canvases, 1,100 luac scripts, 54,334 dds
//! sprites and 56,016 entries under lyshineui/. The source label
//! `state/cache/pak-index/pakindex.db` is kept in the record for schema
//! compatibility; the data now comes from the PAK central directories.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::error::Result;
use crate::pakindex;
use crate::paths;
use crate::pyjson::{self, Json};
use crate::util;

const UI_ROOT: &str = "lyshineui/";
const LOC_SUFFIX: &str = ".loc.xml";
const KINDS: [&str; 5] = ["canvas", "luac", "dds", "loc", "other"];
const SAMPLE_LIMIT: usize = 5;

/// Measured counts pinned by selftest.
pub(crate) const EXPECTED_CANVAS: u64 = 164;
/// Measured luac count.
pub(crate) const EXPECTED_LUAC: u64 = 1_100;
/// Measured dds count.
pub(crate) const EXPECTED_DDS: u64 = 54_334;
/// Measured total under lyshineui/.
pub(crate) const EXPECTED_LYSHINEUI: u64 = 56_016;

const RULES: [(&str, &str); 6] = [
    (
        "canvas",
        "path under lyshineui/ with extension .dynamicuicanvas",
    ),
    ("luac", "path under lyshineui/ with extension .luac"),
    ("dds", "path under lyshineui/ with extension .dds"),
    (
        "loc",
        "path ending in .loc.xml (localization text; outside lyshineui/)",
    ),
    (
        "other",
        "any other path under lyshineui/ (font, sprite, slice, video, ...)",
    ),
    (
        "excluded",
        "every path outside lyshineui/ that is not a .loc.xml",
    ),
];

/// One sample row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Sample {
    /// Entry path.
    pub(crate) path: String,
    /// Compressed size.
    pub(crate) csize: u64,
    /// Uncompressed size.
    pub(crate) usize: u64,
    /// Compression method.
    pub(crate) method: u16,
}

/// Aggregated bucket for one kind.
#[derive(Debug, Clone, Default)]
pub(crate) struct Bucket {
    /// Number of entries.
    pub(crate) count: u64,
    /// Total compressed bytes.
    pub(crate) csize: u64,
    /// Total uncompressed bytes.
    pub(crate) usize: u64,
    /// Method histogram.
    pub(crate) methods: BTreeMap<u16, u64>,
    /// First five samples in path order.
    pub(crate) sample: Vec<Sample>,
}

/// Classification result in KINDS order.
#[derive(Debug, Clone)]
pub(crate) struct ScanResult {
    buckets: Vec<(&'static str, Bucket)>,
}

impl ScanResult {
    /// Bucket for a kind.
    pub(crate) fn bucket(&self, kind: &str) -> Option<&Bucket> {
        self.buckets
            .iter()
            .find_map(|(name, bucket)| (*name == kind).then_some(bucket))
    }

    fn classifiable(&self) -> u64 {
        ["canvas", "luac", "dds", "other"]
            .iter()
            .filter_map(|kind| self.bucket(kind))
            .map(|bucket| bucket.count)
            .sum()
    }
}

/// Return the kind of a PAK entry path, or None when it is not a UI asset.
pub(crate) fn classify(path: &str) -> Option<&'static str> {
    let normalized = path.replace('\\', "/").to_lowercase();
    if normalized.ends_with(LOC_SUFFIX) {
        return Some("loc");
    }
    if !normalized.starts_with(UI_ROOT) {
        return None;
    }
    let base = normalized.rsplit('/').next().unwrap_or("");
    let ext = match base.rfind('.') {
        Some(index) if index > 0 => &base[index + 1..],
        _ => "",
    };
    match ext {
        "dynamicuicanvas" => Some("canvas"),
        "luac" => Some("luac"),
        "dds" => Some("dds"),
        _ => Some("other"),
    }
}

/// Scan all PAK central directories for UI assets in sorted path order.
pub(crate) fn scan_assets(assets: &Path) -> Result<ScanResult> {
    let mut rows: Vec<(String, String, u64, u64, u16)> = Vec::new();
    pakindex::for_each_entry(assets, |pak, entry| {
        let lower = entry.name.to_ascii_lowercase();
        if !(lower.starts_with(UI_ROOT) || lower.ends_with(LOC_SUFFIX)) {
            return Ok(true);
        }
        if classify(&entry.name).is_some() {
            rows.push((
                entry.name.clone(),
                pak.to_owned(),
                entry.csize,
                entry.usize,
                entry.method,
            ));
        }
        Ok(true)
    })?;
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    let mut buckets: Vec<(&'static str, Bucket)> = KINDS
        .iter()
        .map(|kind| (*kind, Bucket::default()))
        .collect();
    for (path, _pak, csize, usize, method) in rows {
        let Some(kind) = classify(&path) else {
            continue;
        };
        let Some((_, bucket)) = buckets.iter_mut().find(|(name, _)| *name == kind) else {
            continue;
        };
        bucket.count += 1;
        bucket.csize += csize;
        bucket.usize += usize;
        *bucket.methods.entry(method).or_insert(0) += 1;
        if bucket.sample.len() < SAMPLE_LIMIT {
            bucket.sample.push(Sample {
                path,
                csize,
                usize,
                method,
            });
        }
    }
    Ok(ScanResult { buckets })
}

fn bucket_json(bucket: &Bucket) -> Json {
    Json::object(vec![
        ("count", Json::from(bucket.count)),
        ("csize", Json::from(bucket.csize)),
        ("usize", Json::from(bucket.usize)),
        (
            "methods",
            Json::Object(
                bucket
                    .methods
                    .iter()
                    .map(|(method, count)| (method.to_string(), Json::from(*count)))
                    .collect(),
            ),
        ),
        (
            "sample",
            Json::Array(
                bucket
                    .sample
                    .iter()
                    .map(|sample| {
                        Json::object(vec![
                            ("path", Json::Str(sample.path.clone())),
                            ("csize", Json::from(sample.csize)),
                            ("usize", Json::from(sample.usize)),
                            ("method", Json::from(u64::from(sample.method))),
                        ])
                    })
                    .collect(),
            ),
        ),
    ])
}

/// Build the full derived inventory document for an assets directory.
pub(crate) fn build_document(assets: &Path) -> Result<Json> {
    let scan = scan_assets(assets)?;
    let kinds = Json::Object(
        scan.buckets
            .iter()
            .map(|(kind, bucket)| ((*kind).to_owned(), bucket_json(bucket)))
            .collect(),
    );
    let lyshineui = scan.classifiable();
    let loc = scan.bucket("loc").map_or(0, |bucket| bucket.count);
    let csize: u64 = scan.buckets.iter().map(|(_, bucket)| bucket.csize).sum();
    let usize: u64 = scan.buckets.iter().map(|(_, bucket)| bucket.usize).sum();
    Ok(Json::object(vec![
        ("generated", Json::Str(util::today())),
        ("evidence", Json::Str("measured".to_owned())),
        (
            "source",
            Json::Str("state/cache/pak-index/pakindex.db".to_owned()),
        ),
        (
            "scope",
            Json::Str("lyshineui/ inside DataStrm*.pak, plus *.loc.xml localization".to_owned()),
        ),
        (
            "rules",
            Json::Object(
                RULES
                    .iter()
                    .map(|(key, value)| ((*key).to_owned(), Json::Str((*value).to_owned())))
                    .collect(),
            ),
        ),
        ("kinds", kinds),
        (
            "totals",
            Json::object(vec![
                ("lyshineui", Json::from(lyshineui)),
                ("classified", Json::from(lyshineui + loc)),
                ("csize", Json::from(csize)),
                ("usize", Json::from(usize)),
            ]),
        ),
    ]))
}

fn cmd_build(out: Option<&str>) -> Result<i32> {
    let paths = paths::default_paths();
    let assets = paths::assets_dir(&paths);
    if pakindex::pak_files(&assets)?.is_empty() {
        eprintln!("index not found: {}", assets.display());
        eprintln!("run `everfall-pak pak-index build` first");
        return Ok(1);
    }
    let document = build_document(&assets)?;
    let target = out.map_or_else(
        || paths.research.join("derived").join("ui-assets.json"),
        PathBuf::from,
    );
    if let Some(parent) = target
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent)?;
    }
    util::write_text(
        &target,
        &format!("{}\n", pyjson::dumps_indent(&document, 2, true)),
    )?;
    let lyshineui = document
        .get("totals")
        .and_then(|totals| totals.get("lyshineui"))
        .and_then(Json::as_u64)
        .unwrap_or(0);
    let kinds = document.get("kinds");
    let kind_count = |name: &str| -> u64 {
        kinds
            .and_then(|value| value.get(name))
            .and_then(|value| value.get("count"))
            .and_then(Json::as_u64)
            .unwrap_or(0)
    };
    println!(
        "{} lyshineui entries (canvas {}, luac {}, dds {}, other {}) + {} loc",
        util::comma(lyshineui),
        util::comma(kind_count("canvas")),
        util::comma(kind_count("luac")),
        util::comma(kind_count("dds")),
        util::comma(kind_count("other")),
        util::comma(kind_count("loc")),
    );
    println!("wrote {}", target.display());
    Ok(0)
}

/// Selftest against a specific assets directory; None/nonexistent skips with 0.
pub(crate) fn selftest_assets(assets: Option<&Path>) -> Result<i32> {
    let Some(assets) = assets else {
        println!("selftest: SKIP - no index");
        return Ok(0);
    };
    if !assets.exists() {
        println!("selftest: SKIP - no index at {}", assets.display());
        return Ok(0);
    }
    let scan = scan_assets(assets)?;
    let count = |kind: &str| scan.bucket(kind).map_or(0, |bucket| bucket.count);
    let got = [
        ("canvas", count("canvas")),
        ("luac", count("luac")),
        ("dds", count("dds")),
        ("lyshineui", scan.classifiable()),
    ];
    let expected = [
        ("canvas", EXPECTED_CANVAS),
        ("luac", EXPECTED_LUAC),
        ("dds", EXPECTED_DDS),
        ("lyshineui", EXPECTED_LYSHINEUI),
    ];
    let mut ok = true;
    for ((kind, value), (_, want)) in got.iter().zip(expected.iter()) {
        let pass = *value == *want;
        ok &= pass;
        println!(
            "{} lyshineui/ has exactly {want} {} (got {value})",
            if pass { "PASS" } else { "FAIL" },
            if *kind == "lyshineui" {
                "entries in total"
            } else {
                kind
            }
        );
    }
    println!("selftest: {}", if ok { "OK" } else { "FAIL" });
    Ok(i32::from(!ok))
}

fn selftest() -> Result<i32> {
    let paths = paths::default_paths();
    let assets = paths::assets_dir(&paths);
    let exists = assets.exists();
    selftest_assets(if exists { Some(&assets) } else { None })
}

const USAGE: &str = r"Usage:
    everfall-pak uiassets build [--out FILE]
    everfall-pak uiassets selftest";

/// Run the `uiassets` command.
pub(crate) fn run(args: &[String]) -> i32 {
    if args.is_empty() {
        println!("{USAGE}");
        return 2;
    }
    let result = match args[0].as_str() {
        "build" => {
            let out = args
                .iter()
                .position(|arg| arg == "--out")
                .and_then(|index| args.get(index + 1))
                .map(String::as_str);
            cmd_build(out)
        }
        "selftest" => selftest(),
        _ => {
            println!("{USAGE}");
            return 2;
        }
    };
    match result {
        Ok(code) => code,
        Err(error) => {
            eprintln!("error: {error}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::TempDir;

    fn write_central_pak(path: &Path, rows: &[(&str, u32, u32, u16)]) {
        let mut central = Vec::new();
        for &(name, csize, usize, method) in rows {
            central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&method.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0x21u16.to_le_bytes());
            central.extend_from_slice(&0u32.to_le_bytes());
            central.extend_from_slice(&csize.to_le_bytes());
            central.extend_from_slice(&usize.to_le_bytes());
            central.extend_from_slice(&(name.len() as u16).to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u32.to_le_bytes());
            central.extend_from_slice(&0u32.to_le_bytes());
            central.extend_from_slice(name.as_bytes());
        }
        let mut archive = central.clone();
        archive.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        archive.extend_from_slice(&0u16.to_le_bytes());
        archive.extend_from_slice(&0u16.to_le_bytes());
        archive.extend_from_slice(&(rows.len() as u16).to_le_bytes());
        archive.extend_from_slice(&(rows.len() as u16).to_le_bytes());
        archive.extend_from_slice(&(central.len() as u32).to_le_bytes());
        archive.extend_from_slice(&0u32.to_le_bytes());
        archive.extend_from_slice(&0u16.to_le_bytes());
        std::fs::write(path, archive).expect("write synthetic pak");
    }

    const ROWS: [(&str, u32, u32, u16); 7] = [
        ("lyshineui/_common/baseelement.luac", 100, 200, 15),
        (
            "lyshineui/_samples/styleguide.dynamicuicanvas",
            300,
            400,
            15,
        ),
        ("lyshineui/hud/health.dds", 500, 600, 8),
        ("lyshineui/fonts/main.font", 7, 9, 0),
        ("localization/es-mx/dialogue.loc.xml", 11, 22, 0),
        ("world/textures/rock.dds", 900, 1000, 15),
        ("libs/config/defaultprofile.xml", 13, 14, 0),
    ];

    fn synthetic_assets() -> TempDir {
        let temp = TempDir::new("uiassets");
        write_central_pak(&temp.path().join("DataStrm-part1.pak"), &ROWS);
        temp
    }

    #[test]
    fn classify_each_kind_and_exclusions() {
        assert_eq!(classify("lyshineui/_common/baseelement.luac"), Some("luac"));
        assert_eq!(
            classify("lyshineui/_samples/styleguide.dynamicuicanvas"),
            Some("canvas")
        );
        assert_eq!(classify("lyshineui/hud/health.dds"), Some("dds"));
        assert_eq!(classify("lyshineui/fonts/main.font"), Some("other"));
        assert_eq!(classify("localization/es-mx/x.loc.xml"), Some("loc"));
        assert_eq!(classify("world/textures/rock.dds"), None);
        assert_eq!(classify("libs/config/defaultprofile.xml"), None);
        assert_eq!(classify("lyshineui\\hud\\health.dds"), Some("dds"));
    }

    #[test]
    fn scan_counts_histograms_and_totals() {
        let temp = synthetic_assets();
        let scan = scan_assets(temp.path()).expect("scan");
        let luac = scan.bucket("luac").expect("luac");
        assert_eq!(luac.count, 1);
        assert_eq!(luac.csize, 100);
        assert_eq!(luac.usize, 200);
        assert_eq!(luac.methods.get(&15), Some(&1));
        let other = scan.bucket("other").expect("other");
        assert_eq!(other.count, 1);
        assert_eq!(other.methods.get(&0), Some(&1));
        assert_eq!(scan.bucket("canvas").expect("canvas").count, 1);
        assert_eq!(scan.bucket("dds").expect("dds").count, 1);
        assert_eq!(scan.bucket("loc").expect("loc").count, 1);
        let total: u64 = scan.buckets.iter().map(|(_, bucket)| bucket.count).sum();
        assert_eq!(total, 5);
        let document = build_document(temp.path()).expect("document");
        assert_eq!(
            document.get("evidence"),
            Some(&Json::Str("measured".to_owned()))
        );
        let rules = document.get("rules").expect("rules");
        assert_eq!(
            rules.get("canvas"),
            Some(&Json::Str(
                "path under lyshineui/ with extension .dynamicuicanvas".to_owned()
            ))
        );
        let totals = document.get("totals").expect("totals");
        assert_eq!(totals.get("lyshineui"), Some(&Json::from(4u64)));
        assert_eq!(totals.get("classified"), Some(&Json::from(5u64)));
        let sample = document
            .get("kinds")
            .and_then(|kinds| kinds.get("dds"))
            .and_then(|dds| dds.get("sample"))
            .and_then(|samples| match samples {
                Json::Array(items) => items.first(),
                _ => None,
            });
        assert_eq!(
            sample.and_then(|item| item.get("path")),
            Some(&Json::Str("lyshineui/hud/health.dds".to_owned()))
        );
    }

    #[test]
    fn selftest_skips_without_assets_and_fails_measured_baseline_on_synthetic() {
        let temp = TempDir::new("uiassets-selftest");
        assert_eq!(
            selftest_assets(Some(&temp.path().join("missing"))).expect("skip"),
            0
        );
        let synthetic = synthetic_assets();
        assert_eq!(
            selftest_assets(Some(synthetic.path())).expect("baseline"),
            1
        );
    }
}
