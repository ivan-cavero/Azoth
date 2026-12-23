//! Health + metrics (tiny, no deps).

use std::sync::Mutex;

use serde_json::{Map, Value, json};

use crate::json;

#[derive(Debug, Default)]
struct MetricsInner {
    requests: u64,
    by_route: Vec<(String, u64)>,
    unknown_paths: u64,
}

#[derive(Debug, Default)]
pub(crate) struct Metrics {
    inner: Mutex<MetricsInner>,
}

impl Metrics {
    pub(crate) fn hit(&self, route: &str) {
        let mut inner = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        inner.requests += 1;
        if let Some((_, count)) = inner.by_route.iter_mut().find(|(name, _)| name == route) {
            *count += 1;
        } else {
            inner.by_route.push((route.to_owned(), 1));
        }
        if route == "discovery" {
            inner.unknown_paths += 1;
        }
    }

    pub(crate) fn snapshot(&self) -> Vec<u8> {
        let inner = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut by_route = Map::new();
        for (name, count) in &inner.by_route {
            by_route.insert(name.clone(), Value::from(*count));
        }
        let doc = json!({
            "ok": true,
            "requests": inner.requests,
            "by_route": by_route,
            "unknown_paths": inner.unknown_paths,
            "cms_missing_etag": 0,
        });
        format!("{}\n", json::dumps(&doc)).into_bytes()
    }
}
