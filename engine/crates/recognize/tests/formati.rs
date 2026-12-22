//! PES and JEF through the chain (CONTRATTO.md §4.1, L.P.12–14 and
//! L.J.12–14; §4.7).
//!
//! The same designs as the DSTs of `engine/tests/dst/`, converted by two
//! programs (`engine/tests/formati/converti.py`), and files written by the
//! programs of Brother and Janome (`originali/`).

use std::collections::{BTreeMap, BTreeSet};

use nsd_rec_model::{Command, Config, Stitches};
use nsd_rec_testkit::check;
use nsd_recognize::{read, recognize, Format, Step};
use serde_json::Value;

fn dst(name: &str) -> (Vec<u8>, Stitches) {
    let f = check::dst_files()
        .into_iter()
        .find(|f| f.name == name)
        .unwrap();
    let bytes = f.bytes();
    let s = read(&bytes, "disegno.dst", &Config::default()).unwrap();
    (bytes, s)
}

struct Sewn {
    /// Penetrations, 0.1 mm.
    points: Vec<(i64, i64)>,
    /// Index of the penetration each cut comes before.
    cuts: Vec<usize>,
}

fn sewn(s: &Stitches) -> Sewn {
    let unit = |v: f64| (v * 10.0).round() as i64;
    let mut out = Sewn {
        points: Vec::new(),
        cuts: Vec::new(),
    };
    let mut trims = s.trims.iter().peekable();
    for (i, r) in s.records.iter().enumerate() {
        if trims.next_if(|t| t.0 == i).is_some() {
            out.cuts.push(out.points.len());
        }
        if r.command.is_penetration() {
            out.points.push((unit(r.x), unit(r.y)));
        }
    }
    out
}

/// What a comparison with the DST finds.
#[derive(Debug, Default, PartialEq)]
struct Difference {
    /// Penetrations the other file has more.
    added: usize,
    /// Penetrations of the DST it does not have.
    lost: usize,
    /// Where the start point moved, 0.1 mm (0 or 1 is rounding).
    shift: (i64, i64),
    /// Cuts between the first and the last penetration: those before and after
    /// become nothing in the NSD, and every program writes its own.
    more_cuts: usize,
    fewer_cuts: usize,
}

/// Pairs the penetrations in order, within 0.1 mm per axis. One of `b` that
/// finds no place in `a` was added by the program that wrote `b`.
fn compare(a: &Stitches, b: &Stitches) -> Difference {
    let (a, b) = (sewn(a), sewn(b));
    let shift = (b.points[0].0 - a.points[0].0, b.points[0].1 - a.points[0].1);
    let shift = if shift.0.abs() <= 1 && shift.1.abs() <= 1 {
        (0, 0)
    } else {
        shift
    };
    let mut d = Difference {
        shift,
        ..Difference::default()
    };
    // Penetration of `a` that each one of `b` stands for.
    let mut place = Vec::with_capacity(b.points.len() + 1);
    let mut i = 0;
    for p in &b.points {
        let near = |i: usize| {
            let q = a.points.get(i)?;
            let (x, y) = (p.0 - q.0 - shift.0, p.1 - q.1 - shift.1);
            (x.abs().max(y.abs()) <= 1).then_some(i)
        };
        // The next one, or one a little further when some were lost.
        match (i..i + 3).find_map(near) {
            Some(k) => {
                d.lost += k - i;
                place.push(k);
                i = k + 1;
            }
            None => {
                d.added += 1;
                place.push(i);
            }
        }
    }
    place.push(i);
    d.lost += a.points.len() - i;
    let cuts: BTreeSet<usize> = b.cuts.iter().map(|&c| place[c]).collect();
    let ours: BTreeSet<usize> = a.cuts.iter().copied().collect();
    let inside = |c: &&usize| **c > 0 && **c < a.points.len();
    d.more_cuts = cuts.difference(&ours).filter(inside).count();
    d.fewer_cuts = ours.difference(&cuts).filter(inside).count();
    d
}

