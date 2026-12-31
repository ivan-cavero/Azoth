//! Reading scene recordings, identity pointers and input steps.
use crate::client::Result;
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

/// One animation layer's state in a frame.
#[derive(Clone, Debug)]
pub(crate) struct Layer {
    state: i64,
    sequence: Option<i64>,
    clock: f64,
}

impl Layer {
    fn name(&self) -> String {
        match self.sequence {
            Some(sequence) => format!("{}:{sequence}", self.state),
            None => "rest".to_owned(),
        }
    }
}

/// One sample of a client's recording.
#[derive(Debug)]
pub(crate) struct Frame {
    pub(crate) ms: i64,
    pub(crate) feet: [f64; 3],
    pub(crate) camera_turn: [f64; 4],
    pub(crate) words: Vec<u64>,
    layers: BTreeMap<String, Vec<Option<Layer>>>,
    pub(crate) others: BTreeMap<String, [f64; 3]>,
}

/// A full input-timeline recording.
#[derive(Debug)]
pub(crate) struct Recording {
    pub(crate) frames: Vec<Frame>,
}

impl Recording {
    pub(crate) fn at(&self, ms: i64) -> &Frame {
        let index = self.frames.partition_point(|frame| frame.ms <= ms);
        let index = index.saturating_sub(1).min(self.frames.len() - 1);
        &self.frames[index]
    }

    pub(crate) fn has_layer(&self, body: &str) -> bool {
        self.frames
            .iter()
            .any(|frame| frame.layers.contains_key(body))
    }

    pub(crate) fn has_other(&self, body: &str) -> bool {
        self.frames
            .iter()
            .any(|frame| frame.others.contains_key(body))
    }

    /// Body keys present in the animation layers.
    pub(crate) fn body_keys(&self) -> Vec<String> {
        let mut keys = std::collections::BTreeSet::new();
        for frame in &self.frames {
            keys.extend(frame.layers.keys().cloned());
        }
        keys.into_iter().collect()
    }

    /// Body keys present in the other-player positions.
    pub(crate) fn other_keys(&self) -> Vec<String> {
        let mut keys = std::collections::BTreeSet::new();
        for frame in &self.frames {
            keys.extend(frame.others.keys().cloned());
        }
        keys.into_iter().collect()
    }
}

/// One row of `steps.csv`.
#[derive(Debug)]
pub(crate) struct Step {
    pub(crate) sent_ms: i64,
    pub(crate) action: String,
    pub(crate) kind: String,
    pub(crate) name: String,
}

/// One client's identity pointers from `identity.json`.
#[derive(Clone, Debug)]
pub(crate) struct IdentityEntry {
    pub(crate) place: Option<String>,
    pub(crate) own: Option<String>,
    pub(crate) seen: Option<String>,
    pub(crate) ok: bool,
}

/// One stretch of an animation layer playing one sequence.
#[derive(Clone, Debug)]
pub(crate) struct Run {
    pub(crate) name: String,
    pub(crate) first: i64,
    pub(crate) last_clock: f64,
    pub(crate) last_ms: i64,
    pub(crate) end: Option<i64>,
}

impl Run {
    pub(crate) fn length(&self) -> i64 {
        self.end.unwrap_or(self.last_ms) - self.first
    }
}

fn layer_value<const N: usize>(value: Option<&Value>) -> Option<[f64; N]> {
    let array = value?.as_array()?;
    if array.len() < N {
        return None;
    }
    let mut out = [0.0; N];
    for (slot, item) in out.iter_mut().zip(array) {
        *slot = item.as_f64()?;
    }
    Some(out)
}

fn parse_layer(value: &Value) -> Option<Layer> {
    let array = value.as_array()?;
    let state = array.first().and_then(Value::as_i64).unwrap_or(0);
    let sequence = array.get(1).and_then(Value::as_i64);
    let clock = array.get(2).and_then(Value::as_f64).unwrap_or(0.0);
    Some(Layer {
        state,
        sequence,
        clock,
    })
}

