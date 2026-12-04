//! W.3 (CONTRATTO.md §4.6; brief M2): DST → `.nsd` (`dst2nsd`) → DST
//! (`novastitch convert`, binary of the pre-release `cli-v0.5.0` of
//! NOVAstitch Designer). With only `manual` objects nothing may change: the
//! second DST has the same start point as the first and the same
//! penetrations within 0.1 mm.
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
        if !(o.same() && start) {
            failed.push(name);
        }
    }
    println!("W.3 — file riportati (domanda 4)");
    for name in REPORTED {
        let (first, second) = round_trip(&bin, find(name), &dir);
        let o = compare(&penetrations(&first), &penetrations(&second));
        println!("  {}", describe(name, &first, &second, &o));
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