/// Differences made by the program that converted the DST, not by the reader.
fn expected(folder: &str, file: &str) -> Difference {
    let none = Difference::default();
    match (folder, file) {
        // The DST begins at its top left corner: the first jump that
        // pyembroidery writes looks exactly like a start point.
        ("pyembroidery", "016-cuore.pes") => Difference {
            shift: (-49, -93),
            ..none
        },
        // NOVAstitch moves the start point to the centre of the design.
        ("novastitch", "016-cuore.pes" | "016-cuore.jef") => Difference {
            shift: (-90, -99),
            ..none
        },
        // pyembroidery gives the trim bit to every jump but the first, also
        // to 1 or 2 jumps, and adds a stitch of zero length after some.
        ("pyembroidery", "601-stemma-repubblica.pes") => Difference {
            added: 4,
            more_cuts: 6,
            ..none
        },
        ("pyembroidery", "701-applique.pes") => Difference { added: 1, ..none },
        // The sequins: a trim and a stitch each in the PES, jumps in the JEF.
        ("pyembroidery", "703-paillettes.pes") => Difference {
            more_cuts: 82,
            ..none
        },
        ("pyembroidery", "703-paillettes.jef") => Difference { lost: 82, ..none },
        // NOVAstitch splits two stitches longer than 12.1 mm and cuts four
        // travels of 14 to 17 mm (1 or 2 jumps in the DST); in the PES also
        // at two colour changes.
        ("novastitch", "601-stemma-repubblica.pes") => Difference {
            added: 2,
            more_cuts: 6,
            ..none
        },
        ("novastitch", "601-stemma-repubblica.jef") => Difference {
            added: 2,
            more_cuts: 4,
            ..none
        },
        // The cut at the colour change is not written: the change is enough.
        ("novastitch", "701-applique.jef") => Difference {
            fewer_cuts: 1,
            ..none
        },
        _ => none,
    }
}

