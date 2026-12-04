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

        // Body start: 512 with a header; without, 0 or 512 (L.4).
        let starts: &[usize] = if s.header.present { &[512] } else { &[0, 512] };
        let expected = |start: usize| -> usize {
            let body = bytes.get(start..).unwrap_or(&[]);
            let full = body.len() / 3;
            (0..full)
                .position(|i| body[3 * i + 2] & 0xF3 == 0xF3)
                .map_or(full, |i| i + 1)
        };
        assert!(
            starts.iter().any(|&st| expected(st) == s.records.len()),
            "{name}: {} record letti, attesi {:?}",
            s.records.len(),
            starts.iter().map(|&st| expected(st)).collect::<Vec<_>>()
        );

        if let Some([x, y]) = s.header.last {
            let last = s.records.last().unwrap();
            assert_eq!((last.x, last.y), (x, y), "{name}: AX/AY");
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
