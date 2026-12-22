//! G.2 (whole chain): DST → NSD in less than 6 s with `--release` on the
//! largest real DST of the collection (019, 124,914 records) and on a
//! synthetic file of 100,000 stitches (CONTRATTO.md §3.10; Signor Poletti,
//! 16/12). The limit is measured by the CI job; elsewhere the time is only
//! printed.
//!
//! Only meaningful with optimisations:
//! `cargo test --release -p nsd-recognize --test prestazioni`.

use std::time::{Duration, Instant};

use nsd_rec_model::Config;
use nsd_rec_testkit::check;
use nsd_recognize::recognize;

const LIMIT: Duration = Duration::from_secs(6);

/// Fails over the limit in the CI job; elsewhere says so.
fn within(what: &str, t: Duration) {
    if std::env::var_os("CI").is_some() {
        assert!(t < LIMIT, "{what}: {t:?}");
    } else if t >= LIMIT {
        println!("{what}: {t:?}, oltre il limite del CI (in locale solo indicativo)");
    }
}

fn best_of_three(bytes: &[u8], name: &str) -> Duration {
    let cfg = Config::default();
    let mut best = Duration::MAX;
    for _ in 0..3 {
        let start = Instant::now();
        let r = recognize(bytes, name, &cfg).unwrap();
        best = best.min(start.elapsed());
        assert!(r.nsd.is_some());
    }
    best
}

#[test]
#[cfg_attr(debug_assertions, ignore = "solo con --release")]
fn g2_largest_real_file() {
    let f = check::dst_files()
        .into_iter()
        .max_by_key(|f| (std::fs::metadata(&f.path).unwrap().len(), f.name.clone()))
        .unwrap();
    let bytes = f.bytes();
    let t = best_of_three(&bytes, &f.file_name());
    println!(
        "G.2 catena intera su {} ({} byte): {t:?} (limite {LIMIT:?})",
        f.name,
        bytes.len()
    );
    within("G.2", t);
}

#[test]
#[cfg_attr(debug_assertions, ignore = "solo con --release")]
fn g2_hundred_thousand_stitches() {
    let mut desc = String::from("label Grande\n");
    let mut seed = 100_000u64;
    let mut step = || {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((seed >> 33) % 81) as i32 - 40
    };
    for i in 0..100_000 {
        if i % 5000 == 4999 {
            desc.push_str("color\n");
        } else if i % 700 == 0 {
            desc.push_str("jump 2 2\njump -4 -4\njump 2 2\n");
        } else {
            let (dx, dy) = (step(), step());
            desc.push_str(&format!("st {dx} {dy}\n"));
        }
    }
    desc.push_str("end\n");
    let bytes = nsd_rec_testkit::build(&desc).unwrap();
    let t = best_of_three(&bytes, "grande.dst");
    println!("G.2 catena intera su 100.000 punti sintetici: {t:?} (limite {LIMIT:?})");
    within("G.2", t);
}

/// K.12, first part: time of the regions alone on the largest real file. The
/// limit is the one of the whole chain (G.2) until the chain uses them.
#[test]
#[cfg_attr(debug_assertions, ignore = "solo con --release")]
fn k12_regions() {
    let f = check::dst_files()
        .into_iter()
        .max_by_key(|f| (std::fs::metadata(&f.path).unwrap().len(), f.name.clone()))
        .unwrap();
    let cfg = nsd_rec_model::Config::default();
    let st = nsd_rec_read_dst::read_dst(&f.bytes(), &f.file_name(), &cfg.read).unwrap();
    let t = std::time::Instant::now();
    let r = nsd_rec_segment::regions(&st, &cfg.coverage);
    let t = t.elapsed();
    println!("K.12 regioni di {}: {t:?}", f.name);
    assert!(!r.blocks.is_empty());
    within("K.12", t);
}

/// The largest real design (019) as PES and as JEF, written by the testkit:
/// reading and whole chain, same limits as the DST (§3.10).
#[test]
#[cfg_attr(debug_assertions, ignore = "solo con --release")]
fn g2_other_formats() {
    use nsd_rec_model::Command;
    use nsd_rec_testkit::{jef::Jef, pes::Pes};

    let f = check::dst_files()
        .into_iter()
        .max_by_key(|f| (std::fs::metadata(&f.path).unwrap().len(), f.name.clone()))
        .unwrap();
    let cfg = Config::default();
    let st = nsd_rec_read_dst::read_dst(&f.bytes(), &f.file_name(), &cfg.read).unwrap();
    let mut pes = Pes::default();
    let mut jef = Jef::default();
    let (mut x, mut y) = (0i32, 0i32);
    for r in &st.records {
        let unit = |v: f64| (v * 10.0).round() as i32;
        let (dx, dy) = (unit(r.x) - x, unit(r.y) - y);
        (x, y) = (x + dx, y + dy);
        (pes, jef) = match r.command {
            Command::Stitch | Command::SequinEject => (pes.st(dx, dy), jef.st(dx, -dy)),
            Command::Color => (pes.color(), jef.color()),
            Command::End => (pes.end(), jef.end()),
            Command::Jump | Command::SequinMode => (pes.jump(dx, dy), jef.jump(dx, -dy)),
        };
    }
    let read_limit = Duration::from_millis(if std::env::var_os("CI").is_some() {
        400
    } else {
        200
    });
    for (bytes, name) in [(pes.build(), "grande.pes"), (jef.build(), "grande.jef")] {
        let start = Instant::now();
        let s = nsd_recognize::read(&bytes, name, &cfg).unwrap();
        let t = start.elapsed();
        assert_eq!(s.records.len(), st.records.len(), "{name}");
        println!("G.2 lettura di {name}: {t:?} (limite {read_limit:?})");
        assert!(t < read_limit, "{name}: {t:?}");
        let t = best_of_three(&bytes, name);
        println!("G.2 catena intera su {name}: {t:?} (limite {LIMIT:?})");
        within("G.2", t);
    }
}
