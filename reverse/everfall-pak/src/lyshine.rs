//! Name a LyShine UI canvas, render a static HTML preview, edit fields and patch PAKs.
//!
//! Class GUIDs and field-name CRCs come from research/derived/lyshine-classes.json
//! (field CRC = CRC32(lowercase(name))). ObjectStream numeric leaves are
//! big-endian (measured 2026-11-01 on fpsscreen: 3f000000 = 0.5, CanvasSize
//! 1920x1080). Rectangles resolve through UiTransform2dComponent anchors,
//! offsets, pivot and scale, and childEntityId lists. Preview sprites embed as
//! PNG data URIs through the PAK central directories and dds decoding; without
//! --out previews go under the gitignored .azoth/tmp/lyshine/.

#![expect(
    clippy::cast_possible_wrap,
    clippy::doc_markdown,
    clippy::too_many_lines,
    reason = "ported LyShine model, HTML and CLI arithmetic"
)]

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::crc32;
use crate::dds;
use crate::error::{Error, Result};
use crate::pakindex;
use crate::pakread;
use crate::paths;
use crate::png;
use crate::pyjson::{self, Json};
use crate::uicanvas::{self, Canvas, Element};
use crate::util;

const ENTITY_CLASS: &str = "AZ::Entity";
const TRANSFORM_CLASS: &str = "LyShine::UiTransform2dComponent";
const ELEMENT_CLASS: &str = "LyShine::UiElementComponent";
const CANVAS_CLASS: &str = "LyShine::UiCanvasComponent";

const FIELD_ID: &str = "id";
const FIELD_NAME: &str = "name";
const FIELD_COMPONENTS: &str = "components";
const FIELD_ELEMENT: &str = "element";
const FIELD_PIVOT: &str = "pivot";
const FIELD_ROTATION: &str = "rotation";
const FIELD_SCALE: &str = "scale";
const FIELD_SCALE_TO_DEVICE: &str = "scaletodevice";
const FIELD_ALPHA: &str = "alpha";
const FIELD_COLOR: &str = "color";
const FIELD_TEXT: &str = "text";
const FIELD_FONT_SIZE: &str = "fontsize";
const FIELD_CANVAS_SIZE: &str = "canvassize";
const FIELD_ROOT_ELEMENT: &str = "rootelement";
const FIELD_CHILD_ENTITY_ID: &str = "childentityid";
const FIELD_LEFT: &str = "left";
const FIELD_TOP: &str = "top";
const FIELD_RIGHT: &str = "right";
const FIELD_BOTTOM: &str = "bottom";

const SPRITE_REF_CRC: u32 = 0x8df2_fdbe;
const SEQUENCE_SPRITE_CRC: u32 = 0xcee0_77ed;
const SPRITE_BLOB_HEADER: usize = 56;
const SELFTEST_CANVAS: (&str, &str) = (
    "DataStrm-part3.pak",
    "lyshineui/benchmark/fpsscreen.dynamicuicanvas",
);

/// Loaded naming maps.
#[derive(Debug, Clone)]
pub(crate) struct Maps {
    classes: HashMap<String, String>,
    fields: HashMap<u32, String>,
}

/// Load class GUID and field CRC maps.
pub(crate) fn load_maps(path: Option<&Path>) -> Result<Maps> {
    let paths = paths::default_paths();
    let default = paths
        .repo
        .join("research")
        .join("derived")
        .join("lyshine-classes.json");
    let target = path.unwrap_or(&default);
    let text = fs::read_to_string(target)?;
    let value: serde_json::Value =
        serde_json::from_str(&text).map_err(|error| Error::invalid(error.to_string()))?;
    let mut classes = HashMap::new();
    if let Some(object) = value.get("classes").and_then(serde_json::Value::as_object) {
        for (guid, name) in object {
            if let Some(name) = name.as_str() {
                classes.insert(guid.to_lowercase(), name.to_owned());
            }
        }
    }
    let mut fields = HashMap::new();
    if let Some(seeds) = value
        .get("field_seed")
        .and_then(serde_json::Value::as_array)
    {
        for seed in seeds {
            if let Some(name) = seed.as_str() {
                let lower = name.to_lowercase();
                fields.insert(crc32::checksum(lower.as_bytes()), name.to_owned());
            }
        }
    }
    Ok(Maps { classes, fields })
}

/// Class name for a 16-byte type GUID, or None when unknown.
pub(crate) fn class_name(type_id: &[u8; 16], maps: &Maps) -> Option<String> {
    maps.classes.get(&uicanvas::uuid_string(type_id)).cloned()
}

/// Field name for a CRC, or None when the seed vocabulary has no match.
pub(crate) fn field_name(name_crc: Option<u32>, maps: &Maps) -> Option<String> {
    name_crc.and_then(|crc| maps.fields.get(&crc).cloned())
}

/// Field name or an honest unknown placeholder; None when there is no CRC.
pub(crate) fn field_label(name_crc: Option<u32>, maps: &Maps) -> Option<String> {
    let crc = name_crc?;
    Some(
        maps.fields
            .get(&crc)
            .cloned()
            .unwrap_or_else(|| format!("unknown {crc:08x}")),
    )
}

fn is_field(element: &Element, name: &str, maps: &Maps) -> bool {
    field_name(element.name_crc, maps).is_some_and(|got| got.eq_ignore_ascii_case(name))
}

fn be_u64(bytes: &[u8]) -> u64 {
    let mut value = 0u64;
    for &byte in bytes {
        value = (value << 8) | u64::from(byte);
    }
    value
}

fn be_i32(bytes: &[u8]) -> i32 {
    let mut value = 0u32;
    for &byte in bytes {
        value = (value << 8) | u32::from(byte);
    }
    value as i32
}

fn decode_leaf(field: Option<&str>, cls: Option<&str>, raw: Option<&[u8]>) -> Json {
    let Some(raw) = raw else {
        return Json::Null;
    };
    match cls {
        Some("AZ::Vector2") if raw.len() == 8 => {
            let x = f32::from_be_bytes([raw[0], raw[1], raw[2], raw[3]]);
            let y = f32::from_be_bytes([raw[4], raw[5], raw[6], raw[7]]);
            Json::Array(vec![Json::Float(f64::from(x)), Json::Float(f64::from(y))])
        }
        Some("float") if raw.len() == 4 => Json::Float(f64::from(f32::from_be_bytes([
            raw[0], raw[1], raw[2], raw[3],
        ]))),
        Some("bool") if !raw.is_empty() => Json::Bool(raw[0] != 0),
        Some("AZStd::string") => Json::Str(String::from_utf8_lossy(raw).into_owned()),
        Some("AZ::u64" | "EntityId") if raw.len() == 8 => Json::UInt(be_u64(raw)),
        Some("AZ::u32") if raw.len() == 4 => Json::UInt(u64::from(u32::from_be_bytes([
            raw[0], raw[1], raw[2], raw[3],
        ]))),
        Some("int") if raw.len() == 4 => Json::Int(i64::from(be_i32(raw))),
        _ if field.is_some_and(|name| name.eq_ignore_ascii_case(FIELD_COLOR))
            && (raw.len() == 12 || raw.len() == 16) =>
        {
            Json::Array(
                raw.as_chunks::<4>()
                    .0
                    .iter()
                    .map(|chunk| {
                        Json::Float(f64::from(f32::from_be_bytes([
                            chunk[0], chunk[1], chunk[2], chunk[3],
                        ])))
                    })
                    .collect(),
            )
        }
        _ => Json::object(vec![
            ("bytes", Json::from(raw.len())),
            ("hex", Json::Str(util::hex_lower(raw))),
        ]),
    }
}

fn nodes<'a>(element: &'a Element, out: &mut Vec<&'a Element>) {
    out.push(element);
    for child in &element.children {
        nodes(child, out);
    }
}

fn all_nodes(element: &Element) -> Vec<&Element> {
    let mut out = Vec::new();
    nodes(element, &mut out);
    out
}

fn child_by_field<'a>(element: &'a Element, name: &str, maps: &Maps) -> Option<&'a Element> {
    element
        .children
        .iter()
        .find(|child| is_field(child, name, maps))
}

fn direct_value<'a>(element: &'a Element, name: &str, maps: &Maps) -> Option<&'a [u8]> {
    child_by_field(element, name, maps).and_then(|node| node.value.as_deref())
}

fn first_id_leaf(element: &Element, maps: &Maps) -> Option<u64> {
    for node in all_nodes(element) {
        if let Some(value) = node.value.as_deref()
            && is_field(node, FIELD_ID, maps)
        {
            return Some(be_u64(value));
        }
    }
    None
}

fn id_of(node: &Element, maps: &Maps) -> Option<u64> {
    if let Some(value) = node.value.as_deref() {
        return Some(be_u64(value));
    }
    first_id_leaf(node, maps)
}

fn components<'a>(entity: &'a Element, maps: &Maps) -> Vec<&'a Element> {
    let Some(box_element) = child_by_field(entity, FIELD_COMPONENTS, maps) else {
        return Vec::new();
    };
    box_element
        .children
        .iter()
        .filter(|child| is_field(child, FIELD_ELEMENT, maps))
        .collect()
}

fn component_of<'a>(entity: &'a Element, class: &str, maps: &Maps) -> Option<&'a Element> {
    components(entity, maps)
        .into_iter()
        .find(|comp| class_name(&comp.type_id, maps).as_deref() == Some(class))
}

fn f32_at(raw: &[u8]) -> f64 {
    f64::from(f32::from_be_bytes([raw[0], raw[1], raw[2], raw[3]]))
}

fn struct_floats(node: &Element, struct_class: &str, maps: &Maps) -> Vec<(String, f64)> {
    let Some(sub) = node
        .children
        .iter()
        .find(|child| class_name(&child.type_id, maps).as_deref() == Some(struct_class))
    else {
        return Vec::new();
    };
    let mut out: Vec<(String, f64)> = Vec::new();
    for leaf in all_nodes(sub) {
        let Some(value) = leaf.value.as_deref() else {
            continue;
        };
        if value.len() != 4 {
            continue;
        }
        let Some(name) = field_name(leaf.name_crc, maps) else {
            continue;
        };
        let lower = name.to_lowercase();
        if matches!(
            lower.as_str(),
            FIELD_LEFT | FIELD_TOP | FIELD_RIGHT | FIELD_BOTTOM
        ) {
            let number = f32_at(value);
            if let Some((_, slot)) = out.iter_mut().find(|(key, _)| *key == lower) {
                *slot = number;
            } else {
                out.push((lower, number));
            }
        }
    }
    out
}

fn vec2(node: &Element, name: &str, maps: &Maps) -> Option<[f64; 2]> {
    let raw = direct_value(node, name, maps)?;
    if raw.len() != 8 {
        return None;
    }
    Some([f32_at(&raw[0..4]), f32_at(&raw[4..8])])
}

fn float_field(node: &Element, name: &str, maps: &Maps) -> Option<f64> {
    let raw = direct_value(node, name, maps)?;
    (raw.len() == 4).then(|| f32_at(raw))
}

fn bool_field(node: &Element, name: &str, maps: &Maps) -> Option<bool> {
    let raw = direct_value(node, name, maps)?;
    (!raw.is_empty()).then(|| raw[0] != 0)
}

fn string_field(node: &Element, name: &str, maps: &Maps) -> Option<String> {
    direct_value(node, name, maps).map(|raw| String::from_utf8_lossy(raw).into_owned())
}

#[derive(Debug, Clone)]
struct Transform {
    anchors: Vec<(String, f64)>,
    offsets: Vec<(String, f64)>,
    pivot: Option<[f64; 2]>,
    rotation: Option<f64>,
    scale: Option<[f64; 2]>,
    scale_to_device: Option<bool>,
}

