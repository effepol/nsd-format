//! The real DST files of `engine/tests/dst/` (CONTRATTO.md, appendix A).
//!
//! - L.12: every file is read without panic; the number of records equals
//!   (bytes − body start) / 3 up to the end; `AX`/`AY`, where present, equal
//!   the last position.
//! - M1.4: every `info.json` has a non-empty `licenza`.
//!
//! Each folder `<NNN>-<nome>/` holds `disegno.dst` and `info.json`
//! (`programma`, `versione`, `macchina`, `autore`, `licenza`, `note`).

mod common;

use std::path::PathBuf;

use nsd_rec_model::ReadConfig;
use serde_json::Value;

fn folders() -> Vec<PathBuf> {
    let dir = common::repo_root().join("engine/tests/dst");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = entries
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir())
        .collect();
    out.sort();
    out
}

#[test]
fn m1_4_every_file_has_a_licence() {
    for dir in folders() {
        assert!(
            dir.join("disegno.dst").is_file(),
            "{}: manca disegno.dst",
            dir.display()
        );
        let info: Value = serde_json::from_slice(
            &std::fs::read(dir.join("info.json"))
                .unwrap_or_else(|_| panic!("{}: manca info.json", dir.display())),
        )
        .unwrap_or_else(|e| panic!("{}: info.json non è JSON: {e}", dir.display()));
        for key in [
            "programma",
            "versione",
            "macchina",
            "autore",
            "licenza",
            "note",
        ] {
            assert!(info.get(key).is_some(), "{}: manca «{key}»", dir.display());
        }
        let licence = info["licenza"].as_str().unwrap_or("").trim();
        assert!(!licence.is_empty(), "{}: licenza vuota", dir.display());
    }
}

#[test]
fn l12_real_files() {
    for dir in folders() {
        let bytes = std::fs::read(dir.join("disegno.dst")).unwrap();
        let name = dir.file_name().unwrap().to_string_lossy().into_owned();
        let s = common::read_bytes_with(&bytes, &name, &ReadConfig::default());

        // L.12: records = (bytes − body start) / 3 up to the end.
        let start = s.header.body_start.expect("header.bodyStart") as usize;
        let body = bytes.get(start..).unwrap_or(&[]);
        let full = body.len() / 3;
        let expected = (0..full)
            .position(|i| body[3 * i + 2] & 0xF3 == 0xF3)
            .map_or(full, |i| i + 1);
        assert_eq!(s.records.len(), expected, "{name}: record persi");

        // A file whose writer does not compute AX/AY (some machines always
        // write 0) declares it in info.json: `"eccezioni": {"AX/AY": "why"}`.
        // Then the reader must warn `header.last`, and the extents of the
        // header must match the records: they check the decoding instead.
        let info: Value =
            serde_json::from_slice(&std::fs::read(dir.join("info.json")).unwrap()).unwrap();
        let ax_exception = info.pointer("/eccezioni/AX~1AY").is_some();
        if let Some([x, y]) = s.header.last {
            let last = s.records.last().unwrap();
            if ax_exception {
                assert!(
                    common::codes(&s).contains(&"header.last"),
                    "{name}: eccezione AX/AY inutile"
                );
                assert!(
                    !common::codes(&s).contains(&"header.extents"),
                    "{name}: ingombro"
                );
                let e = s.header.extents.expect("ingombro nell'intestazione");
                let b = s.bounds;
                assert_eq!(
                    (e.plus_x, e.minus_x, e.plus_y, e.minus_y),
                    (
                        Some(b.max_x.abs()),
                        Some(b.min_x.abs()),
                        Some(b.min_y.abs()),
                        Some(b.max_y.abs())
                    ),
                    "{name}: ingombro e record"
                );
            } else if (x, y) != (0.0, 0.0) {
                // AX = AY = 0 is not a check: many writers leave them at zero (L.20).
                assert_eq!((last.x, last.y), (x, y), "{name}: AX/AY");
            }
        }
        // L.17 on the files of NOVAstitch File Editor (+Y and −Y swapped).
        let programma = info["programma"].as_str().unwrap_or("");
        if programma.contains("NOVAstitch File Editor") {
            let c = common::codes(&s);
            assert!(c.contains(&"header.extentsSwapped"), "{name}: {c:?}");
            assert!(!c.contains(&"header.extents"), "{name}: {c:?}");
        }
        println!(
            "{name}: {} record, {} blocchi, {} rasafili, avvisi {:?}",
            s.records.len(),
            s.blocks.len(),
            s.trims.len(),
            common::codes(&s)
        );
    }
}

/// L.22: the four samples of embroidery-ksy (group 1b): no warning except
/// `header.stCount` in random1-premier (245 for 248 records).
#[test]
fn l22_embroidery_ksy_samples() {
    let dir = common::repo_root().join("engine/tests/dst");
    let expected: [(&str, &[&str]); 4] = [
        ("023-random1-wilcom", &[]),
        ("024-random1-premier", &["header.stCount"]),
        ("025-random1-me", &[]),
        ("026-spiralbox-wilcom", &[]),
    ];
    for (folder, codes) in expected {
        let bytes = std::fs::read(dir.join(folder).join("disegno.dst")).unwrap();
        let s = common::read_bytes_with(&bytes, folder, &ReadConfig::default());
        assert_eq!(common::codes(&s), codes, "{folder}");
        assert!(
            dir.join(folder).join("NOTICE").is_file(),
            "{folder}: manca NOTICE"
        );
    }
}