fn parse_frame(value: &Value) -> std::result::Result<Frame, String> {
    let ms = value
        .get("ms")
        .and_then(Value::as_i64)
        .ok_or_else(|| "missing ms".to_owned())?;
    let feet =
        layer_value::<3>(value.get("feet")).ok_or_else(|| "feet needs three numbers".to_owned())?;
    let camera_turn = layer_value::<4>(value.get("camera_turn"))
        .ok_or_else(|| "camera_turn needs four numbers".to_owned())?;
    let words = value
        .get("words")
        .and_then(Value::as_array)
        .map_or_default(|list| {
            list.iter()
                .map(|word| word.as_u64().unwrap_or(0))
                .collect::<Vec<_>>()
        });
    let mut layers = BTreeMap::new();
    if let Some(map) = value.get("layers").and_then(Value::as_object) {
        for (body, list) in map {
            let entries = list
                .as_array()
                .map_or_default(|list| list.iter().map(parse_layer).collect());
            layers.insert(body.clone(), entries);
        }
    }
    let mut others = BTreeMap::new();
    if let Some(map) = value.get("others").and_then(Value::as_object) {
        for (body, position) in map {
            if let Some(feet) = layer_value::<3>(Some(position)) {
                others.insert(body.clone(), feet);
            }
        }
    }
    Ok(Frame {
        ms,
        feet,
        camera_turn,
        words,
        layers,
        others,
    })
}

/// Reads one recording JSON file.
pub(crate) fn load_recording(path: &Path) -> Result<Recording> {
    let text =
        fs::read_to_string(path).map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
    let root: Value = serde_json::from_str(&text)
        .map_err(|e| format!("{}: invalid JSON: {e}", path.display()))?;
    let frames = root
        .get("frames")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{}: missing frames array", path.display()))?;
    let mut parsed = Vec::with_capacity(frames.len());
    for (index, frame) in frames.iter().enumerate() {
        let frame =
            parse_frame(frame).map_err(|e| format!("{} frame {index}: {e}", path.display()))?;
        parsed.push(frame);
    }
    if parsed.is_empty() {
        return Err(format!("{}: no frames", path.display()).into());
    }
    Ok(Recording { frames: parsed })
}

/// Reads `identity.json` beside the scene, else in its parent folder.
pub(crate) fn load_identity(dir: &Path) -> Result<Option<BTreeMap<String, IdentityEntry>>> {
    let local = dir.join("identity.json");
    let path: PathBuf = if local.is_file() {
        local
    } else if let Some(parent) = dir.parent() {
        let parent = parent.join("identity.json");
        if !parent.is_file() {
            return Ok(None);
        }
        parent
    } else {
        return Ok(None);
    };
    let text =
        fs::read_to_string(&path).map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
    let root: Value = serde_json::from_str(&text)
        .map_err(|e| format!("{}: invalid JSON: {e}", path.display()))?;
    let map = root
        .as_object()
        .ok_or_else(|| format!("{}: expected an object", path.display()))?;
    let mut out = BTreeMap::new();
    for (label, value) in map {
        let field = |name: &str| {
            value
                .get(name)
                .and_then(Value::as_str)
                .map(ToOwned::to_owned)
        };
        out.insert(
            label.clone(),
            IdentityEntry {
                place: field("place"),
                own: field("own"),
                seen: field("seen"),
                ok: value.get("ok").and_then(Value::as_bool).unwrap_or(true),
            },
        );
    }
    Ok(Some(out))
}

/// Reads the actions of `steps.csv`.
pub(crate) fn load_steps(path: &Path) -> Result<Vec<Step>> {
    let text =
        fs::read_to_string(path).map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
    let mut steps = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if index == 0 || line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.splitn(3, ',');
        let _planned = parts.next();
        let sent = parts.next().ok_or_else(|| {
            format!(
                "{} line {}: missing sent_unix_ms",
                path.display(),
                index + 1
            )
        })?;
        let action = parts
            .next()
            .ok_or_else(|| format!("{} line {}: missing action", path.display(), index + 1))?;
        let sent_ms: i64 = sent.trim().parse().map_err(|_| {
            format!(
                "{} line {}: bad sent_unix_ms {:?}",
                path.display(),
                index + 1,
                sent.trim()
            )
        })?;
        let action = action.trim().to_owned();
        let mut words = action.split_whitespace();
        let kind = words.next().unwrap_or_default().to_owned();
        let name = words.next().unwrap_or_default().to_owned();
        steps.push(Step {
            sent_ms,
            action,
            kind,
            name,
        });
    }
    Ok(steps)
}