fn transform_of(comp: &Element, maps: &Maps) -> Option<Transform> {
    let anchors = struct_floats(comp, "LyShine::Anchors", maps);
    let offsets = struct_floats(comp, "LyShine::Offsets", maps);
    if anchors.is_empty() && offsets.is_empty() {
        return None;
    }
    Some(Transform {
        anchors,
        offsets,
        pivot: vec2(comp, FIELD_PIVOT, maps),
        rotation: float_field(comp, FIELD_ROTATION, maps),
        scale: vec2(comp, FIELD_SCALE, maps),
        scale_to_device: bool_field(comp, FIELD_SCALE_TO_DEVICE, maps),
    })
}

fn children_ids(entity: &Element, maps: &Maps) -> Vec<u64> {
    let Some(component) = component_of(entity, ELEMENT_CLASS, maps) else {
        return Vec::new();
    };
    let mut ids = Vec::new();
    for node in all_nodes(component) {
        if is_field(node, FIELD_CHILD_ENTITY_ID, maps)
            && let Some(id) = id_of(node, maps)
        {
            ids.push(id);
        }
    }
    ids
}

#[derive(Debug, Clone, Default)]
struct EntityText {
    text: Option<String>,
    color: Option<Json>,
    alpha: Option<f64>,
    font_size: Option<f64>,
}

fn entity_text(entity: &Element, maps: &Maps) -> EntityText {
    let mut out = EntityText::default();
    // Python loops component nodes once; later matches overwrite earlier ones.
    for comp in components(entity, maps) {
        for node in all_nodes(comp) {
            let Some(value) = node.value.as_deref() else {
                continue;
            };
            let name = field_name(node.name_crc, maps);
            let cls = class_name(&node.type_id, maps);
            let low = name.as_deref().unwrap_or("").to_lowercase();
            if low == FIELD_TEXT && cls.as_deref() == Some("AZStd::string") {
                out.text = Some(String::from_utf8_lossy(value).into_owned());
            } else if low == FIELD_COLOR {
                out.color = Some(decode_leaf(name.as_deref(), cls.as_deref(), Some(value)));
            } else if low == FIELD_ALPHA && cls.as_deref() == Some("float") && value.len() == 4 {
                out.alpha = Some(f32_at(value));
            } else if low == FIELD_FONT_SIZE && cls.as_deref() == Some("float") && value.len() == 4
            {
                out.font_size = Some(f32_at(value));
            }
        }
    }
    out
}

#[derive(Debug, Clone)]
struct ComponentModel {
    class: Option<String>,
    type_id: String,
    unknown_fields: Vec<String>,
    fields: Vec<(String, Json)>,
}

fn component_model(comp: &Element, maps: &Maps) -> ComponentModel {
    let cls = class_name(&comp.type_id, maps);
    let mut fields: Vec<(String, Json)> = Vec::new();
    let mut unknown_fields: Vec<String> = Vec::new();
    for node in all_nodes(comp) {
        let Some(value) = node.value.as_deref() else {
            continue;
        };
        let Some(label) = field_label(node.name_crc, maps) else {
            continue;
        };
        if label.starts_with("unknown ") {
            unknown_fields.push(label.clone());
        }
        let leaf_cls = class_name(&node.type_id, maps);
        let decoded = decode_leaf(
            field_name(node.name_crc, maps).as_deref(),
            leaf_cls.as_deref(),
            Some(value),
        );
        if let Some((_, slot)) = fields.iter_mut().find(|(key, _)| *key == label) {
            *slot = decoded;
        } else {
            fields.push((label, decoded));
        }
    }
    unknown_fields.sort();
    unknown_fields.dedup();
    ComponentModel {
        class: cls,
        type_id: uicanvas::uuid_string(&comp.type_id),
        unknown_fields,
        fields,
    }
}

fn sprite_ref_path(value: Option<&[u8]>) -> Option<String> {
    let value = value?;
    if value.len() < SPRITE_BLOB_HEADER {
        return None;
    }
    let length = be_u64(&value[48..56]);
    if length == 0 || value.len() - SPRITE_BLOB_HEADER < length as usize {
        return None;
    }
    let raw = &value[SPRITE_BLOB_HEADER..SPRITE_BLOB_HEADER + length as usize];
    Some(String::from_utf8_lossy(raw).into_owned())
}

fn entity_sprite(entity: &Element, maps: &Maps) -> Option<String> {
    for comp in components(entity, maps) {
        for node in all_nodes(comp) {
            let Some(value) = node.value.as_deref() else {
                continue;
            };
            if node.name_crc == Some(SPRITE_REF_CRC) {
                if let Some(path) = sprite_ref_path(Some(value)).filter(|path| !path.is_empty()) {
                    return Some(path);
                }
            } else if node.name_crc == Some(SEQUENCE_SPRITE_CRC) {
                let folder = String::from_utf8_lossy(value).trim().to_owned();
                if !folder.is_empty() {
                    return Some(folder);
                }
            }
        }
    }
    None
}

