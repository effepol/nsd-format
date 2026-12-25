//! W.3 (CONTRATTO.md §4.6; brief M2, M3): DST → `.nsd` (`dst2nsd`) → DST
//! (`novastitch convert`, binary of the pre-release `cli-v0.5.0` of
//! NOVAstitch Designer). The second DST has the same start point as the
//! first (`options.origin`). From M3 the objects are translated, not copied:
//! the penetrations are regenerated, so their identity is only reported
//! (the equivalence is measured by the test bench, M5); it is required only
//! for `esempio`, whose objects the reference engine sews back exactly once
//! it is told how the ties and the underlay were sewn (the file keeps their
//! kind).
//!
//! M3.6: on 004 and 702 the second DST keeps stitches longer than 12.1 mm
//! (`machine.maxStitch`): nothing is split at 12.1.
//!
//! The binary is given by the environment variable `NOVASTITCH` (CI job
//! `w3-novastitch`). Without it the test says so and passes.
//!
//! - required: `esempio.dst` and three real DSTs (the files of W.10);
//! - reported, not required: the files where NOVAstitch Designer may change
//!   a `manual` (short, zero-length and long stitches; question 4 of the PR).

use std::path::{Path, PathBuf};
use std::process::Command;

use nsd_rec_model::{ReadConfig, Stitches};
use nsd_rec_read_dst::read_dst;
use nsd_rec_testkit::check::{self, DstFile};

const REQUIRED: [&str; 4] = ["esempio", "002-tipomorto", "007-ometti", "015-azzurra-1"];
const REPORTED: [&str; 7] = [
    "004-test",
    "018-nnn-1",
    "020-63",
    "022-sputni1",
    "024-random1-premier",
    "512-quadrato-spirale-punto-steso",
    "702-schiuma",
];
/// Allowed distance between two penetrations (mm).
const TOLERANCE: f64 = 0.1 + 1e-9;

fn novastitch() -> Option<PathBuf> {
    std::env::var_os("NOVASTITCH").map(PathBuf::from)
}

/// Stitches split by a maximum length: two stitches one after the other, with
/// no jump between, going the same way (within 1°) that together are longer
/// than 12.1 mm.
fn splits(st: &Stitches) -> usize {
    (st.records.windows(3))
        .filter(|w| {
            let stitch = |i: usize| w[i].command == nsd_rec_model::Command::Stitch;
            let (u, v) = (
                [w[1].x - w[0].x, w[1].y - w[0].y],
                [w[2].x - w[1].x, w[2].y - w[1].y],
            );
            let (lu, lv) = (
                (u[0] * u[0] + u[1] * u[1]).sqrt(),
                (v[0] * v[0] + v[1] * v[1]).sqrt(),
            );
            let cos = (u[0] * v[0] + u[1] * v[1]) / (lu * lv).max(1e-12);
            stitch(0) && stitch(1) && stitch(2) && cos > 0.99985 && lu > 0.0 && lu + lv > 12.1
        })
        .count()
}

/// The longest stitch (mm) between consecutive `stitch` records.
fn longest(st: &Stitches) -> f64 {
    let mut max: f64 = 0.0;
    let mut prev: Option<[f64; 2]> = None;
    for r in &st.records {
        if r.command == nsd_rec_model::Command::Stitch {
            if let Some(p) = prev {
                max = max.max(((r.x - p[0]).powi(2) + (r.y - p[1]).powi(2)).sqrt());
            }
            prev = Some([r.x, r.y]);
        } else {
            prev = None;
        }
    }
    max
}

/// Penetrations in mm from the start point, start-y-down.
fn penetrations(st: &Stitches) -> Vec<[f64; 2]> {
    st.records
        .iter()
        .filter(|r| r.command.is_penetration())
        .map(|r| [r.x, r.y])
        .collect()
}

fn near(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).abs() <= TOLERANCE && (a[1] - b[1]).abs() <= TOLERANCE
}