fn action_bits(kind: &str, name: &str) -> Option<&'static [u32]> {
    match (kind, name) {
        ("key", "w") => Some(&[542]),
        ("key", "s") => Some(&[250]),
        ("key", "a") => Some(&[288]),
        ("key", "d") => Some(&[540]),
        ("key", "shift") => Some(&[322]),
        ("key", "space") => Some(&[184]),
        ("key", "1") => Some(&[456]),
        ("key", "2") => Some(&[205]),
        ("key", "0x29") => Some(&[428]),
        ("key", "r") => Some(&[115]),
        ("button", "left") => Some(&[168, 191]),
        ("button", "right") => Some(&[126]),
        _ => None,
    }
}

fn bit_on(frame: &Frame, bit: u32) -> bool {
    frame
        .words
        .get((bit >> 5) as usize)
        .is_some_and(|word| (word >> (bit & 31)) & 1 != 0)
}

fn bits_on(frame: &Frame, bits: &[u32]) -> bool {
    bits.iter().any(|bit| bit_on(frame, *bit))
}

/// Moves a step's sent time to the matching input edge in the recorded words.
pub(crate) fn snap_time(actor: &Recording, step: &Step) -> i64 {
    let Some(bits) = action_bits(&step.kind, &step.name) else {
        return step.sent_ms;
    };
    let mut best: Option<(i64, i64)> = None;
    for pair in actor.frames.windows(2) {
        let [previous, current] = pair else {
            continue;
        };
        if bits_on(current, bits) && !bits_on(previous, bits) {
            let edge = current.ms;
            let distance = (edge - step.sent_ms).abs();
            if edge >= step.sent_ms - 200
                && edge <= step.sent_ms + 600
                && best.is_none_or(|(old, _)| distance < old)
            {
                best = Some((distance, edge));
            }
        }
    }
    best.map_or(step.sent_ms, |(_, edge)| edge)
}

/// Splits a layer's samples into runs of one sequence.
pub(crate) fn runs(recording: &Recording, body: &str, layer: usize) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    for frame in &recording.frames {
        let Some(entry) = frame
            .layers
            .get(body)
            .and_then(|layers| layers.get(layer))
            .and_then(Option::as_ref)
        else {
            continue;
        };
        let name = entry.name();
        if let Some(last) = out.last_mut()
            && last.name == name
            && (name == "rest" || entry.clock >= last.last_clock - 0.1)
        {
            last.last_clock = entry.clock;
            last.last_ms = frame.ms;
            continue;
        }
        if let Some(last) = out.last_mut() {
            last.end = Some(frame.ms);
        }
        out.push(Run {
            name,
            first: frame.ms,
            last_clock: entry.clock,
            last_ms: frame.ms,
            end: None,
        });
    }
    out
}

/// Picks the identity entry from `--actor` or the unique one whose own body is recorded.
pub(crate) fn select_identity<'a>(
    identity: &'a BTreeMap<String, IdentityEntry>,
    actor_label: Option<&str>,
    actor: &Recording,
) -> Option<&'a IdentityEntry> {
    if let Some(label) = actor_label {
        return identity.get(label).or_else(|| {
            identity
                .iter()
                .find_map(|(name, entry)| name.eq_ignore_ascii_case(label).then_some(entry))
        });
    }
    let matches = identity
        .values()
        .filter(|entry| entry.ok && entry.own.as_deref().is_some_and(|own| actor.has_layer(own)))
        .collect::<Vec<_>>();
    (matches.len() == 1).then(|| matches[0])
}

/// Names of the keys pressed in a frame.
pub(crate) fn keys_pressed(frame: &Frame) -> String {
    const NAMED: [(u32, &str); 12] = [
        (542, "w"),
        (250, "s"),
        (288, "a"),
        (540, "d"),
        (168, "left"),
        (126, "right"),
        (322, "dodge"),
        (184, "jump"),
        (428, "sheathe"),
        (456, "w1"),
        (205, "w2"),
        (115, "r"),
    ];
    let names = NAMED
        .iter()
        .filter(|(bit, _)| bit_on(frame, *bit))
        .map(|(_, name)| *name)
        .collect::<Vec<_>>();
    if names.is_empty() {
        "-".to_owned()
    } else {
        names.join("+")
    }
}

/// Animation name per layer for one body.
pub(crate) fn layer_names(frame: &Frame, body: &str) -> Vec<String> {
    frame.layers.get(body).map_or_default(|layers| {
        layers
            .iter()
            .map(|layer| layer.as_ref().map_or_else(|| "-".to_owned(), Layer::name))
            .collect()
    })
}