#[derive(Debug, Clone)]
struct EntityRecord {
    id: Option<u64>,
    name: Option<String>,
    transform: Option<Transform>,
    children_ids: Vec<u64>,
    components: Vec<ComponentModel>,
    unknown_classes: Vec<String>,
    sprite: Option<String>,
    text: Option<String>,
    color: Option<Json>,
    alpha: Option<f64>,
    font_size: Option<f64>,
    is_canvas: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct SceneEntry {
    id: u64,
    name: Option<String>,
    depth: usize,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    color: Option<Json>,
    text: Option<String>,
    alpha: Option<f64>,
    font_size: Option<f64>,
    rotation: f64,
    pivot: [f64; 2],
    unknown_classes: Vec<String>,
    sprite: Option<String>,
}

/// A named canvas model.
#[derive(Debug, Clone)]
pub(crate) struct Model {
    /// Stream version.
    pub(crate) stream_version: u32,
    /// Canvas size [w, h].
    pub(crate) canvas_size: [f64; 2],
    /// Root entity id.
    pub(crate) root_entity_id: Option<u64>,
    /// Canvas entity id.
    pub(crate) canvas_entity_id: Option<u64>,
    entities: Vec<EntityRecord>,
    /// Positioned scene entries.
    pub(crate) scene: Vec<SceneEntry>,
    tree: Json,
    classes: Vec<(String, u64)>,
    unknown_classes: Vec<(String, u64)>,
    unknown_fields: Vec<(String, u64)>,
    counts: (u64, u64, u64, u64, u64),
}

fn get_float(floats: &[(String, f64)], name: &str, default: f64) -> f64 {
    floats
        .iter()
        .find_map(|(key, value)| (key == name).then_some(*value))
        .unwrap_or(default)
}

fn compute_rect(transform: &Transform, parent: (f64, f64, f64, f64)) -> (f64, f64, f64, f64) {
    let (px, py, pw, ph) = parent;
    let left = get_float(&transform.anchors, FIELD_LEFT, 0.0);
    let top = get_float(&transform.anchors, FIELD_TOP, 0.0);
    let right = get_float(&transform.anchors, FIELD_RIGHT, 1.0);
    let bottom = get_float(&transform.anchors, FIELD_BOTTOM, 1.0);
    let x1 = px + left * pw + get_float(&transform.offsets, FIELD_LEFT, 0.0);
    let y1 = py + top * ph + get_float(&transform.offsets, FIELD_TOP, 0.0);
    let x2 = px + right * pw + get_float(&transform.offsets, FIELD_RIGHT, 0.0);
    let y2 = py + bottom * ph + get_float(&transform.offsets, FIELD_BOTTOM, 0.0);
    let w0 = x2 - x1;
    let h0 = y2 - y1;
    let [sx, sy] = transform.scale.unwrap_or([1.0, 1.0]);
    let pivot = transform.pivot.unwrap_or([0.5, 0.5]);
    let x1 = x1 + pivot[0] * w0 - pivot[0] * w0 * sx;
    let y1 = y1 + pivot[1] * h0 - pivot[1] * h0 * sy;
    (x1, y1, w0 * sx, h0 * sy)
}

fn element_model(element: &Element, maps: &Maps) -> Json {
    let cls = class_name(&element.type_id, maps);
    let field = field_label(element.name_crc, maps);
    Json::object(vec![
        ("field", Json::from(field)),
        ("class", Json::from(cls.clone())),
        (
            "type_id",
            Json::Str(uicanvas::uuid_string(&element.type_id)),
        ),
        ("version", Json::from(element.version.map(u64::from))),
        ("unknown_class", Json::Bool(cls.is_none())),
        (
            "value",
            decode_leaf(
                field_name(element.name_crc, maps).as_deref(),
                cls.as_deref(),
                element.value.as_deref(),
            ),
        ),
        (
            "children",
            Json::Array(
                element
                    .children
                    .iter()
                    .map(|child| element_model(child, maps))
                    .collect(),
            ),
        ),
    ])
}

fn sorted_counts(map: HashMap<String, u64>) -> Vec<(String, u64)> {
    let mut items: Vec<(String, u64)> = map.into_iter().collect();
    items.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    items
}

/// Build the named model and positioned scene for a canvas IR.
pub(crate) fn build_model_with(canvas: &Canvas, maps: &Maps) -> Model {
    let entities: Vec<&Element> = all_nodes(&canvas.root)
        .into_iter()
        .filter(|node| class_name(&node.type_id, maps).as_deref() == Some(ENTITY_CLASS))
        .collect();
    let mut records: Vec<EntityRecord> = Vec::new();
    for entity in &entities {
        let comps: Vec<ComponentModel> = components(entity, maps)
            .into_iter()
            .map(|comp| component_model(comp, maps))
            .collect();
        let mut unknown: Vec<String> = comps
            .iter()
            .filter(|comp| comp.class.is_none())
            .map(|comp| comp.type_id.clone())
            .collect();
        unknown.sort();
        unknown.dedup();
        let text = entity_text(entity, maps);
        let transform =
            component_of(entity, TRANSFORM_CLASS, maps).and_then(|comp| transform_of(comp, maps));
        records.push(EntityRecord {
            id: first_id_leaf(entity, maps),
            name: string_field(entity, FIELD_NAME, maps),
            transform,
            children_ids: children_ids(entity, maps),
            components: comps,
            unknown_classes: unknown,
            sprite: entity_sprite(entity, maps),
            text: text.text,
            color: text.color,
            alpha: text.alpha,
            font_size: text.font_size,
            is_canvas: false,
        });
    }
    let mut canvas_size = [1920.0, 1080.0];
    let mut root_entity_id = None;
    let mut canvas_entity_id = None;
    for (entity, record) in entities.iter().zip(records.iter_mut()) {
        let Some(comp) = component_of(entity, CANVAS_CLASS, maps) else {
            continue;
        };
        record.is_canvas = true;
        canvas_entity_id = record.id;
        if let Some(size) = vec2(comp, FIELD_CANVAS_SIZE, maps) {
            canvas_size = size;
        }
        if let Some(root_node) = child_by_field(comp, FIELD_ROOT_ELEMENT, maps) {
            root_entity_id = id_of(root_node, maps);
        }
        break;
    }
    let mut by_id: HashMap<u64, usize> = HashMap::new();
    for (index, record) in records.iter().enumerate() {
        if let Some(id) = record.id {
            by_id.insert(id, index);
        }
    }
    let mut scene: Vec<SceneEntry> = Vec::new();
    let mut visited: HashSet<u64> = HashSet::new();
    fn emit(
        start_id: Option<u64>,
        start_parent: (f64, f64, f64, f64),
        start_depth: usize,
        records: &[EntityRecord],
        by_id: &HashMap<u64, usize>,
        scene: &mut Vec<SceneEntry>,
        visited: &mut HashSet<u64>,
    ) {
        // Explicit stack: childEntityId chains come from untrusted canvases and
        // must not overflow the call stack.
        let mut stack = vec![(start_id, start_parent, start_depth)];
        while let Some((entity_id, parent, depth)) = stack.pop() {
            let Some(id) = entity_id else {
                continue;
            };
            let Some(&record_index) = by_id.get(&id) else {
                continue;
            };
            if visited.contains(&id) {
                continue;
            }
            visited.insert(id);
            let record = &records[record_index];
            let rect = match &record.transform {
                Some(transform) => compute_rect(transform, parent),
                None => parent,
            };
            let rotation = record
                .transform
                .as_ref()
                .and_then(|t| t.rotation)
                .filter(|value| *value != 0.0)
                .unwrap_or(0.0);
            let pivot = record
                .transform
                .as_ref()
                .and_then(|t| t.pivot)
                .unwrap_or([0.5, 0.5]);
            scene.push(SceneEntry {
                id,
                name: record.name.clone(),
                depth,
                x: rect.0,
                y: rect.1,
                w: rect.2,
                h: rect.3,
                color: record.color.clone(),
                text: record.text.clone(),
                alpha: record.alpha,
                font_size: record.font_size,
                rotation,
                pivot,
                unknown_classes: record.unknown_classes.clone(),
                sprite: record.sprite.clone(),
            });
            for child in record.children_ids.iter().rev() {
                stack.push((Some(*child), rect, depth + 1));
            }
        }
    }
    emit(
        root_entity_id,
        (0.0, 0.0, canvas_size[0], canvas_size[1]),
        0,
        &records,
        &by_id,
        &mut scene,
        &mut visited,
    );
    for record in &records {
        if record.transform.is_some()
            && let Some(id) = record.id
            && !visited.contains(&id)
        {
            emit(
                Some(id),
                (0.0, 0.0, canvas_size[0], canvas_size[1]),
                0,
                &records,
                &by_id,
                &mut scene,
                &mut visited,
            );
        }
    }
    let mut unknown_classes_map: HashMap<String, u64> = HashMap::new();
    let mut named_classes_map: HashMap<String, u64> = HashMap::new();
    let mut unknown_fields_map: HashMap<String, u64> = HashMap::new();
    for node in all_nodes(&canvas.root) {
        if let Some(cls) = class_name(&node.type_id, maps) {
            *named_classes_map.entry(cls).or_insert(0) += 1;
        } else {
            let key = uicanvas::uuid_string(&node.type_id);
            *unknown_classes_map.entry(key).or_insert(0) += 1;
        }
        if let Some(crc) = node.name_crc
            && field_name(Some(crc), maps).is_none()
        {
            *unknown_fields_map.entry(format!("{crc:08x}")).or_insert(0) += 1;
        }
    }
    let named_entities = records
        .iter()
        .filter(|record| record.unknown_classes.is_empty())
        .count() as u64;
    let elements = uicanvas::count_elements(canvas) as u64;
    let counts = (
        records.len() as u64,
        named_entities,
        records.len() as u64 - named_entities,
        scene.len() as u64,
        elements,
    );
    Model {
        stream_version: canvas.stream_version,
        canvas_size,
        root_entity_id,
        canvas_entity_id,
        entities: records,
        scene,
        tree: element_model(&canvas.root, maps),
        classes: sorted_counts(named_classes_map),
        unknown_classes: sorted_counts(unknown_classes_map),
        unknown_fields: sorted_counts(unknown_fields_map),
        counts,
    }
}

/// Build the model using the repository class map.
pub(crate) fn build_model(canvas: &Canvas) -> Result<Model> {
    let maps = load_maps(None)?;
    Ok(build_model_with(canvas, &maps))
}

fn transform_json(transform: &Transform) -> Json {
    let floats_json = |floats: &[(String, f64)]| -> Json {
        Json::Object(
            floats
                .iter()
                .map(|(name, value)| (name.clone(), Json::Float(*value)))
                .collect(),
        )
    };
    Json::object(vec![
        ("anchors", floats_json(&transform.anchors)),
        ("offsets", floats_json(&transform.offsets)),
        (
            "pivot",
            Json::from(
                transform
                    .pivot
                    .map(|p| Json::Array(vec![Json::Float(p[0]), Json::Float(p[1])])),
            ),
        ),
        ("rotation", Json::from(transform.rotation)),
        (
            "scale",
            Json::from(
                transform
                    .scale
                    .map(|s| Json::Array(vec![Json::Float(s[0]), Json::Float(s[1])])),
            ),
        ),
        ("scale_to_device", Json::from(transform.scale_to_device)),
    ])
}

fn component_json(comp: &ComponentModel) -> Json {
    Json::object(vec![
        ("class", Json::from(comp.class.clone())),
        ("type_id", Json::Str(comp.type_id.clone())),
        ("unknown_class", Json::Bool(comp.class.is_none())),
        (
            "fields",
            Json::Object(
                comp.fields
                    .iter()
                    .map(|(key, value)| (key.clone(), value.clone()))
                    .collect(),
            ),
        ),
        (
            "unknown_fields",
            Json::Array(comp.unknown_fields.iter().cloned().map(Json::Str).collect()),
        ),
    ])
}

fn entity_json(record: &EntityRecord) -> Json {
    let mut object = Json::object(vec![
        ("id", Json::from(record.id)),
        ("name", Json::from(record.name.clone())),
        (
            "transform",
            Json::from(record.transform.as_ref().map(transform_json)),
        ),
        (
            "children_ids",
            Json::Array(
                record
                    .children_ids
                    .iter()
                    .map(|id| Json::from(*id))
                    .collect(),
            ),
        ),
        (
            "components",
            Json::Array(record.components.iter().map(component_json).collect()),
        ),
        (
            "unknown_classes",
            Json::Array(
                record
                    .unknown_classes
                    .iter()
                    .cloned()
                    .map(Json::Str)
                    .collect(),
            ),
        ),
        ("sprite", Json::from(record.sprite.clone())),
    ]);
    object.set("text", Json::from(record.text.clone()));
    object.set("color", record.color.clone().unwrap_or(Json::Null));
    object.set("alpha", Json::from(record.alpha));
    object.set("font_size", Json::from(record.font_size));
    if record.is_canvas {
        object.set("is_canvas", Json::Bool(true));
    }
    object
}

fn scene_json(entry: &SceneEntry) -> Json {
    Json::object(vec![
        ("id", Json::from(entry.id)),
        ("name", Json::from(entry.name.clone())),
        ("depth", Json::from(entry.depth)),
        ("x", Json::Float(entry.x)),
        ("y", Json::Float(entry.y)),
        ("w", Json::Float(entry.w)),
        ("h", Json::Float(entry.h)),
        ("color", entry.color.clone().unwrap_or(Json::Null)),
        ("text", Json::from(entry.text.clone())),
        ("alpha", Json::from(entry.alpha)),
        ("font_size", Json::from(entry.font_size)),
        ("rotation", Json::Float(entry.rotation)),
        (
            "pivot",
            Json::Array(vec![
                Json::Float(entry.pivot[0]),
                Json::Float(entry.pivot[1]),
            ]),
        ),
        (
            "unknown_classes",
            Json::Array(
                entry
                    .unknown_classes
                    .iter()
                    .cloned()
                    .map(Json::Str)
                    .collect(),
            ),
        ),
        ("sprite", Json::from(entry.sprite.clone())),
    ])
}

fn counts_object(items: &[(String, u64)]) -> Json {
    Json::Object(
        items
            .iter()
            .map(|(name, count)| (name.clone(), Json::from(*count)))
            .collect(),
    )
}

/// JSON-safe model document matching the Python model shape and key order.
pub(crate) fn model_to_json(model: &Model) -> Json {
    Json::object(vec![
        ("stream_version", Json::from(model.stream_version)),
        (
            "canvas",
            Json::object(vec![
                (
                    "size",
                    Json::Array(vec![
                        Json::Float(model.canvas_size[0]),
                        Json::Float(model.canvas_size[1]),
                    ]),
                ),
                ("root_entity_id", Json::from(model.root_entity_id)),
                ("canvas_entity_id", Json::from(model.canvas_entity_id)),
            ]),
        ),
        (
            "entities",
            Json::Array(model.entities.iter().map(entity_json).collect()),
        ),
        (
            "scene",
            Json::Array(model.scene.iter().map(scene_json).collect()),
        ),
        ("tree", model.tree.clone()),
        ("classes", counts_object(&model.classes)),
        ("unknown_classes", counts_object(&model.unknown_classes)),
        ("unknown_fields", counts_object(&model.unknown_fields)),
        (
            "counts",
            Json::object(vec![
                ("entities", Json::from(model.counts.0)),
                ("named_entities", Json::from(model.counts.1)),
                ("unknown_entities", Json::from(model.counts.2)),
                ("positioned", Json::from(model.counts.3)),
                ("elements", Json::from(model.counts.4)),
            ]),
        ),
    ])
}

// ---- sprites --------------------------------------------------------------------

/// Minimal index row for sprite resolution (and synthetic tests).
#[cfg(test)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct IndexEntry {
    /// PAK name.
    pub(crate) pak: String,
    /// Entry path.
    pub(crate) path: String,
}

/// Resolve a sprite path to (pak, entry): exact entry, else first folder frame.
#[cfg(test)]
pub(crate) fn sprite_entry(path: &str, entries: &[IndexEntry]) -> Option<(String, String)> {
    if let Some(found) = entries.iter().find(|entry| entry.path == path) {
        return Some((found.pak.clone(), found.path.clone()));
    }
    let base = path.trim_end_matches('/');
    let prefix = format!("{}/", base.to_ascii_lowercase());
    let mut candidates: Vec<&IndexEntry> = entries
        .iter()
        .filter(|entry| entry.path.to_ascii_lowercase().starts_with(&prefix))
        .collect();
    candidates.sort_by(|a, b| a.path.cmp(&b.path));
    candidates
        .first()
        .map(|entry| (entry.pak.clone(), entry.path.clone()))
}

fn data_uri_for(entry: &str, data: &[u8]) -> Option<String> {
    let png_data = if entry.to_lowercase().ends_with(".png") {
        data.to_vec()
    } else {
        let image = dds::decode(data).ok()?;
        png::png_bytes(image.width, image.height, &image.pixels)
    };
    Some(format!(
        "data:image/png;base64,{}",
        crate::base64::encode(&png_data)
    ))
}

/// Read one entry as a PNG data URI; None when unreadable or undecodable.
#[cfg(test)]
pub(crate) fn sprite_data_uri<F>(pak: &str, entry: &str, mut read: F) -> Option<String>
where
    F: FnMut(&str, &str) -> Option<Vec<u8>>,
{
    let data = read(pak, entry)?;
    data_uri_for(entry, &data)
}

/// Map each scene sprite path to its PNG data URI; skip unresolved/invalid.
#[cfg(test)]
pub(crate) fn load_sprites<F>(
    model: &Model,
    entries: &[IndexEntry],
    mut read: F,
) -> Vec<(String, String)>
where
    F: FnMut(&str, &str) -> Option<Vec<u8>>,
{
    let mut sprites: Vec<(String, String)> = Vec::new();
    for element in &model.scene {
        let Some(path) = element.sprite.as_deref() else {
            continue;
        };
        if path.is_empty() || sprites.iter().any(|(key, _)| key == path) {
            continue;
        }
        let Some((pak, entry)) = sprite_entry(path, entries) else {
            continue;
        };
        let Some(uri) = sprite_data_uri(&pak, &entry, &mut read) else {
            continue;
        };
        sprites.push((path.to_owned(), uri));
    }
    sprites
}