/// What changed between the two lists of penetrations.
#[derive(Debug, Default)]
struct Outcome {
    before: usize,
    after: usize,
    /// Penetrations of the first DST missing in the second.
    missing: Vec<(usize, [f64; 2])>,
    /// Penetrations of the second DST that the first did not have.
    added: Vec<(usize, [f64; 2])>,
    /// The lists could not be lined up any more from here.
    lost_at: Option<usize>,
    max_distance: f64,
}

impl Outcome {
    fn same(&self) -> bool {
        self.before == self.after
            && self.missing.is_empty()
            && self.added.is_empty()
            && self.lost_at.is_none()
    }
}

/// Lines up the two lists, skipping up to 3 points on either side.
fn compare(a: &[[f64; 2]], b: &[[f64; 2]]) -> Outcome {
    let mut out = Outcome {
        before: a.len(),
        after: b.len(),
        ..Outcome::default()
    };
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        if near(a[i], b[j]) {
            let d = (a[i][0] - b[j][0]).abs().max((a[i][1] - b[j][1]).abs());
            out.max_distance = out.max_distance.max(d);
            i += 1;
            j += 1;
            continue;
        }
        let skip = (1..=3).find_map(|k| {
            if j + k < b.len() && near(a[i], b[j + k]) {
                Some((0, k))
            } else if i + k < a.len() && near(a[i + k], b[j]) {
                Some((k, 0))
            } else {
                None
            }
        });
        match skip {
            Some((di, dj)) => {
                out.missing.extend((i..i + di).map(|t| (t, a[t])));
                out.added.extend((j..j + dj).map(|t| (t, b[t])));
                i += di;
                j += dj;
            }
            None => {
                out.lost_at = Some(i);
                return out;
            }
        }
    }
    out.missing.extend((i..a.len()).map(|t| (t, a[t])));
    out.added.extend((j..b.len()).map(|t| (t, b[t])));
    out
}

fn round_trip(bin: &Path, f: &DstFile, dir: &Path) -> (Stitches, Stitches) {
    let input = dir.join(f.file_name());
    std::fs::write(&input, f.bytes()).unwrap();
    let nsd = dir.join(format!("{}.nsd", f.name));
    let again = dir.join(format!("{}-novastitch.dst", f.name));
    let o = Command::new(env!("CARGO_BIN_EXE_dst2nsd"))
        .arg(&input)
        .arg("-o")
        .arg(&nsd)
        .arg("--force")
        .output()
        .unwrap();
    assert!(o.status.success(), "dst2nsd {}", f.name);
    if f.name == "esempio" {
        // How long a tie is the file does not say (Signor Poletti, 23/12):
        // the ties of the original, 0.5 mm, are given here, so that
        // everything else must come back exactly.
        let mut v: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&nsd).unwrap()).unwrap();
        assert!(v["machine"].get("lockLength").is_none());
        v["machine"]["lockLength"] = 0.5.into();
        // The same for the centre walk of its satin: stitches of 2.5 mm.
        for o in v["objects"].as_array_mut().unwrap() {
            if o["stitch"]["centerWalk"] == true {
                assert!(o["stitch"].get("underlayStitchLength").is_none());
                o["stitch"]["underlayStitchLength"] = 2.5.into();
            }
        }
        std::fs::write(&nsd, v.to_string()).unwrap();
    }
    let o = Command::new(bin)
        .arg("convert")
        .arg(&nsd)
        .arg(&again)
        .output()
        .unwrap();
    assert!(
        o.status.success(),
        "novastitch convert {}: {}",
        f.name,
        String::from_utf8_lossy(&o.stderr)
    );
    let cfg = ReadConfig::default();
    let first = read_dst(&f.bytes(), &f.file_name(), &cfg).unwrap();
    let second = read_dst(&std::fs::read(&again).unwrap(), "novastitch.dst", &cfg).unwrap();
    (first, second)
}

