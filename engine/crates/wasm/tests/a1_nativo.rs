//! A.1 and K.1, native side: the SHA-256 of the `.nsd`, of `regions.json`,
//! the covers and the outlines of every test file, as the native build writes them, are
//! in `attesi.txt`; the WebAssembly test (`a1_wasm.rs`) must find the same.
//!
//! When the engine changes its output on purpose, rewrite the list with
//! `NSD_AGGIORNA_A1=1 cargo test -p nsd-recognize-wasm --test a1_nativo`.

#![cfg(not(target_arch = "wasm32"))]

mod common;
#[path = "common/formati.rs"]
mod formati;

use nsd_rec_model::Config;
use sha2::{Digest, Sha256};

const EXPECTED: &str = "tests/attesi.txt";
const EXPECTED_FORMATS: &str = "tests/attesi_formati.txt";

fn hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn hashes() -> String {
    let cfg = Config::default();
    let mut out = String::new();
    for (name, bytes) in common::FILES {
        let r = nsd_recognize::recognize(bytes, &format!("{name}.dst"), &cfg).unwrap();
        let nsd = hex(&r.nsd.unwrap());
        let [regions, covers, outlines, columns] = common::steps(bytes, &cfg).map(|b| hex(&b));
        out.push_str(&format!(
            "{name} {nsd} {regions} {covers} {outlines} {columns}\n"
        ));
    }
    out
}

#[test]
fn a1_native_hashes_are_current() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(EXPECTED);
    let now = hashes();
    if std::env::var_os("NSD_AGGIORNA_A1").is_some() {
        std::fs::write(&path, &now).unwrap();
    }
    let written = std::fs::read_to_string(&path).unwrap_or_default();
    assert_eq!(
        written, now,
        "attesi.txt non è aggiornato: NSD_AGGIORNA_A1=1 cargo test -p nsd-recognize-wasm --test a1_nativo"
    );
}

/// The list of `common/mod.rs` holds every folder of `engine/tests/dst/`.
#[test]
fn a1_file_list_is_complete() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/dst");
    let mut folders: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.join("disegno.dst").is_file())
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    folders.sort();
    let listed: Vec<&str> = common::FILES.iter().skip(1).map(|(n, _)| *n).collect();
    assert_eq!(
        listed, folders,
        "aggiungere i nuovi DST a tests/common/mod.rs"
    );
}

/// The same for the PES and JEF files: only the `.nsd`.
#[test]
fn a1_native_hashes_of_the_other_formats() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(EXPECTED_FORMATS);
    let cfg = Config::default();
    let now: String = (formati::FORMAT_FILES.iter())
        .map(|(name, bytes)| {
            let r = nsd_recognize::recognize(bytes, name, &cfg).unwrap();
            format!("{name} {}\n", hex(&r.nsd.unwrap()))
        })
        .collect();
    if std::env::var_os("NSD_AGGIORNA_A1").is_some() {
        std::fs::write(&path, &now).unwrap();
    }
    let written = std::fs::read_to_string(&path).unwrap_or_default();
    assert_eq!(
        written, now,
        "attesi_formati.txt non è aggiornato: NSD_AGGIORNA_A1=1 cargo test -p nsd-recognize-wasm --test a1_nativo"
    );
}

/// The list of `common/formati.rs` holds every file of `engine/tests/formati/`.
#[test]
fn a1_format_list_is_complete() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/formati");
    let mut files = Vec::new();
    for folder in ["novastitch", "originali", "pyembroidery"] {
        for e in std::fs::read_dir(dir.join(folder)).unwrap() {
            let name = e.unwrap().file_name().to_string_lossy().into_owned();
            if name != "NOTICE" {
                files.push(format!("{folder}/{name}"));
            }
        }
    }
    files.sort();
    let listed: Vec<&str> = formati::FORMAT_FILES.iter().map(|(n, _)| *n).collect();
    assert_eq!(listed, files, "aggiornare tests/common/formati.rs");
}