fn load_sprites_assets(model: &Model, assets: &Path) -> Result<HashMap<String, String>> {
    let mut paths: Vec<String> = Vec::new();
    for element in &model.scene {
        if let Some(path) = &element.sprite
            && !path.is_empty()
            && !paths.contains(path)
        {
            paths.push(path.clone());
        }
    }
    let mut results: Vec<Option<(String, String)>> = vec![None; paths.len()];
    if paths.is_empty() {
        return Ok(HashMap::new());
    }
    let mut exact: HashMap<&str, usize> = HashMap::new();
    for (index, path) in paths.iter().enumerate() {
        exact.insert(path.as_str(), index);
    }
    pakindex::for_each_entry(assets, |pak, entry| {
        if let Some(&index) = exact.get(entry.name.as_str())
            && results[index].is_none()
        {
            results[index] = Some((pak.to_owned(), entry.name.clone()));
        }
        Ok(true)
    })?;
    let unresolved: Vec<(usize, String)> = paths
        .iter()
        .enumerate()
        .filter(|(index, _)| results[*index].is_none())
        .map(|(index, path)| {
            (
                index,
                format!("{}/", path.trim_end_matches('/').to_ascii_lowercase()),
            )
        })
        .collect();
    if !unresolved.is_empty() {
        let mut best: Vec<(String, String)> = vec![(String::new(), String::new()); paths.len()];
        pakindex::for_each_entry(assets, |pak, entry| {
            let lower = entry.name.to_ascii_lowercase();
            for (index, prefix) in &unresolved {
                if lower.starts_with(prefix) {
                    let slot = &mut best[*index];
                    if slot.0.is_empty() || entry.name < slot.1 {
                        *slot = (pak.to_owned(), entry.name.clone());
                    }
                }
            }
            Ok(true)
        })?;
        for (index, _) in &unresolved {
            if !best[*index].0.is_empty() {
                results[*index] = Some(best[*index].clone());
            }
        }
    }
    let mut sprites: HashMap<String, String> = HashMap::new();
    for (index, path) in paths.iter().enumerate() {
        let Some((pak, entry)) = &results[index] else {
            continue;
        };
        let pak_path = assets.join(pak);
        let Ok((data, _)) = pakread::read_entry_from_pak_path(&pak_path, pak.clone(), entry) else {
            continue;
        };
        let Some(uri) = data_uri_for(entry, &data) else {
            continue;
        };
        sprites.insert(path.clone(), uri);
    }
    Ok(sprites)
}

// ---- HTML -----------------------------------------------------------------------

fn html_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            _ => out.push(ch),
        }
    }
    out
}

fn num_text(value: f64) -> String {
    let text = format!("{value:.2}");
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text
    }
}

fn css_color(color: Option<&Json>, alpha: Option<f64>) -> String {
    let default = "rgba(255,255,255,0.10)".to_owned();
    let Some(Json::Array(values)) = color else {
        return default;
    };
    let floats: Vec<f64> = values
        .iter()
        .filter_map(|value| match value {
            Json::Float(number) => Some(*number),
            _ => None,
        })
        .collect();
    if floats.len() < 3 || values.len() < 3 {
        return default;
    }
    let channel = |value: f64| -> i64 {
        let scaled = (value * 255.0).round_ties_even() as i64;
        scaled.clamp(0, 255)
    };
    let (r, g, b) = (channel(floats[0]), channel(floats[1]), channel(floats[2]));
    let a = if floats.len() >= 4 {
        floats[3]
    } else {
        alpha.unwrap_or(1.0)
    };
    format!("rgba({r},{g},{b},{a:.3})")
}

/// Render the named model to one self-contained static HTML document.
pub(crate) fn render_html(
    model: &Model,
    title: &str,
    sprites: Option<&HashMap<String, String>>,
) -> String {
    let [cw, ch] = model.canvas_size;
    let empty = HashMap::new();
    let sprites = sprites.unwrap_or(&empty);
    let mut boxes: Vec<String> = Vec::new();
    for element in &model.scene {
        let dashed = if element.unknown_classes.is_empty() {
            ""
        } else {
            " lyshine-unknown-box"
        };
        let transform = if element.rotation == 0.0 {
            String::new()
        } else {
            let [px, py] = element.pivot;
            format!(
                "transform:rotate({}rad);transform-origin:{}% {}%;",
                num_text(element.rotation),
                num_text(px * 100.0),
                num_text(py * 100.0)
            )
        };
        let uri = element
            .sprite
            .as_deref()
            .and_then(|path| sprites.get(path))
            .filter(|uri| !uri.is_empty());
        let image = uri.map_or_else(String::new, |uri| format!("background-image:url({uri});"));
        let style = format!(
            "position:absolute;left:{}px;top:{}px;width:{}px;height:{}px;background:{};{transform}{image}",
            num_text(element.x),
            num_text(element.y),
            num_text(element.w),
            num_text(element.h),
            css_color(element.color.as_ref(), element.alpha)
        );
        let name = if let Some(name) = element.name.as_deref().filter(|name| !name.is_empty()) {
            html_escape(name)
        } else {
            format!("entity {:016x}", element.id)
        };
        let label = format!("<span class=\"lyshine-name\">{name}</span>");
        let text = element
            .text
            .as_deref()
            .filter(|text| !text.is_empty())
            .map_or_else(String::new, |text| {
                format!("<span class=\"lyshine-text\">{}</span>", html_escape(text))
            });
        let mut unknown = String::new();
        for uid in &element.unknown_classes {
            use std::fmt::Write as _;
            let _ = write!(
                unknown,
                "<span class=\"lyshine-unknown\">unknown {}</span>",
                html_escape(uid)
            );
        }
        let sprite_attr = if uri.is_some() {
            format!(
                " data-sprite=\"{}\"",
                html_escape(element.sprite.as_deref().unwrap_or(""))
            )
        } else {
            String::new()
        };
        boxes.push(format!(
            "<div class=\"lyshine-el{dashed}\" data-entity=\"{}\"{sprite_attr} style=\"{style}\">{label}{text}{unknown}</div>",
            element.id
        ));
    }
    let model_json = pyjson::dumps_compact(&model_to_json(model), false).replace('<', "\\u003c");
    let (entities, _named_entities, unknown_entities, positioned, _) = model.counts;
    let unknown_section = if model.unknown_classes.is_empty() && model.unknown_fields.is_empty() {
        String::new()
    } else {
        let mut class_items = String::new();
        for (uid, count) in &model.unknown_classes {
            use std::fmt::Write as _;
            let _ = write!(
                class_items,
                "<li>unknown {} &times;{count}</li>",
                html_escape(uid)
            );
        }
        let mut field_items = String::new();
        for (crc, count) in &model.unknown_fields {
            use std::fmt::Write as _;
            let _ = write!(
                field_items,
                "<li>unknown {} &times;{count}</li>",
                html_escape(crc)
            );
        }
        format!(
            "<details class=\"lyshine-unknowns\"><summary>unknown inventory</summary><h2>classes (uuid)</h2><ul>{}</ul><h2>fields (crc)</h2><ul>{}</ul></details>\n",
            if class_items.is_empty() {
                "<li>none</li>".to_owned()
            } else {
                class_items
            },
            if field_items.is_empty() {
                "<li>none</li>".to_owned()
            } else {
                field_items
            }
        )
    };
    let style = "  body{margin:0;background:#20222a;color:#dfe3ee;font:13px/1.4 system-ui,Segoe UI,Roboto,sans-serif}\n  header{padding:10px 14px;border-bottom:1px solid #333a49}\n  h1{margin:0;font-size:15px}\n  .lyshine-counts{opacity:.75;font-size:12px}\n  .lyshine-canvas{position:relative;margin:14px;overflow:hidden;background:#0d0f14;border:1px solid #333a49;box-shadow:0 0 0 1px #000 inset}\n  .lyshine-el{box-sizing:border-box;border:1px solid rgba(120,190,255,.55);overflow:hidden;color:#fff}\n  .lyshine-unknown-box{border:1px dashed #ff9d5c}\n  .lyshine-name{position:absolute;left:2px;top:1px;font-size:10px;opacity:.8;white-space:nowrap}\n  .lyshine-text{position:absolute;left:2px;bottom:1px;font-size:11px;white-space:nowrap;text-shadow:0 1px 2px #000}\n  .lyshine-unknown{position:absolute;right:2px;bottom:1px;font-size:10px;color:#ffb27a;border:1px dashed #ff9d5c;padding:0 3px;background:rgba(0,0,0,.5)}\n  .lyshine-unknowns{margin:0 14px 20px;padding:8px 12px;border:1px dashed #ff9d5c}\n  .lyshine-unknowns h2{font-size:12px;margin:8px 0 2px}\n  .lyshine-unknowns ul{margin:0;padding-left:18px;columns:3}\n";
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<title>{}</title>\n<style>\n{style}</style>\n</head>\n<body>\n<header>\n<h1>{}</h1>\n<div class=\"lyshine-counts\">canvas {}x{} &middot; {positioned} positioned / {entities} entities ({unknown_entities} with unknown classes) &middot; {} unknown class ids, {} unknown field crcs</div>\n</header>\n<div class=\"lyshine-canvas\" style=\"width:{}px;height:{}px\">\n{}\n</div>\n{unknown_section}<script type=\"application/json\" id=\"lyshine-model\">{model_json}</script>\n</body>\n</html>\n",
        html_escape(title),
        html_escape(title),
        num_text(cw),
        num_text(ch),
        model.unknown_classes.len(),
        model.unknown_fields.len(),
        num_text(cw),
        num_text(ch),
        boxes.join("\n")
    )
}

// ---- editing --------------------------------------------------------------------

fn parse_float(text: &str) -> Option<f64> {
    if let Ok(value) = text.parse::<f64>() {
        return Some(value);
    }
    match text.to_ascii_lowercase().as_str() {
        "infinity" | "+infinity" => Some(f64::INFINITY),
        "-infinity" => Some(f64::NEG_INFINITY),
        "nan" | "+nan" | "-nan" => Some(f64::NAN),
        _ => None,
    }
}

fn parse_floats(text: &str, count: usize) -> Result<Vec<f64>> {
    let parts: Vec<&str> = text
        .trim()
        .split(|ch: char| ch == ',' || ch.is_whitespace())
        .filter(|part| !part.is_empty())
        .collect();
    if parts.len() != count {
        return Err(Error::invalid(format!(
            "expected {count} number(s), got {} in {text:?}",
            parts.len()
        )));
    }
    let mut out = Vec::with_capacity(count);
    for part in parts {
        let value =
            parse_float(part).ok_or_else(|| Error::invalid(format!("not a number: {text:?}")))?;
        out.push(value);
    }
    Ok(out)
}

fn parse_int_base0(text: &str) -> Option<i128> {
    let cleaned: String = text.trim().replace('_', "");
    let (negative, rest) = if let Some(rest) = cleaned.strip_prefix('-') {
        (true, rest)
    } else if let Some(rest) = cleaned.strip_prefix('+') {
        (false, rest)
    } else {
        (false, cleaned.as_str())
    };
    if rest.starts_with("0x") || rest.starts_with("0X") {
        i128::from_str_radix(&rest[2..], 16)
            .ok()
            .map(|v| if negative { -v } else { v })
    } else if rest.starts_with("0o") || rest.starts_with("0O") {
        i128::from_str_radix(&rest[2..], 8)
            .ok()
            .map(|v| if negative { -v } else { v })
    } else if rest.starts_with("0b") || rest.starts_with("0B") {
        i128::from_str_radix(&rest[2..], 2)
            .ok()
            .map(|v| if negative { -v } else { v })
    } else {
        rest.parse::<i128>()
            .ok()
            .map(|v| if negative { -v } else { v })
    }
}

