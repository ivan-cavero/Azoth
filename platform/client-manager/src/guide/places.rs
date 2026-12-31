//! Named test places and routes read from `platform/client-manager/places.json`.
use crate::client::{self, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, path::PathBuf};

/// A named test place in server coordinates, ordered by its source recording.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct PlaceMark {
    pub(crate) x: f32,
    pub(crate) y: f32,
    #[serde(default)]
    pub(crate) yaw: Option<f32>,
    #[serde(default)]
    pub(crate) source: String,
}

/// A named walk made of waypoints, run in order before the final target.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct RouteMark {
    pub(crate) points: Vec<[f32; 2]>,
    #[serde(default)]
    pub(crate) source: String,
}

#[derive(Debug, Deserialize)]
struct PlacesFile {
    places: BTreeMap<String, PlaceMark>,
    #[serde(default)]
    routes: BTreeMap<String, RouteMark>,
}

fn places_path() -> PathBuf {
    client::repo().join("platform/client-manager/places.json")
}

fn read_file() -> Result<PlacesFile> {
    let path = places_path();
    serde_json::from_slice(&fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?)
        .map_err(|e| format!("{}: {e}", path.display()).into())
}

/// Named places from the tracked JSON file.
pub(crate) fn load_places() -> Result<BTreeMap<String, PlaceMark>> {
    Ok(read_file()?.places)
}

/// Named routes from the tracked JSON file.
pub(crate) fn load_routes() -> Result<BTreeMap<String, RouteMark>> {
    Ok(read_file()?.routes)
}

/// Resolve a route by name.
pub(crate) fn resolve_route(name: &str) -> Result<RouteMark> {
    let routes = load_routes()?;
    routes.get(name).cloned().ok_or_else(|| {
        format!(
            "Unknown route {name}; known: {}",
            routes.keys().cloned().collect::<Vec<_>>().join(", ")
        )
        .into()
    })
}

/// Resolve a named place or a literal `X,Y` coordinate pair.
pub(crate) fn resolve_place(text: &str) -> Result<(String, PlaceMark)> {
    if let Some((x, y)) = text.split_once(',') {
        let parse = |part: &str| -> Result<f32> {
            let value: f32 = part.trim().parse()?;
            if !value.is_finite() {
                return Err(format!("Place coordinate is not finite: {text}").into());
            }
            Ok(value)
        };
        return Ok((
            text.to_owned(),
            PlaceMark {
                x: parse(x)?,
                y: parse(y)?,
                yaw: None,
                source: "coordinates".to_owned(),
            },
        ));
    }
    let places = load_places()?;
    let mark = places.get(text).cloned().ok_or_else(|| {
        format!(
            "Unknown place {text}; known: {}",
            places.keys().cloned().collect::<Vec<_>>().join(", ")
        )
    })?;
    Ok((text.to_owned(), mark))
}

/// Every named place as one JSON value.
pub(crate) fn places_json() -> Result<Vec<Value>> {
    Ok(load_places()?
        .into_iter()
        .map(|(name, mark)| {
            json!({
                "name": name,
                "x": mark.x,
                "y": mark.y,
                "yaw": mark.yaw,
                "source": mark.source,
            })
        })
        .collect())
}

/// Every named route as one JSON value.
pub(crate) fn routes_json() -> Result<Vec<Value>> {
    Ok(load_routes()?
        .into_iter()
        .map(|(name, route)| {
            json!({
                "name": name,
                "points": route.points,
                "source": route.source,
            })
        })
        .collect())
}
