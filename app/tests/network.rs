//! Integration tests for NEXRAD volume decoding and live-network fetching.
//!
//! Offline fixture tests run by default (`cargo test --locked --all-features`).
//! The live-network test is gated behind `--features live-network` and marked
//! `#[ignore]` so CI never hits AWS S3 unless explicitly requested:
//!
//! ```sh
//! cargo test --locked --features live-network --test network -- --ignored
//! ```

use chrono::Utc;
use nexrad_model::data::{
    MomentData, PulseWidth, Radial, RadialStatus, Scan, Sweep, VolumeCoveragePattern,
};
use rustywx::cache::Cache;
use rustywx::data::fetch_demo_scan;
use rustywx::demo::DemoRequest;
use rustywx::model::ScanData;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

fn unique_temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "rustywx-network-test-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp test dir");
    dir
}

#[test]
fn fetch_demo_scan_rejects_corrupt_local_volume() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("build tokio runtime");
    let dir = unique_temp_dir("corrupt");
    let path = dir.join("KJGX20260101_000000_V06");
    std::fs::write(&path, b"not a valid nexrad archive").expect("write corrupt fixture");

    let req = DemoRequest::File(path);
    let err = match rt.block_on(fetch_demo_scan(&req, None)) {
        Err(err) => err,
        Ok(_) => panic!("expected corrupt volume bytes to fail decoding"),
    };
    assert!(
        err.to_string().contains("decoding volume") || err.to_string().contains("decompressing"),
        "unexpected error: {err:#}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn scan_data_from_nexrad_fixture_has_plausible_dbz_range() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("build tokio runtime");
    let dir = unique_temp_dir("roundtrip");

    // REF-encoded moment: dBZ = (raw - 66.0) / 2.0 (raw 0 -> BelowThreshold).
    let radials: Vec<Radial> = (0..4)
        .map(|i| {
            let raws = vec![0, 96, 130, 170];
            let refl =
                MomentData::from_fixed_point(raws.len() as u16, 2125, 250, 8, 2.0, 66.0, raws);
            Radial::new(
                0,
                1,
                i as f32 * 1.0,
                1.0,
                RadialStatus::IntermediateRadialData,
                1,
                0.5,
                Some(refl),
                None,
                None,
                None,
                None,
                None,
                None,
            )
        })
        .collect();
    let vcp = VolumeCoveragePattern::new(
        12,
        1,
        0.5,
        PulseWidth::Short,
        false,
        0,
        false,
        0,
        false,
        false,
        0,
        false,
        false,
        Vec::new(),
    );
    let nexrad_scan = Scan::new(vcp, vec![Sweep::new(1, radials)]);

    let scan = ScanData::from_nexrad(&nexrad_scan, Utc::now(), &HashMap::new());
    assert!(!scan.reflectivity.is_empty(), "expected reflectivity sweep");
    let values: Vec<f32> = scan.reflectivity[0]
        .radials
        .iter()
        .flat_map(|r| r.gates.iter().flatten().copied())
        .collect();
    assert!(!values.is_empty(), "expected decoded dBZ gates");
    assert!(
        values.iter().all(|v| (-35.0..=95.0).contains(v)),
        "dBZ range check failed: {values:?}"
    );

    let cache = Cache::with_dir(dir.clone());
    rt.block_on(async {
        cache.save_scan("KJGX", &scan);
        let mut loaded = None;
        for _ in 0..50 {
            if let Ok(Some(found)) = cache.load_scan("KJGX").await {
                loaded = Some(found);
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let loaded = loaded.expect("cached scan should round-trip");
        assert_eq!(loaded.vcp_number, 12);
        assert_eq!(loaded.reflectivity.len(), 1);
    });

    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(feature = "live-network")]
#[test]
#[ignore = "requires network access to the NEXRAD AWS archive"]
fn fetches_and_decodes_latest_kjgx_volume() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("build tokio runtime");
    rt.block_on(async {
        let scan = rustywx::data::fetch_latest_scan("KJGX", None)
            .await
            .expect("fetch+decode should succeed")
            .expect("first fetch should return a scan");

        assert!(
            !scan.reflectivity.is_empty(),
            "volume should contain reflectivity sweeps"
        );
        let sweep = &scan.reflectivity[0];
        assert!(
            sweep.radials.len() > 300,
            "a sweep should have hundreds of radials"
        );

        let values: Vec<f32> = sweep
            .radials
            .iter()
            .flat_map(|r| r.gates.iter().flatten().copied())
            .collect();
        assert!(
            values.iter().all(|v| (-35.0..=95.0).contains(v)),
            "dBZ range check failed"
        );
    });
}