fn encode_leaf_value(
    text: &str,
    leaf_class: Option<&str>,
    field: Option<&str>,
    existing_len: usize,
) -> Result<Vec<u8>> {
    let cls = leaf_class.unwrap_or("").to_lowercase();
    if cls == "float" {
        let values = parse_floats(text, 1)?;
        return Ok((values[0] as f32).to_be_bytes().to_vec());
    }
    if cls == "az::vector2" {
        let values = parse_floats(text, 2)?;
        let mut out = Vec::with_capacity(8);
        out.extend_from_slice(&(values[0] as f32).to_be_bytes());
        out.extend_from_slice(&(values[1] as f32).to_be_bytes());
        return Ok(out);
    }
    if cls == "bool" {
        match text.trim().to_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => return Ok(vec![1]),
            "0" | "false" | "no" | "off" => return Ok(vec![0]),
            _ => return Err(Error::invalid(format!("not a bool: {text:?}"))),
        }
    }
    if cls == "azstd::string" {
        return Ok(text.as_bytes().to_vec());
    }
    if cls == "az::u64" || cls == "entityid" {
        let value = parse_int_base0(text)
            .ok_or_else(|| Error::invalid(format!("not an integer: {text:?}")))?;
        let value =
            u64::try_from(value).map_err(|_| Error::invalid(format!("out of range: {text:?}")))?;
        return Ok(value.to_be_bytes().to_vec());
    }
    if cls == "az::u32" {
        let value = parse_int_base0(text)
            .ok_or_else(|| Error::invalid(format!("not an integer: {text:?}")))?;
        let value =
            u32::try_from(value).map_err(|_| Error::invalid(format!("out of range: {text:?}")))?;
        return Ok(value.to_be_bytes().to_vec());
    }
    if cls == "int" {
        let value = parse_int_base0(text)
            .ok_or_else(|| Error::invalid(format!("not an integer: {text:?}")))?;
        let value =
            i32::try_from(value).map_err(|_| Error::invalid(format!("out of range: {text:?}")))?;
        return Ok(value.to_be_bytes().to_vec());
    }
    if field.is_some_and(|name| name.eq_ignore_ascii_case(FIELD_COLOR))
        && (existing_len == 12 || existing_len == 16)
    {
        let values = parse_floats(text, existing_len / 4)?;
        let mut out = Vec::with_capacity(existing_len);
        for value in values {
            out.extend_from_slice(&(value as f32).to_be_bytes());
        }
        return Ok(out);
    }
    Err(Error::invalid(format!(
        "cannot decode {text:?} as field {} (class {})",
        field.unwrap_or("?"),
        leaf_class.unwrap_or("unknown")
    )))
}

struct Candidate {
    path: Vec<usize>,
    parent_class: Option<String>,
    entity_name: Option<String>,
}

fn field_candidates(canvas: &Canvas, field: &str, maps: &Maps) -> Vec<Candidate> {
    let target = crc32::checksum(field.to_lowercase().as_bytes());
    let mut out = Vec::new();
    fn walk(
        element: &Element,
        parent: Option<&Element>,
        entity_name: Option<&str>,
        path: &[usize],
        target: u32,
        maps: &Maps,
        out: &mut Vec<Candidate>,
    ) {
        if element.value.is_some() && element.name_crc == Some(target) {
            out.push(Candidate {
                path: path.to_vec(),
                parent_class: parent.and_then(|p| class_name(&p.type_id, maps)),
                entity_name: entity_name.map(str::to_owned),
            });
        }
        let next_entity = if class_name(&element.type_id, maps).as_deref() == Some(ENTITY_CLASS) {
            string_field(element, FIELD_NAME, maps)
                .filter(|name| !name.is_empty())
                .or_else(|| entity_name.map(str::to_owned))
        } else {
            entity_name.map(str::to_owned)
        };
        for (index, child) in element.children.iter().enumerate() {
            let mut child_path = path.to_vec();
            child_path.push(index);
            walk(
                child,
                Some(element),
                next_entity.as_deref(),
                &child_path,
                target,
                maps,
                out,
            );
        }
    }
    walk(&canvas.root, None, None, &[], target, maps, &mut out);
    out
}

fn resolve_field_path(
    canvas: &Canvas,
    field: &str,
    where_: Option<&str>,
    maps: &Maps,
) -> Result<Vec<usize>> {
    let mut candidates = field_candidates(canvas, field, maps);
    if candidates.is_empty() {
        return Err(Error::invalid(format!("field not found: '{field}'")));
    }
    if let Some(where_) = where_ {
        let want = where_.to_lowercase();
        candidates.retain(|candidate| {
            candidate
                .parent_class
                .as_deref()
                .is_some_and(|value| value.to_lowercase() == want)
                || candidate
                    .entity_name
                    .as_deref()
                    .is_some_and(|value| value.to_lowercase() == want)
        });
        if candidates.is_empty() {
            return Err(Error::invalid(format!(
                "no '{field}' field under '{where_}'"
            )));
        }
    }
    if candidates.len() > 1 {
        let mut scopes: Vec<String> = candidates
            .iter()
            .flat_map(|candidate| {
                [
                    candidate
                        .parent_class
                        .clone()
                        .unwrap_or_else(|| "?".to_owned()),
                    candidate
                        .entity_name
                        .clone()
                        .unwrap_or_else(|| "?".to_owned()),
                ]
            })
            .collect();
        scopes.sort();
        scopes.dedup();
        let hint = if where_.is_some() {
            "--where did not narrow to one"
        } else {
            "add --where"
        };
        return Err(Error::invalid(format!(
            "field '{field}' is ambiguous ({hint}): matches {} elements [{}]",
            candidates.len(),
            scopes.join(", ")
        )));
    }
    Ok(candidates.remove(0).path)
}

fn element_at_mut<'a>(canvas: &'a mut Canvas, path: &[usize]) -> Option<&'a mut Element> {
    let mut current = &mut canvas.root;
    for &index in path {
        current = current.children.get_mut(index)?;
    }
    Some(current)
}

fn apply_edit(
    canvas: &mut Canvas,
    field: &str,
    value: &str,
    where_: Option<&str>,
    maps: &Maps,
) -> Result<()> {
    let path = resolve_field_path(canvas, field, where_, maps)?;
    let target =
        element_at_mut(canvas, &path).ok_or_else(|| Error::invalid("field element missing"))?;
    let leaf_class = class_name(&target.type_id, maps);
    let name = field_name(target.name_crc, maps);
    let existing_len = target.value.as_ref().map_or(0, Vec::len);
    let encoded = encode_leaf_value(value, leaf_class.as_deref(), name.as_deref(), existing_len)?;
    target.value = Some(encoded);
    Ok(())
}

/// Parse, apply one named-field edit and re-serialize the canvas bytes.
pub(crate) fn edit_canvas_bytes(
    data: &[u8],
    field: &str,
    value: &str,
    where_: Option<&str>,
) -> Result<Vec<u8>> {
    let maps = load_maps(None)?;
    edit_canvas_bytes_with_maps(data, field, value, where_, &maps)
}

/// Same with explicit maps (for tests).
pub(crate) fn edit_canvas_bytes_with_maps(
    data: &[u8],
    field: &str,
    value: &str,
    where_: Option<&str>,
    maps: &Maps,
) -> Result<Vec<u8>> {
    let mut canvas = uicanvas::parse(data)?;
    apply_edit(&mut canvas, field, value, where_, maps)?;
    uicanvas::serialize(&canvas)
}

/// Edit and write a canvas from bytes to a file; nothing is written on error.
pub(crate) fn set_from_data(
    data: &[u8],
    field: &str,
    value: &str,
    where_: Option<&str>,
    out: &Path,
) -> Result<(usize, i64)> {
    let edited = edit_canvas_bytes(data, field, value, where_)?;
    if let Some(parent) = out.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    fs::write(out, &edited)?;
    Ok((edited.len(), edited.len() as i64 - data.len() as i64))
}

/// Edit and write a one-entry patch PAK from bytes; nothing is written on error.
pub(crate) fn patch_from_data(
    entry: &str,
    data: &[u8],
    field: &str,
    value: &str,
    where_: Option<&str>,
    out: &Path,
) -> Result<(usize, i64)> {
    let edited = edit_canvas_bytes(data, field, value, where_)?;
    crate::pakwrite::write_patch(entry, &edited, out, 8)?;
    let reread = pakread::read_entry_from_pak_path(out, "patch".to_owned(), entry)?;
    if reread.0 != edited {
        return Err(Error::invalid(format!(
            "patch pak {} failed verification",
            out.display()
        )));
    }
    Ok((edited.len(), edited.len() as i64 - data.len() as i64))
}

// ---- commands -------------------------------------------------------------------

fn load_model(pak: &str, entry: &str) -> Result<Model> {
    let (data, _) = pakread::read_entry(pak, entry)?;
    let canvas = uicanvas::parse(&data)?;
    build_model(&canvas)
}

fn default_out_dir(paths: &paths::Paths) -> PathBuf {
    paths.state.join("tmp").join("lyshine")
}

#[expect(clippy::fn_params_excessive_bools, reason = "CLI --no-sprites flag")]
fn cmd_render(pak: &str, entry: &str, out: Option<&str>, no_sprites: bool) -> Result<i32> {
    let model = load_model(pak, entry)?;
    let paths = paths::default_paths();
    let sprites = if no_sprites {
        None
    } else {
        let assets = paths::assets_dir(&paths);
        Some(load_sprites_assets(&model, &assets)?)
    };
    let document = render_html(&model, &format!("{pak}::{entry}"), sprites.as_ref());
    let target = out.map_or_else(
        || {
            let stem = Path::new(entry)
                .file_stem()
                .map_or_else(String::new, |name| name.to_string_lossy().to_string());
            default_out_dir(&paths).join(format!("{stem}.html"))
        },
        PathBuf::from,
    );
    if let Some(parent) = target
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)?;
    }
    util::write_text(&target, &document)?;
    println!(
        "wrote {} ({} chars)",
        target.display(),
        document.chars().count()
    );
    Ok(0)
}

fn cmd_set(
    pak: &str,
    entry: &str,
    field: &str,
    value: &str,
    where_: Option<&str>,
    out: Option<&str>,
) -> Result<i32> {
    let (data, _) = pakread::read_entry(pak, entry)?;
    let paths = paths::default_paths();
    let target = out.map_or_else(
        || {
            let stem = Path::new(entry)
                .file_stem()
                .map_or_else(String::new, |name| name.to_string_lossy().to_string());
            default_out_dir(&paths).join(format!("{stem}.edited.dynamicuicanvas"))
        },
        PathBuf::from,
    );
    let (len, delta) = set_from_data(&data, field, value, where_, &target)?;
    println!(
        "wrote {} ({len} bytes, {})",
        target.display(),
        util::signed(delta)
    );
    Ok(0)
}

fn cmd_patch(
    pak: &str,
    entry: &str,
    field: &str,
    value: &str,
    where_: Option<&str>,
    out: &str,
) -> Result<i32> {
    let (data, _) = pakread::read_entry(pak, entry)?;
    let out_path = PathBuf::from(out);
    let (len, _) = patch_from_data(entry, &data, field, value, where_, &out_path)?;
    println!(
        "patch pak written: {} ({len} bytes, entry {entry}, method 8)",
        out_path.display()
    );
    let name = out_path
        .file_name()
        .map_or_else(String::new, |value| value.to_string_lossy().to_string());
    println!(
        "next (client-owned, not run here): copy it to <install>/Assets/ and add 'Assets/{name}' as the FIRST line of <install>/PaksList.lst"
    );
    Ok(0)
}

#[expect(clippy::unnecessary_wraps, reason = "matches other command selftests")]
fn selftest_canvas(pak: &str, entry: &str) -> Result<i32> {
    match load_model(pak, entry) {
        Err(Error::NotFound(_)) => {
            println!("selftest: SKIP (install/PAK not present: {pak})");
            Ok(0)
        }
        Err(error) => {
            println!("selftest: FAIL ({error})");
            Ok(1)
        }
        Ok(model) => {
            let document = render_html(&model, &format!("{pak}::{entry}"), None);
            let checks = [
                (
                    "HTML mentions a UiTransform2dComponent-derived element",
                    document.contains("UiTransform2dComponent"),
                ),
                (
                    "HTML contains a positioned element",
                    document.contains("<div class=\"lyshine-el"),
                ),
                (
                    "HTML embeds the named model",
                    document.contains("id=\"lyshine-model\""),
                ),
                (
                    "HTML is self-contained (no external src/href)",
                    !document.contains("src=\"http") && !document.contains("href=\"http"),
                ),
            ];
            let ok = checks.iter().all(|(_, value)| *value);
            for (name, value) in checks {
                println!("{} {name}", if value { "PASS" } else { "FAIL" });
            }
            println!("selftest: {}", if ok { "OK" } else { "FAIL" });
            Ok(i32::from(!ok))
        }
    }
}