/// Same design, other format: same penetrations within 0.1 mm, same blocks,
/// same cuts, but for the differences of [`expected`].
#[test]
fn same_design() {
    let mut wrong = Vec::new();
    for folder in ["pyembroidery", "novastitch"] {
        for (path, file) in check::format_files(folder, &["pes", "jef"]) {
            let (name, _) = file.rsplit_once('.').unwrap();
            let (_, a) = dst(name);
            let b = read(&std::fs::read(path).unwrap(), &file, &Config::default()).unwrap();
            let d = compare(&a, &b);
            println!(
                "{folder:12} {file:36} punti {:6} tagli DST {:3} qui {:3} blocchi {}/{} {d:?} {:?}",
                b.records
                    .iter()
                    .filter(|r| r.command.is_penetration())
                    .count(),
                a.trims.len(),
                b.trims.len(),
                a.blocks.len(),
                b.blocks.len(),
                b.warnings
                    .iter()
                    .map(|w| w.code.as_str())
                    .collect::<Vec<_>>()
            );
            assert_eq!(a.blocks.len(), b.blocks.len(), "{folder}/{file}: blocchi");
            if d != expected(folder, &file) {
                wrong.push(format!("{folder}/{file}: {d:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Files written by the programs of Brother, Janome, Wilcom and others.
#[test]
fn original_files() {
    for (path, file) in check::format_files("originali", &["pes", "pec", "jef", "jef+"]) {
        let bytes = std::fs::read(path).unwrap();
        let s = read(&bytes, &file, &Config::default()).unwrap();
        check::assert_valid("stitches", &nsd_rec_model::to_json_bytes(&s));
        let b = s.bounds;
        println!(
            "{file:26} {} record {}, blocchi {}, tagli {}, colori {}, {:.1} × {:.1} mm, primo ({}, {}), {:?}",
            s.source.format,
            s.records.len(),
            s.blocks.len(),
            s.trims.len(),
            s.header.threads.as_ref().map_or(0, Vec::len),
            b.max_x - b.min_x,
            b.max_y - b.min_y,
            s.records[0].x,
            s.records[0].y,
            s.warnings.iter().map(|w| w.code.as_str()).collect::<Vec<_>>()
        );
        assert_eq!(s.records.last().unwrap().command, Command::End, "{file}");
        // The same two designs in every file; Premier+ rounds by 0.1 mm.
        let size = if file.starts_with("random1") {
            (94.7, 96.9)
        } else {
            (36.3, 36.2)
        };
        let near = |a: f64, b: f64| (a - b).abs() < 0.11;
        assert!(near(b.max_x - b.min_x, size.0), "{file}");
        assert!(near(b.max_y - b.min_y, size.1), "{file}");
        let codes: Vec<&str> = (s.warnings.iter().map(|w| w.code.as_str()))
            .filter(|c| *c != "header.hoop")
            .collect();
        let expected: &[&str] = match file.as_str() {
            // The first colour has only jumps.
            "random1-janome.jef" => &["color.empty"],
            // The size of the hoop, not of the design.
            "random1-premier-v10.pes" => &["header.extents"],
            "random1-me.jef+" => &["end.trailing"],
            _ => &[],
        };
        assert_eq!(codes, expected, "{file}");
    }
}

fn types(nsd: &Value) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    for o in nsd["objects"].as_array().unwrap() {
        let kind = o["stitch"]["type"].as_str().unwrap().to_owned();
        *out.entry(kind).or_default() += 1;
    }
    out
}

/// The whole chain on every file: valid, the same twice, format in the
/// provenance. The objects are only printed, next to those of the DST.
#[test]
fn whole_chain() {
    let cfg = Config::default();
    let run = |bytes: &[u8], file: &str| -> Value {
        let r = recognize(bytes, file, &cfg).unwrap();
        let nsd = r.nsd.clone().unwrap();
        assert_eq!(
            recognize(bytes, file, &cfg).unwrap().nsd,
            r.nsd,
            "G.1: {file}"
        );
        for (step, kind) in [
            (Step::Read, "stitches"),
            (Step::Regions, "regions"),
            (Step::Classify, "classified"),
            (Step::Shape, "shapes"),
            (Step::Params, "objects"),
        ] {
            check::assert_valid(kind, &r.intermediate_bytes(step).unwrap());
        }
        check::assert_valid("nsd", &nsd);
        check::assert_w7(&nsd);
        assert_eq!(nsd_rec_write_nsd::validate_nsd(&nsd), Ok(()), "{file}");
        serde_json::from_slice(&nsd).unwrap()
    };
    for folder in ["pyembroidery", "novastitch", "originali"] {
        for (path, file) in check::format_files(folder, &["pes", "pec", "jef", "jef+"]) {
            let nsd = run(&std::fs::read(path).unwrap(), &file);
            let source = &nsd["nova"]["ext"]["io.github.effepol.recognition"]["source"];
            let format = if file.contains(".jef") { "jef" } else { "pes" };
            assert_eq!(source["format"], format, "{file}");
            let name = file.rsplit_once('.').unwrap().0;
            let from = if folder == "originali" {
                String::new()
            } else {
                let v = run(&dst(name).0, "disegno.dst");
                format!("DST {:?} ", types(&v))
            };
            println!("{folder:12} {file:36} {from}qui {:?}", types(&nsd));
        }
    }
}

#[test]
fn format_of_a_file() {
    let of = |folder: &str, file: &str, name: &str| {
        let path = check::repo_root().join("engine/tests/formati").join(folder);
        Format::of(&std::fs::read(path.join(file)).unwrap(), name)
    };
    // The bytes win over the name.
    assert_eq!(
        of("originali", "random1-brother-v6.pes", "a.dst"),
        Format::Pes
    );
    assert_eq!(of("originali", "random1-ew.pec", "a"), Format::Pes);
    assert_eq!(of("originali", "random1-janome.jef", "a.dst"), Format::Jef);
    assert_eq!(of("originali", "random1-me.jef+", "a.dst"), Format::Jef);
    for f in check::dst_files() {
        assert_eq!(Format::of(&f.bytes(), "a.pes"), Format::Dst, "{}", f.name);
    }
    // The name decides when they say nothing.
    assert_eq!(Format::of(b"xxxx", "A.PES"), Format::Pes);
    assert_eq!(Format::of(b"xxxx", "a.jef"), Format::Jef);
    assert_eq!(Format::of(b"xxxx", "a.xxx"), Format::Dst);
    assert_eq!(Format::of(b"", ""), Format::Dst);
}
