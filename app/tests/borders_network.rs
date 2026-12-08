//! Integration tests for state-border / coastline fetching, parsing, and caching.
//!
//! Offline fixture tests run by default (`cargo test --locked --all-features`).
//! The live-network test is gated behind `--features live-network` and marked
//! `#[ignore]` so CI never hits GitHub unless explicitly requested:
//!
//! ```sh
//! cargo test --locked --features live-network --test borders_network -- --ignored
//! ```

use rustywx::borders;
use rustywx::cache::Storage;
use rustywx::net_port::{NetPoll, NetPort};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

fn unique_temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "rustywx-borders-test-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp test dir");
    dir
}

#[derive(Default)]
struct FixtureNet {
    responses: HashMap<String, Vec<u8>>,
}

impl FixtureNet {
    fn with_fixtures() -> Self {
        let mut responses = HashMap::new();
        responses.insert(
            borders::NET_ID_STATES.to_string(),
            br#"{
                "type": "FeatureCollection",
                "features": [
                    {
                        "type": "Feature",
                        "properties": {"ADM0_A3": "USA"},
                        "geometry": {
                            "type": "LineString",
                            "coordinates": [[-83.0, 32.0], [-84.0, 33.0]]
                        }
                    },
                    {
                        "type": "Feature",
                        "properties": {"ADM0_A3": "CAN"},
                        "geometry": {
                            "type": "LineString",
                            "coordinates": [[-80.0, 44.0], [-81.0, 45.0]]
                        }
                    }
                ]
            }"#
            .to_vec(),
        );
        responses.insert(
            borders::NET_ID_COAST.to_string(),
            br#"{
                "type": "FeatureCollection",
                "features": [{
                    "type": "Feature",
                    "properties": {},
                    "geometry": {
                        "type": "LineString",
                        "coordinates": [[-81.0, 31.0], [-81.5, 31.5]]
                    }
                }]
            }"#
            .to_vec(),
        );
        responses.insert(
            borders::NET_ID_COUNTRY.to_string(),
            br#"{
                "type": "FeatureCollection",
                "features": [{
                    "type": "Feature",
                    "properties": {},
                    "geometry": {
                        "type": "LineString",
                        "coordinates": [[-95.0, 49.0], [-94.0, 49.0]]
                    }
                }]
            }"#
            .to_vec(),
        );
        Self { responses }
    }
}

impl NetPort for FixtureNet {
    fn start_get(&mut self, _id: &str, _url: &str, _headers: &[(&str, &str)]) {}

    fn poll(&mut self, id: &str) -> NetPoll {
        match self.responses.get(id) {
            Some(bytes) => NetPoll::Done(Ok(bytes.clone())),
            None => NetPoll::Missing,
        }
    }

    fn is_done(&mut self, id: &str) -> bool {
        self.responses.contains_key(id)
    }

    fn cancel(&mut self, _id: &str) {}
}

#[test]
fn fetches_parses_and_caches_borders_from_offline_fixtures() {
    let mut net = FixtureNet::with_fixtures();
    borders::fire_fetch_all_with(&mut net);

    let (states, coast, country) = borders::poll_raw_with(&mut net)
        .expect("all fixture border requests should be ready")
        .expect("fixture border payloads should be valid UTF-8");
    let rings =
        borders::parse_and_merge(&states, &coast, &country).expect("fixture GeoJSON should parse");

    // 1 USA state line (CAN filtered out) + 1 coastline + 1 country line.
    assert_eq!(rings.len(), 3);
    // GeoJSON [lon, lat] -> (lat, lon).
    assert!((rings[0][0].0 - 32.0).abs() < 1e-6);
    assert!((rings[0][0].1 - (-83.0)).abs() < 1e-6);

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("build tokio runtime");
    let dir = unique_temp_dir("roundtrip");
    let storage = Storage::with_dir(dir.clone());

    rt.block_on(async {
        borders::save_cached(&storage, &rings);
        let mut loaded = None;
        for _ in 0..50 {
            if let Ok(Some(found)) = borders::load_cached(&storage).await {
                loaded = Some(found);
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let loaded = loaded.expect("cached borders should round-trip");
        assert_eq!(loaded, rings);
    });

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn corrupt_borders_cache_self_heals_to_miss() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("build tokio runtime");
    let dir = unique_temp_dir("corrupt");
    let storage = Storage::with_dir(dir.clone());

    rt.block_on(async {
        storage
            .save_bytes("state_borders_v8", b"not json")
            .await
            .expect("seed corrupt cache");
        let loaded = borders::load_cached(&storage)
            .await
            .expect("corrupt cache should degrade to Ok(None)");
        assert!(loaded.is_none());
        let after = storage
            .load_bytes("state_borders_v8")
            .await
            .expect("check cache removal");
        assert!(after.is_none(), "corrupt cache entry should be removed");
    });

    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(feature = "live-network")]
#[test]
#[ignore = "requires network access to Natural Earth GeoJSON on GitHub"]
fn fetches_and_caches_natural_earth_borders() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("build tokio runtime");
    let dir = unique_temp_dir("live");
    let storage = Storage::with_dir(dir.clone());

    rt.block_on(async {
        borders::fire_fetch_all();

        let mut result = None;
        for _ in 0..600 {
            if let Some(res) = borders::poll_and_merge() {
                result = Some(res);
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }

        let rings = result
            .expect("Natural Earth fetch should finish within 60s")
            .expect("Natural Earth GeoJSON fetch+parse should succeed");
        assert!(!rings.is_empty(), "should return at least one border ring");

        borders::save_cached(&storage, &rings);
        let mut loaded = None;
        for _ in 0..50 {
            if let Ok(Some(found)) = borders::load_cached(&storage).await {
                loaded = Some(found);
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let loaded = loaded.expect("live borders should cache and reload");
        assert_eq!(loaded.len(), rings.len());
    });

    let _ = std::fs::remove_dir_all(&dir);
}