fn selftest() -> Result<i32> {
    selftest_canvas(SELFTEST_CANVAS.0, SELFTEST_CANVAS.1)
}

struct EditOpts {
    field: String,
    value: String,
    where_: Option<String>,
    out: Option<String>,
}

fn edit_opts(args: &[String]) -> Option<EditOpts> {
    let mut field: Option<String> = None;
    let mut value: Option<String> = None;
    let mut where_: Option<String> = None;
    let mut out: Option<String> = None;
    let mut index = 0usize;
    while index < args.len() {
        let key = args[index].as_str();
        let next = args.get(index + 1)?;
        match key {
            "--field" => field = Some(next.clone()),
            "--value" => value = Some(next.clone()),
            "--where" => where_ = Some(next.clone()),
            "--out" => out = Some(next.clone()),
            _ => return None,
        }
        index += 2;
    }
    let field = field.filter(|value| !value.is_empty())?;
    let value = value?;
    Some(EditOpts {
        field,
        value,
        where_,
        out,
    })
}

const USAGE: &str = r"Usage:
    everfall-pak lyshine render <pak> <entry> [--out FILE] [--no-sprites]
    everfall-pak lyshine set <pak> <entry> --field NAME --value VAL [--where NAME] [--out FILE]
    everfall-pak lyshine patch <pak> <entry> --field NAME --value VAL [--where NAME] --out patch.pak
    everfall-pak lyshine selftest";

