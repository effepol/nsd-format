//! G.2 (reading): a synthetic file of 100,000 records is read in less than
//! 0.2 s with `--release` (CONTRATTO.md §3.10). On CI machines, slower than a
//! laptop, the limit is doubled: 0.4 s.
//!
//! Only meaningful with optimisations: `cargo test --release --test prestazioni`.
//! In a debug build the test is ignored.

mod common;

use std::time::{Duration, Instant};

use nsd_rec_model::ReadConfig;
use nsd_rec_read_dst::read_dst;

#[test]
#[cfg_attr(debug_assertions, ignore = "solo con --release")]
fn g2_hundred_thousand_records() {
    let mut rng = common::Lcg(100_000);
    let mut desc = String::from("label Grande\n");
    for i in 0..100_000 - 2 {
        if i % 5000 == 4999 {
            desc.push_str("color\n");
        } else if i % 700 == 0 {
            desc.push_str("jump 2 2\njump -4 -4\njump 2 2\n");
        } else {
            desc.push_str(&format!("st {} {}\n", rng.step(40), rng.step(40)));
        }
    }
    desc.push_str("end\n");
    let bytes = nsd_rec_testkit::build(&desc).unwrap();
    assert!(bytes.len() >= 512 + 3 * 100_000);

    let cfg = ReadConfig::default();
    let mut best = Duration::MAX;
    for _ in 0..3 {
        let start = Instant::now();
        let s = read_dst(&bytes, "grande.dst", &cfg).unwrap();
        best = best.min(start.elapsed());
        assert!(s.records.len() >= 100_000);
        assert!(s.warnings.is_empty(), "{:?}", s.warnings);
    }
    let limit = if std::env::var_os("CI").is_some() {
        Duration::from_millis(400)
    } else {
        Duration::from_millis(200)
    };
    println!("G.2 lettura di 100.000 record: {best:?} (limite {limit:?})");
    assert!(best < limit, "G.2: {best:?} oltre {limit:?}");
}

/// G.2 (reading) on the largest real DST of `engine/tests/dst/` (§3.10):
/// same limits as the synthetic file.
#[test]
#[cfg_attr(debug_assertions, ignore = "solo con --release")]
fn g2_largest_real_file() {
    let dir = common::repo_root().join("engine/tests/dst");
    let Some(path) = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .map(|e| e.unwrap().path().join("disegno.dst"))
        .filter(|p| p.is_file())
        .max_by_key(|p| (std::fs::metadata(p).unwrap().len(), p.clone()))
    else {
        return;
    };
    let bytes = std::fs::read(&path).unwrap();
    let cfg = ReadConfig::default();
    let mut best = Duration::MAX;
    let mut records = 0;
    for _ in 0..3 {
        let start = Instant::now();
        records = read_dst(&bytes, "reale.dst", &cfg).unwrap().records.len();
        best = best.min(start.elapsed());
    }
    let limit = if std::env::var_os("CI").is_some() {
        Duration::from_millis(400)
    } else {
        Duration::from_millis(200)
    };
    println!(
        "G.2 lettura di {} ({records} record): {best:?} (limite {limit:?})",
        path.display()
    );
    assert!(best < limit, "G.2: {best:?} oltre {limit:?}");
}
