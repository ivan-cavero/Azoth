//! Icon path normalisation and DDS to PNG extraction.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::dds;
use crate::error::Result;
use crate::png;

use super::model::IconRef;
use super::tables::Scan;

/// One icon extraction run's report, written into `summary.json`.
#[derive(Debug, Clone, Default)]
pub(crate) struct IconReport {
    /// Whether `--no-icons` skipped the extraction.
    pub(crate) skipped: bool,
    /// Distinct textures referenced by catalogue rows.
    pub(crate) total: usize,
    /// PNG files written.
    pub(crate) written: usize,
    /// Referenced textures absent from every PAK.
    pub(crate) missing: usize,
    /// Textures present in a PAK that failed to decode or write.
    pub(crate) failed: usize,
    /// Total bytes of the PNG files written.
    pub(crate) bytes: u64,
    /// Referenced lowercase DDS paths not found in any PAK.
    pub(crate) missing_paths: Vec<String>,
    /// Failed texture paths with their error text.
    pub(crate) failed_paths: Vec<String>,
}

/// Whether icon extraction writes PNG files or only counts references.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum IconMode {
    /// Decode and write every referenced texture.
    Write,
    /// Skip decoding and writing.
    Skip,
}

/// Turn an `IconPath` or `HiResIconPath` value into a DDS path and output name.
pub(crate) fn icon_ref(raw: &str) -> Option<IconRef> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || !trimmed.contains('/') {
        return None;
    }
    let path = Path::new(trimmed);
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())?
        .to_lowercase();
    let lower = trimmed.to_lowercase();
    let dds_path = match extension.as_str() {
        "png" => format!("{}.dds", &lower[..lower.len() - 4]),
        "dds" => lower,
        _ => return None,
    };
    let base = path.file_name().and_then(|name| name.to_str())?;
    let stem = path.file_stem().and_then(|stem| stem.to_str())?;
    let file_name = if extension == "png" {
        base.to_owned()
    } else {
        format!("{stem}.png")
    };
    Some(IconRef {
        dds_path,
        file_name,
    })
}

/// Assign one output PNG name per distinct DDS path, avoiding duplicate names.
pub(crate) fn assign_names(refs: &[IconRef]) -> BTreeMap<String, String> {
    let mut preferred: BTreeMap<String, String> = BTreeMap::new();
    for icon in refs {
        preferred
            .entry(icon.dds_path.clone())
            .or_insert_with(|| icon.file_name.clone());
    }
    let mut by_name: Vec<(String, String)> = preferred
        .into_iter()
        .map(|(path, name)| (name, path))
        .collect();
    by_name.sort_by(|a, b| {
        a.0.to_lowercase()
            .cmp(&b.0.to_lowercase())
            .then_with(|| a.1.cmp(&b.1))
    });
    let mut used: BTreeMap<String, usize> = BTreeMap::new();
    let mut names = BTreeMap::new();
    for (name, path) in by_name {
        let lower = name.to_lowercase();
        let count = used.entry(lower).or_insert(0);
        let final_name = if *count == 0 {
            name
        } else {
            let dot = name.rfind('.').unwrap_or(name.len());
            format!("{}-{}{}", &name[..dot], *count + 1, &name[dot..])
        };
        *count += 1;
        names.insert(path, final_name);
    }
    names
}

fn write_icon(path: &Path, bytes: &[u8]) -> Result<()> {
    super::replace_file_atomic(path, bytes)
}

fn locate<'a>(scan: &'a Scan, dds_path: &str) -> Option<&'a super::tables::Located> {
    if let Some(located) = scan.icons.get(dds_path) {
        return Some(located);
    }
    let file_name = dds_path.rsplit('/').next()?;
    let suffix = format!("/{file_name}");
    let matches: Vec<&String> = scan
        .icons
        .keys()
        .filter(|key| key.ends_with(&suffix) && !key.contains("icons_hires"))
        .collect();
    for marker in ["/images/icons/items/", "/images/items/"] {
        let preferred: Vec<&&String> = matches.iter().filter(|key| key.contains(marker)).collect();
        if preferred.len() == 1 {
            return scan.icons.get(preferred[0].as_str());
        }
    }
    if matches.len() == 1 {
        return scan.icons.get(matches[0].as_str());
    }
    None
}

/// Decode every referenced icon into `out_dir`, one PNG per distinct texture.
pub(crate) fn extract(
    scan: &Scan,
    names: &BTreeMap<String, String>,
    out_dir: &Path,
    mode: IconMode,
) -> IconReport {
    if mode == IconMode::Skip {
        let mut report = IconReport {
            skipped: true,
            total: names.len(),
            ..IconReport::default()
        };
        for (dds_path, file_name) in names {
            if locate(scan, dds_path).is_none() {
                report.missing += 1;
                report.missing_paths.push(dds_path.clone());
                continue;
            }
            if let Ok(metadata) = fs::metadata(out_dir.join(file_name))
                && metadata.is_file()
            {
                report.written += 1;
                report.bytes += metadata.len();
            }
        }
        return report;
    }
    if let Err(error) = fs::create_dir_all(out_dir) {
        return IconReport {
            skipped: false,
            total: names.len(),
            failed: names.len(),
            failed_paths: vec![format!("{}: {error}", out_dir.display())],
            ..IconReport::default()
        };
    }
    let mut report = IconReport {
        total: names.len(),
        ..IconReport::default()
    };
    for (dds_path, file_name) in names {
        let Some(located) = locate(scan, dds_path) else {
            report.missing += 1;
            report.missing_paths.push(dds_path.clone());
            continue;
        };
        let result = (|| -> Result<usize> {
            let data = scan.read_located(located.pak, &located.entry)?;
            let image = dds::decode(&data)?;
            let bytes = png::png_bytes(image.width, image.height, &image.pixels);
            let size = bytes.len();
            write_icon(&out_dir.join(file_name), &bytes)?;
            Ok(size)
        })();
        match result {
            Ok(size) => {
                report.written += 1;
                report.bytes += size as u64;
            }
            Err(error) => {
                report.failed += 1;
                report.failed_paths.push(format!("{dds_path}: {error}"));
            }
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_paths_become_lowercase_dds_and_keep_png_file_name() {
        let got = icon_ref("lyshineui/images/icons/items/Consumable/PotionHealthT1.png")
            .expect("reference");
        assert_eq!(
            got.dds_path,
            "lyshineui/images/icons/items/consumable/potionhealtht1.dds"
        );
        assert_eq!(got.file_name, "PotionHealthT1.png");
        assert_eq!(icon_ref("LoggingAxe"), None);
        assert_eq!(icon_ref(""), None);
    }

    #[test]
    fn duplicate_file_names_get_a_suffix_per_distinct_texture() {
        let refs = vec![
            IconRef {
                dds_path: "a/x/icon.dds".to_owned(),
                file_name: "icon.png".to_owned(),
            },
            IconRef {
                dds_path: "b/x/icon.dds".to_owned(),
                file_name: "icon.png".to_owned(),
            },
            IconRef {
                dds_path: "a/x/icon.dds".to_owned(),
                file_name: "icon.png".to_owned(),
            },
        ];
        let names = assign_names(&refs);
        assert_eq!(names.len(), 2);
        assert_eq!(
            names.get("a/x/icon.dds").map(String::as_str),
            Some("icon.png")
        );
        assert_eq!(
            names.get("b/x/icon.dds").map(String::as_str),
            Some("icon-2.png")
        );
    }
}