/// Run the `lyshine` command.
pub(crate) fn run(args: &[String]) -> i32 {
    if args.is_empty() {
        println!("{USAGE}");
        return 2;
    }
    let command = args[0].as_str();
    let option = |name: &str| -> Option<&str> {
        args.iter()
            .position(|arg| arg == name)
            .and_then(|index| args.get(index + 1))
            .map(String::as_str)
    };
    let result = match command {
        "selftest" => selftest(),
        "render" if args.len() >= 3 => cmd_render(
            &args[1],
            &args[2],
            option("--out"),
            args.iter().any(|arg| arg == "--no-sprites"),
        ),
        "set" if args.len() >= 3 => {
            if let Some(opts) = edit_opts(&args[3..]) {
                cmd_set(
                    &args[1],
                    &args[2],
                    &opts.field,
                    &opts.value,
                    opts.where_.as_deref(),
                    opts.out.as_deref(),
                )
            } else {
                println!("{USAGE}");
                return 2;
            }
        }
        "patch" if args.len() >= 3 => match edit_opts(&args[3..]) {
            Some(opts) if opts.out.is_some() => cmd_patch(
                &args[1],
                &args[2],
                &opts.field,
                &opts.value,
                opts.where_.as_deref(),
                opts.out.as_deref().unwrap_or(""),
            ),
            _ => {
                println!("{USAGE}");
                return 2;
            }
        },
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
    use crate::uicanvas::Canvas;

    fn guid(text: &str) -> [u8; 16] {
        let hex: String = text.chars().filter(|c| *c != '-').collect();
        let mut out = [0u8; 16];
        for index in 0..16 {
            out[index] = u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16).expect("guid");
        }
        out
    }

    fn entity_id() -> [u8; 16] {
        guid("75651658-8663-478d-9090-2432dfcafa44")
    }
    fn canvas_id() -> [u8; 16] {
        guid("50b8cf6c-b19a-4d86-afe9-96efb820d422")
    }
    fn transform_id() -> [u8; 16] {
        guid("2751a5a5-3291-4a4d-9fc0-9cb0eb8d1de6")
    }
    fn element_id() -> [u8; 16] {
        guid("4a97d63e-ce7a-45b6-aae4-102db4334688")
    }
    fn anchors_id() -> [u8; 16] {
        guid("65d4346c-fb16-4cb0-9bdc-1185b122c4a9")
    }
    fn offsets_id() -> [u8; 16] {
        guid("f681ba9d-245c-4630-b20e-05dd752fad57")
    }
    fn vec2_id() -> [u8; 16] {
        guid("3d80f623-c85c-4741-90d0-e4e66164e6bf")
    }
    fn float_id() -> [u8; 16] {
        guid("ea2c3e90-afbe-44d4-a90d-faaf79baf93d")
    }
    fn bool_id() -> [u8; 16] {
        guid("a0ca880c-afe4-43cb-926c-59ac48496112")
    }
    fn u64_id() -> [u8; 16] {
        guid("d6597933-47cd-4fc8-b911-63f3e2b0993a")
    }
    fn u32_id() -> [u8; 16] {
        guid("43da906b-7def-4ca8-9790-854106d3f983")
    }
    fn string_id() -> [u8; 16] {
        guid("03aaab3f-5c47-5a66-9ebc-d5fa4db353c9")
    }
    fn entityid_id() -> [u8; 16] {
        guid("6383f1d3-bb27-4e6b-a49a-6409b2059eaa")
    }
    fn unknown_class() -> [u8; 16] {
        guid("00000000-0000-0000-0000-0000000000aa")
    }
    fn unknown_container() -> [u8; 16] {
        guid("00000000-0000-0000-0000-0000000000bb")
    }
    fn text_component() -> [u8; 16] {
        guid("5b3fb2a7-5dc4-4033-a970-001cec85b6c4")
    }
    fn image_component() -> [u8; 16] {
        guid("bdbefd23-dbb4-4726-a32d-4feac24e51f6")
    }
    fn sequence_component() -> [u8; 16] {
        guid("bfac7909-3a56-4980-af7c-261a99d6371b")
    }

    const UNKNOWN_FIELD: u32 = 0xdead_beef;
    const ENTITY_NUMBER: u64 = 0x0a;
    const PANEL_NUMBER: u64 = 0x0c;
    const LABEL_NUMBER: u64 = 0x0d;

    fn crc(name: &str) -> u32 {
        crate::crc32::checksum(name.to_lowercase().as_bytes())
    }

    fn f32_bytes(values: &[f64]) -> Vec<u8> {
        let mut out = Vec::new();
        for value in values {
            out.extend_from_slice(&(*value as f32).to_be_bytes());
        }
        out
    }

    fn el(
        type_id: [u8; 16],
        name: Option<&str>,
        value: Option<&[u8]>,
        children: &[Vec<u8>],
        version: Option<u8>,
    ) -> Vec<u8> {
        let mut flags = 1u8 << 3;
        let mut out = Vec::new();
        if name.is_some() {
            flags |= crate::uicanvas::FLAG_HAS_NAME;
        }
        if version.is_some() {
            flags |= 0x80;
        }
        let mut prefix = Vec::new();
        if let Some(value) = value {
            flags |= crate::uicanvas::FLAG_HAS_VALUE;
            if value.len() <= 7 {
                flags |= value.len() as u8;
            } else {
                let width = if value.len() < 0x100 {
                    1
                } else if value.len() < 0x10000 {
                    2
                } else {
                    4
                };
                flags |= 0x20 | width;
                match width {
                    1 => prefix.push(value.len() as u8),
                    2 => prefix.extend_from_slice(&(value.len() as u16).to_be_bytes()),
                    _ => prefix.extend_from_slice(&(value.len() as u32).to_be_bytes()),
                }
            }
        }
        out.push(flags);
        if let Some(name) = name {
            out.extend_from_slice(&crc(name).to_be_bytes());
        }
        if let Some(version) = version {
            out.push(version);
        }
        out.extend_from_slice(&type_id);
        if let Some(value) = value {
            out.extend_from_slice(&prefix);
            out.extend_from_slice(value);
        }
        for child in children {
            out.extend_from_slice(child);
        }
        out.push(0);
        out
    }

    fn el_with_crc(type_id: [u8; 16], name_crc: u32, value: &[u8]) -> Vec<u8> {
        let flags = (1u8 << 3)
            | crate::uicanvas::FLAG_HAS_NAME
            | crate::uicanvas::FLAG_HAS_VALUE
            | (value.len() as u8);
        let mut out = vec![flags];
        out.extend_from_slice(&name_crc.to_be_bytes());
        out.extend_from_slice(&type_id);
        out.extend_from_slice(value);
        out.push(0);
        out
    }

    fn entity_id_node(name: &str, value: u64) -> Vec<u8> {
        el(
            entityid_id(),
            Some(name),
            None,
            &[el(
                u64_id(),
                Some("Id"),
                Some(&value.to_be_bytes()),
                &[],
                None,
            )],
            None,
        )
    }

    fn transform(
        an: (f64, f64, f64, f64),
        off: (f64, f64, f64, f64),
        extra: &[Vec<u8>],
    ) -> Vec<u8> {
        let mut children = vec![
            el(
                anchors_id(),
                Some("Anchors"),
                None,
                &[
                    el(
                        float_id(),
                        Some("Left"),
                        Some(&f32_bytes(&[an.0])),
                        &[],
                        None,
                    ),
                    el(
                        float_id(),
                        Some("Top"),
                        Some(&f32_bytes(&[an.1])),
                        &[],
                        None,
                    ),
                    el(
                        float_id(),
                        Some("Right"),
                        Some(&f32_bytes(&[an.2])),
                        &[],
                        None,
                    ),
                    el(
                        float_id(),
                        Some("Bottom"),
                        Some(&f32_bytes(&[an.3])),
                        &[],
                        None,
                    ),
                ],
                None,
            ),
            el(
                offsets_id(),
                Some("Offsets"),
                None,
                &[
                    el(
                        float_id(),
                        Some("Left"),
                        Some(&f32_bytes(&[off.0])),
                        &[],
                        None,
                    ),
                    el(
                        float_id(),
                        Some("Top"),
                        Some(&f32_bytes(&[off.1])),
                        &[],
                        None,
                    ),
                    el(
                        float_id(),
                        Some("Right"),
                        Some(&f32_bytes(&[off.2])),
                        &[],
                        None,
                    ),
                    el(
                        float_id(),
                        Some("Bottom"),
                        Some(&f32_bytes(&[off.3])),
                        &[],
                        None,
                    ),
                ],
                None,
            ),
            el(
                vec2_id(),
                Some("Scale"),
                Some(&f32_bytes(&[1.0, 1.0])),
                &[],
                None,
            ),
        ];
        children.extend_from_slice(extra);
        el(transform_id(), Some("Element"), None, &children, None)
    }

    fn synthetic_stream() -> Vec<u8> {
        let panel = el(
            entity_id(),
            None,
            None,
            &[
                entity_id_node("Id", PANEL_NUMBER),
                el(string_id(), Some("Name"), Some(b"Panel"), &[], None),
                el(
                    element_id(),
                    Some("Components"),
                    None,
                    &[
                        transform(
                            (0.0, 0.0, 0.0, 0.0),
                            (0.0, 0.0, 200.0, 100.0),
                            &[el_with_crc(bool_id(), UNKNOWN_FIELD, &[1])],
                        ),
                        el(
                            element_id(),
                            Some("Element"),
                            None,
                            &[
                                el(u32_id(), Some("Id"), Some(&1u32.to_be_bytes()), &[], None),
                                el(
                                    unknown_container(),
                                    None,
                                    None,
                                    &[
                                        entity_id_node("ChildEntityId", LABEL_NUMBER),
                                        el(u64_id(), None, Some(&0u64.to_be_bytes()), &[], None),
                                    ],
                                    None,
                                ),
                            ],
                            None,
                        ),
                        el(
                            element_id(),
                            Some("Element"),
                            None,
                            &[
                                el(string_id(), Some("Text"), Some(b"Hello"), &[], None),
                                el(
                                    unknown_class(),
                                    Some("Color"),
                                    Some(&f32_bytes(&[1.0, 0.0, 0.0, 1.0])),
                                    &[],
                                    None,
                                ),
                                el(
                                    float_id(),
                                    Some("Alpha"),
                                    Some(&f32_bytes(&[1.0])),
                                    &[],
                                    None,
                                ),
                            ],
                            None,
                        ),
                        el(unknown_class(), Some("Element"), None, &[], None),
                    ],
                    None,
                ),
            ],
            None,
        );
        let label = el(
            entity_id(),
            None,
            None,
            &[
                entity_id_node("Id", LABEL_NUMBER),
                el(string_id(), Some("Name"), Some(b"Label"), &[], None),
                el(
                    element_id(),
                    Some("Components"),
                    None,
                    &[
                        transform((0.0, 0.0, 0.0, 0.0), (10.0, 10.0, 50.0, 30.0), &[]),
                        el(
                            element_id(),
                            Some("Element"),
                            None,
                            &[el(string_id(), Some("Text"), Some(b"World"), &[], None)],
                            None,
                        ),
                    ],
                    None,
                ),
            ],
            None,
        );
        let root = el(
            entity_id(),
            None,
            None,
            &[
                entity_id_node("Id", ENTITY_NUMBER),
                el(string_id(), Some("Name"), Some(b"Canvas"), &[], None),
                el(
                    element_id(),
                    Some("Components"),
                    None,
                    &[
                        el(
                            canvas_id(),
                            Some("Element"),
                            None,
                            &[
                                el(
                                    vec2_id(),
                                    Some("CanvasSize"),
                                    Some(&f32_bytes(&[800.0, 600.0])),
                                    &[],
                                    None,
                                ),
                                entity_id_node("RootElement", PANEL_NUMBER),
                            ],
                            None,
                        ),
                        label,
                        panel,
                    ],
                    None,
                ),
            ],
            Some(2),
        );
        let mut out = vec![0u8];
        out.extend_from_slice(&3u32.to_be_bytes());
        out.extend_from_slice(&root);
        out.push(0);
        out
    }

    fn synthetic_ir() -> Canvas {
        uicanvas::parse(&synthetic_stream()).expect("synthetic canvas")
    }

    fn leaf_crc(type_id: [u8; 16], name_crc: u32, value: &[u8]) -> Vec<u8> {
        let mut flags =
            (1u8 << 3) | crate::uicanvas::FLAG_HAS_NAME | crate::uicanvas::FLAG_HAS_VALUE;
        let mut prefix = Vec::new();
        if value.len() > 7 {
            let width = if value.len() < 0x100 {
                1
            } else if value.len() < 0x10000 {
                2
            } else {
                4
            };
            flags |= 0x20 | width;
            match width {
                1 => prefix.push(value.len() as u8),
                2 => prefix.extend_from_slice(&(value.len() as u16).to_be_bytes()),
                _ => prefix.extend_from_slice(&(value.len() as u32).to_be_bytes()),
            }
        } else {
            flags |= value.len() as u8;
        }
        let mut out = vec![flags];
        out.extend_from_slice(&name_crc.to_be_bytes());
        out.extend_from_slice(&type_id);
        out.extend_from_slice(&prefix);
        out.extend_from_slice(value);
        out.push(0);
        out
    }

    fn sprite_blob(path: &str) -> Vec<u8> {
        let sprite_guid = [
            0x59, 0xd5, 0xe2, 0x0b, 0x34, 0xdb, 0x4d, 0x8e, 0xb8, 0x67, 0xd3, 0x3c, 0xc2, 0x55,
            0x63, 0x55,
        ];
        let mut out = vec![0u8; 32];
        out.extend_from_slice(&sprite_guid);
        out.extend_from_slice(&(path.len() as u64).to_be_bytes());
        out.extend_from_slice(path.as_bytes());
        out
    }

    fn sprite_stream(sprite: Option<&str>, sequence: Option<&str>) -> Vec<u8> {
        let mut comps = vec![transform(
            (0.0, 0.0, 0.0, 0.0),
            (0.0, 0.0, 200.0, 100.0),
            &[],
        )];
        if let Some(sprite) = sprite {
            comps.push(el(
                image_component(),
                Some("Element"),
                None,
                &[leaf_crc(
                    unknown_class(),
                    SPRITE_REF_CRC,
                    &sprite_blob(sprite),
                )],
                None,
            ));
        }
        if let Some(sequence) = sequence {
            comps.push(el(
                sequence_component(),
                Some("Element"),
                None,
                &[leaf_crc(
                    string_id(),
                    SEQUENCE_SPRITE_CRC,
                    sequence.as_bytes(),
                )],
                None,
            ));
        }
        let widget = el(
            entity_id(),
            None,
            None,
            &[
                entity_id_node("Id", 0x31),
                el(string_id(), Some("Name"), Some(b"Widget"), &[], None),
                el(element_id(), Some("Components"), None, &comps, None),
            ],
            None,
        );
        let root = el(
            entity_id(),
            None,
            None,
            &[
                entity_id_node("Id", ENTITY_NUMBER),
                el(string_id(), Some("Name"), Some(b"Canvas"), &[], None),
                el(
                    element_id(),
                    Some("Components"),
                    None,
                    &[
                        el(
                            canvas_id(),
                            Some("Element"),
                            None,
                            &[
                                el(
                                    vec2_id(),
                                    Some("CanvasSize"),
                                    Some(&f32_bytes(&[800.0, 600.0])),
                                    &[],
                                    None,
                                ),
                                entity_id_node("RootElement", 0x31),
                            ],
                            None,
                        ),
                        widget,
                    ],
                    None,
                ),
            ],
            Some(2),
        );
        let mut out = vec![0u8];
        out.extend_from_slice(&3u32.to_be_bytes());
        out.extend_from_slice(&root);
        out.push(0);
        out
    }

    fn tiny_rgba8_dds(width: u32, height: u32) -> Vec<u8> {
        let mut header = vec![0u8; 128];
        header[0..4].copy_from_slice(b"DDS ");
        header[4..8].copy_from_slice(&124u32.to_le_bytes());
        header[8..12].copy_from_slice(&0x1007u32.to_le_bytes());
        header[12..16].copy_from_slice(&height.to_le_bytes());
        header[16..20].copy_from_slice(&width.to_le_bytes());
        header[20..24].copy_from_slice(&0u32.to_le_bytes());
        header[24..28].copy_from_slice(&0u32.to_le_bytes());
        header[28..32].copy_from_slice(&1u32.to_le_bytes());
        header[76..80].copy_from_slice(&32u32.to_le_bytes());
        header[80..84].copy_from_slice(&0x41u32.to_le_bytes());
        header[84..88].copy_from_slice(&0u32.to_le_bytes());
        header[88..92].copy_from_slice(&32u32.to_le_bytes());
        header[92..96].copy_from_slice(&0x0000_00ffu32.to_le_bytes());
        header[96..100].copy_from_slice(&0x0000_ff00u32.to_le_bytes());
        header[100..104].copy_from_slice(&0x00ff_0000u32.to_le_bytes());
        header[104..108].copy_from_slice(&0xff00_0000u32.to_le_bytes());
        let mut out = header;
        for _ in 0..width * height {
            out.extend_from_slice(&[0, 0, 255, 255]);
        }
        out
    }

    fn unique_stream() -> Vec<u8> {
        let widget = el(
            entity_id(),
            None,
            None,
            &[
                entity_id_node("Id", 0x21),
                el(string_id(), Some("Name"), Some(b"Widget"), &[], None),
                el(
                    element_id(),
                    Some("Components"),
                    None,
                    &[
                        transform(
                            (0.0, 0.0, 1.0, 1.0),
                            (0.0, 0.0, 0.0, 0.0),
                            &[
                                el(
                                    float_id(),
                                    Some("Rotation"),
                                    Some(&f32_bytes(&[0.0])),
                                    &[],
                                    None,
                                ),
                                el(
                                    vec2_id(),
                                    Some("Pivot"),
                                    Some(&f32_bytes(&[0.5, 0.5])),
                                    &[],
                                    None,
                                ),
                                el(bool_id(), Some("ScaleToDevice"), Some(&[1]), &[], None),
                            ],
                        ),
                        el(
                            text_component(),
                            Some("Element"),
                            None,
                            &[
                                el(string_id(), Some("Text"), Some(b"Hello"), &[], None),
                                el(
                                    unknown_class(),
                                    Some("Color"),
                                    Some(&f32_bytes(&[1.0, 1.0, 1.0, 1.0])),
                                    &[],
                                    None,
                                ),
                            ],
                            None,
                        ),
                    ],
                    None,
                ),
            ],
            Some(2),
        );
        let mut out = vec![0u8];
        out.extend_from_slice(&3u32.to_be_bytes());
        out.extend_from_slice(&widget);
        out.push(0);
        out
    }

    fn leaf_values(canvas: &Canvas) -> Vec<(Option<u32>, Vec<u8>)> {
        let mut out = Vec::new();
        fn walk(element: &Element, out: &mut Vec<(Option<u32>, Vec<u8>)>) {
            if let Some(value) = &element.value {
                out.push((element.name_crc, value.clone()));
            }
            for child in &element.children {
                walk(child, out);
            }
        }
        walk(&canvas.root, &mut out);
        out
    }

    fn find_leaf<'a>(canvas: &'a Canvas, name: &str) -> Option<&'a Element> {
        let target = crc(name);
        fn walk(element: &Element, target: u32) -> Option<&Element> {
            if element.name_crc == Some(target) {
                return Some(element);
            }
            for child in &element.children {
                if let Some(found) = walk(child, target) {
                    return Some(found);
                }
            }
            None
        }
        walk(&canvas.root, target)
    }

    #[test]
    fn naming_maps_classes_and_fields() {
        let maps = load_maps(None).expect("maps");
        assert_eq!(
            class_name(&transform_id(), &maps).as_deref(),
            Some("LyShine::UiTransform2dComponent")
        );
        assert_eq!(
            class_name(&vec2_id(), &maps).as_deref(),
            Some("AZ::Vector2")
        );
        assert_eq!(class_name(&unknown_class(), &maps), None);
        assert_eq!(
            field_label(Some(crc("Left")), &maps).as_deref(),
            Some("Left")
        );
        assert_eq!(
            field_label(Some(crc("CanvasSize")), &maps).as_deref(),
            Some("CanvasSize")
        );
        assert_eq!(
            field_label(Some(crc("ChildEntityId")), &maps).as_deref(),
            Some("ChildEntityId")
        );
        assert_eq!(
            field_label(Some(UNKNOWN_FIELD), &maps).as_deref(),
            Some("unknown deadbeef")
        );
        assert_eq!(field_name(Some(UNKNOWN_FIELD), &maps), None);
    }

    #[test]
    fn decode_leaf_types() {
        assert_eq!(
            decode_leaf(
                Some("CanvasSize"),
                Some("AZ::Vector2"),
                Some(&f32_bytes(&[800.0, 600.0]))
            ),
            Json::Array(vec![Json::Float(800.0), Json::Float(600.0)])
        );
        assert_eq!(
            decode_leaf(Some("Alpha"), Some("float"), Some(&f32_bytes(&[0.5]))),
            Json::Float(0.5)
        );
        assert_eq!(
            decode_leaf(Some("Flag"), Some("bool"), Some(&[1])),
            Json::Bool(true)
        );
        assert_eq!(
            decode_leaf(Some("Text"), Some("AZStd::string"), Some(b"Hello")),
            Json::Str("Hello".to_owned())
        );
        assert_eq!(
            decode_leaf(None, None, Some(&[1, 2])),
            Json::object(vec![
                ("bytes", Json::from(2usize)),
                ("hex", Json::Str("0102".to_owned()))
            ])
        );
    }

    #[test]
    fn synthetic_model_resolves_canvas_entities_scene_text_and_unknowns() {
        let model = build_model(&synthetic_ir()).expect("model");
        assert_eq!(model.canvas_size, [800.0, 600.0]);
        assert_eq!(model.root_entity_id, Some(PANEL_NUMBER));
        assert_eq!(model.counts.0, 3);
        assert_eq!(model.scene.len(), 2);
        let panel = model
            .scene
            .iter()
            .find(|s| s.name.as_deref() == Some("Panel"))
            .expect("panel");
        assert_eq!((panel.x, panel.w), (0.0, 200.0));
        let label = model
            .scene
            .iter()
            .find(|s| s.name.as_deref() == Some("Label"))
            .expect("label");
        assert_eq!((label.x, label.w), (10.0, 40.0));
        assert_eq!(panel.text.as_deref(), Some("Hello"));
        assert_eq!(
            panel.color,
            Some(Json::Array(vec![
                Json::Float(1.0),
                Json::Float(0.0),
                Json::Float(0.0),
                Json::Float(1.0)
            ]))
        );
        assert_eq!(label.text.as_deref(), Some("World"));
        assert!(
            model
                .unknown_fields
                .iter()
                .any(|(key, _)| key == "deadbeef")
        );
        let unknown_name = uicanvas::uuid_string(&unknown_class());
        assert!(
            model
                .unknown_classes
                .iter()
                .any(|(key, _)| *key == unknown_name)
        );
    }

    #[test]
    fn render_html_boxes_style_unknowns_and_escaping() {
        let mut model = build_model(&synthetic_ir()).expect("model");
        let document = render_html(&model, "synthetic", None);
        assert_eq!(
            document.matches("class=\"lyshine-el").count(),
            model.scene.len()
        );
        assert!(document.contains("position:absolute;left:0px;top:0px;width:200px;height:100px"));
        assert!(document.contains("UiTransform2dComponent"));
        assert!(document.contains("id=\"lyshine-model\""));
        let before_model = document.split("lyshine-model").next().unwrap_or("");
        assert!(!before_model.contains("http://"));
        assert_eq!(
            document
                .matches("class=\"lyshine-el lyshine-unknown-box\"")
                .count(),
            1
        );
        let unknown_name = uicanvas::uuid_string(&unknown_class());
        assert!(document.contains(&format!("unknown {unknown_name}")));
        assert!(document.contains("unknown deadbeef"));
        let unknown_container = uicanvas::uuid_string(&unknown_container());
        assert!(document.contains(&unknown_container));
        model.scene[0].text = Some("<script>alert(1)</script>".to_owned());
        let escaped = render_html(&model, "synthetic", None);
        assert!(escaped.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    }

    #[test]
    fn edits_change_only_the_target_and_recompute_size() {
        let data = unique_stream();
        assert_eq!(
            uicanvas::serialize(&uicanvas::parse(&data).expect("parse")).expect("serialize"),
            data
        );
        let edits = [
            ("Rotation", "1.5", crc("Rotation"), f32_bytes(&[1.5])),
            ("Pivot", "0.25,0.75", crc("Pivot"), f32_bytes(&[0.25, 0.75])),
            ("ScaleToDevice", "false", crc("ScaleToDevice"), vec![0]),
            ("Text", "Hola!", crc("Text"), b"Hola!".to_vec()),
            (
                "Color",
                "0.5,0.25,0.1,1.0",
                crc("Color"),
                f32_bytes(&[0.5, 0.25, 0.1, 1.0]),
            ),
        ];
        for (field, value, expected_crc, expected_value) in edits {
            let after = edit_canvas_bytes(&data, field, value, None).expect("edit");
            assert_eq!(after.len(), data.len(), "{field}");
            let before_leaves = leaf_values(&uicanvas::parse(&data).expect("parse"));
            let after_leaves = leaf_values(&uicanvas::parse(&after).expect("parse"));
            assert_eq!(before_leaves.len(), after_leaves.len());
            let changed: Vec<usize> = (0..before_leaves.len())
                .filter(|&i| before_leaves[i] != after_leaves[i])
                .collect();
            assert_eq!(changed.len(), 1, "{field}");
            assert_eq!(after_leaves[changed[0]].0, Some(expected_crc));
            assert_eq!(after_leaves[changed[0]].1, expected_value, "{field}");
        }
        let after = edit_canvas_bytes(&data, "Text", "Hello world!", None).expect("edit");
        assert_eq!(after.len(), data.len() + 8);
        let canvas = uicanvas::parse(&after).expect("parse");
        let node = find_leaf(&canvas, "Text").expect("Text leaf");
        assert_eq!(node.value.as_deref(), Some(&b"Hello world!"[..]));
        assert_ne!(node.flags & crate::uicanvas::FLAG_EXTRA_SIZE_FIELD, 0);
        assert_eq!(node.flags & crate::uicanvas::VALUE_SIZE_MASK, 1);
    }

    #[test]
    fn edits_fail_closed_and_where_disambiguates() {
        let data = unique_stream();
        assert!(edit_canvas_bytes(&data, "NoSuchField", "1", None).is_err());
        assert!(edit_canvas_bytes(&data, "Rotation", "not-a-number", None).is_err());
        let synthetic = synthetic_stream();
        assert!(edit_canvas_bytes(&synthetic, "Name", "Renamed", None).is_err());
        let after = edit_canvas_bytes(&synthetic, "Name", "Panel2", Some("Panel")).expect("where");
        let leaves = leaf_values(&uicanvas::parse(&after).expect("parse"));
        let names: Vec<Vec<u8>> = leaves
            .iter()
            .filter(|(name_crc, _)| *name_crc == Some(crc("Name")))
            .map(|(_, value)| value.clone())
            .collect();
        assert!(names.iter().any(|value| value == b"Panel2"));
        assert!(names.iter().any(|value| value == b"Label"));
        let after = edit_canvas_bytes(&data, "Text", "World", Some("LyShine::UiTextComponent"))
            .expect("where class");
        assert_eq!(
            find_leaf(&uicanvas::parse(&after).expect("parse"), "Text")
                .and_then(|node| node.value.as_deref()),
            Some(&b"World"[..])
        );
    }

    #[test]
    fn set_and_patch_commands_write_only_after_success() {
        let temp = TempDir::new("lyshine-edit");
        let data = unique_stream();
        let missing = temp.path().join("missing.dynamicuicanvas");
        assert!(set_from_data(&data, "NoSuchField", "1", None, &missing).is_err());
        assert!(!missing.exists());
        let out = temp.path().join("edited.dynamicuicanvas");
        set_from_data(&data, "Rotation", "1.5", None, &out).expect("set");
        assert_eq!(
            std::fs::read(&out).expect("read"),
            edit_canvas_bytes(&data, "Rotation", "1.5", None).expect("expected")
        );
        let patch = temp.path().join("patch.pak");
        patch_from_data("e", &data, "Text", "Hello world!", None, &patch).expect("patch");
        let (bytes, _) =
            pakread::read_entry_from_pak_path(&patch, "patch".to_owned(), "e").expect("reread");
        assert_eq!(
            bytes,
            edit_canvas_bytes(&data, "Text", "Hello world!", None).expect("expected")
        );
    }

    #[test]
    fn sprite_paths_model_and_html_embedding() {
        assert_eq!(
            sprite_ref_path(Some(&sprite_blob("lyshineui/a/b.dds"))).as_deref(),
            Some("lyshineui/a/b.dds")
        );
        assert_eq!(sprite_ref_path(None), None);
        assert_eq!(sprite_ref_path(Some(&[0u8; 56])), None);
        let blob = sprite_blob("lyshineui/a/b.dds");
        assert_eq!(sprite_ref_path(Some(&blob[..blob.len() - 3])), None);
        assert_eq!(sprite_ref_path(Some(&blob[..40])), None);
        let model = build_model(
            &uicanvas::parse(&sprite_stream(Some("lyshineui/a/b.dds"), None)).expect("parse"),
        )
        .expect("model");
        let sprites: Vec<&str> = model
            .scene
            .iter()
            .filter_map(|entry| entry.sprite.as_deref())
            .collect();
        assert_eq!(sprites, vec!["lyshineui/a/b.dds"]);
        let sequence = build_model(
            &uicanvas::parse(&sprite_stream(None, Some("lyshineui/images/seq"))).expect("parse"),
        )
        .expect("model");
        let sprites: Vec<&str> = sequence
            .scene
            .iter()
            .filter_map(|entry| entry.sprite.as_deref())
            .collect();
        assert_eq!(sprites, vec!["lyshineui/images/seq"]);
        let plain = build_model(&synthetic_ir()).expect("model");
        assert!(plain.scene.iter().all(|entry| entry.sprite.is_none()));
        let mut map = HashMap::new();
        map.insert(
            "lyshineui/a/b.dds".to_owned(),
            "data:image/png;base64,AAAA".to_owned(),
        );
        let document = render_html(&model, "synthetic", Some(&map));
        assert!(document.contains("background-image:url(data:image/png;base64,AAAA)"));
        assert!(document.contains("data-sprite=\"lyshineui/a/b.dds\""));
        assert!(!render_html(&model, "synthetic", None).contains("background-image"));
        let mut other = HashMap::new();
        other.insert(
            "other/path.dds".to_owned(),
            "data:image/png;base64,AAAA".to_owned(),
        );
        assert!(!render_html(&model, "synthetic", Some(&other)).contains("background-image"));
    }

    #[test]
    fn sprite_index_and_data_uri_helpers() {
        let entries = vec![IndexEntry {
            pak: "DataStrm-part3.pak".to_owned(),
            path: "lyshineui/a/b.dds".to_owned(),
        }];
        assert_eq!(
            sprite_entry("lyshineui/a/b.dds", &entries),
            Some((
                "DataStrm-part3.pak".to_owned(),
                "lyshineui/a/b.dds".to_owned()
            ))
        );
        let frames = vec![
            IndexEntry {
                pak: "P.pak".to_owned(),
                path: "lyshineui/images/seq/blue_01.dds".to_owned(),
            },
            IndexEntry {
                pak: "P.pak".to_owned(),
                path: "lyshineui/images/seq/blue_00.dds".to_owned(),
            },
        ];
        assert_eq!(
            sprite_entry("lyshineui/images/seq", &frames),
            Some((
                "P.pak".to_owned(),
                "lyshineui/images/seq/blue_00.dds".to_owned()
            ))
        );
        assert_eq!(sprite_entry("nope/none.dds", &[]), None);
        let png = b"\x89PNG\r\n\x1a\nhello";
        let uri = sprite_data_uri("P.pak", "a/b.png", |_, _| Some(png.to_vec())).expect("uri");
        assert_eq!(
            uri,
            format!("data:image/png;base64,{}", crate::base64::encode(png))
        );
        let uri =
            sprite_data_uri("P.pak", "a/b.dds", |_, _| Some(tiny_rgba8_dds(2, 2))).expect("uri");
        assert!(uri.starts_with("data:image/png;base64,"));
        let model = build_model(
            &uicanvas::parse(&sprite_stream(Some("lyshineui/a/b.png"), None)).expect("parse"),
        )
        .expect("model");
        let entries = vec![IndexEntry {
            pak: "P.pak".to_owned(),
            path: "lyshineui/a/b.png".to_owned(),
        }];
        let sprites = load_sprites(&model, &entries, |_, _| {
            Some(b"\x89PNG\r\n\x1a\nx".to_vec())
        });
        assert_eq!(sprites.len(), 1);
        assert_eq!(sprites[0].0, "lyshineui/a/b.png");
    }

    #[test]
    fn absent_install_selftest_skips() {
        assert_eq!(
            selftest_canvas(
                "definitely-absent-part99.pak",
                "lyshineui/benchmark/fpsscreen.dynamicuicanvas"
            )
            .expect("selftest"),
            0
        );
    }
}