fn describe(name: &str, first: &Stitches, second: &Stitches, o: &Outcome) -> String {
    let count = |s: &Stitches, c: nsd_rec_model::Command| {
        s.records.iter().filter(|r| r.command == c).count()
    };
    let mut text = format!(
        "{name}: penetrazioni {} → {}, {}; rasafili {} → {}, salti {} → {}",
        o.before,
        o.after,
        if o.same() {
            "uguali entro 0,1 mm"
        } else {
            "DIVERSE"
        },
        first.trims.len(),
        second.trims.len(),
        count(first, nsd_rec_model::Command::Jump),
        count(second, nsd_rec_model::Command::Jump),
    );
    if !o.missing.is_empty() {
        text += &format!(
            "\n    mancano {}: {:?}",
            o.missing.len(),
            &o.missing[..o.missing.len().min(5)]
        );
    }
    if !o.added.is_empty() {
        text += &format!(
            "\n    in più {}: {:?}",
            o.added.len(),
            &o.added[..o.added.len().min(5)]
        );
    }
    if let Some(i) = o.lost_at {
        text += &format!("\n    non più allineabili dalla penetrazione {i}");
    }
    text
}

#[test]
fn w3_round_trip_through_novastitch() {
    let Some(bin) = novastitch() else {
        println!("W.3 non eseguito: variabile NOVASTITCH non impostata (job w3-novastitch del CI)");
        return;
    };
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("w3");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let files = check::dst_files();
    let find = |name: &str| files.iter().find(|f| f.name == name).unwrap();

    let mut failed = Vec::new();
    println!("W.3 — file richiesti");
    for name in REQUIRED {
        let (first, second) = round_trip(&bin, find(name), &dir);
        let (a, b) = (penetrations(&first), penetrations(&second));
        let o = compare(&a, &b);
        // Same start point: positions are from the start of each DST, so the
        // first penetrations coincide, and so does every other.
        let start = a.first().zip(b.first()).is_none_or(|(x, y)| near(*x, *y));
        println!("  {}", describe(name, &first, &second, &o));
        if !start {
            // NOVAstitch Designer may sew the first object the other way
            // round (its own optimisation): reported, required only for
            // esempio.
            println!("    prima penetrazione diversa");
        }
        // From cli-v0.7.1-prova-strumenti.5.1 a satin with an underlay sews a
        // hole on `start` before the underlay, which begins in the middle of
        // the cap: one more than the original, on its first corner.
        let on_start = |p: &(usize, [f64; 2])| near(p.1, [20.0, 0.0]);
        let same = o.missing.is_empty()
            && o.lost_at.is_none()
            && o.added.len() <= 1
            && o.added.iter().all(on_start);
        if name == "esempio" && !(start && same) {
            failed.push(name);
        }
    }
    println!("W.3 — file riportati (domanda 4)");
    for name in REPORTED {
        let (first, second) = round_trip(&bin, find(name), &dir);
        let o = compare(&penetrations(&first), &penetrations(&second));
        println!("  {}", describe(name, &first, &second, &o));
        if matches!(name, "004-test" | "702-schiuma") {
            let (l1, l2) = (longest(&first), longest(&second));
            let (s1, s2) = (splits(&first), splits(&second));
            println!("    M3.6: punto più lungo {l1:.2} → {l2:.2} mm; punti spezzati {s1} → {s2}");
            // Within a tenth: a fill is sewn again with its own rows (M3B), so
            // two long stitches in line are not always a split one. Not by
            // share of all the stitches: the underlay is the Designer's own
            // (Signor Poletti, 23/12), and with it their number.
            if 10 * s2 > 11 * s1 {
                failed.push(name);
            }
        }
    }
    assert!(failed.is_empty(), "W.3: {failed:?}");
}

#[test]
fn compare_lines_up() {
    let a = [[0.0, 0.0], [1.0, 0.0], [2.0, 0.0], [3.0, 0.0]];
    let b = [[0.0, 0.0], [1.0, 0.0], [1.5, 0.0], [2.0, 0.05], [3.0, 0.0]];
    let o = compare(&a, &b);
    assert_eq!(o.added, [(2, [1.5, 0.0])]);
    assert!(o.missing.is_empty() && !o.same());
    let o = compare(&b, &a);
    assert_eq!(o.missing, [(2, [1.5, 0.0])]);
    assert!(compare(&a, &a).same());
    assert!(compare(&a, &[[9.0, 9.0]]).lost_at.is_some());
}
