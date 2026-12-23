//! A.1, WebAssembly side: the chain runs in Node (wasm-bindgen-test) on
//! every test file and gives the same `.nsd`, byte for byte, as the native
//! build: same SHA-256 as `attesi.txt`. So do
//! `regions.json` and the covers and the outlines (K.1).
//!
//! `cargo test --target wasm32-unknown-unknown -p nsd-recognize-wasm`, with
//! `wasm-bindgen-test-runner` as runner (CI job `wasm-a1`).

#![cfg(target_arch = "wasm32")]

mod common;
#[path = "common/formati.rs"]
mod formati;

use nsd_rec_model::Config;
use sha2::{Digest, Sha256};
use wasm_bindgen_test::wasm_bindgen_test;

const EXPECTED: &str = include_str!("attesi.txt");

fn hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

#[wasm_bindgen_test]
fn a1_same_bytes_as_native() {
    let cfg = Config::default();
    let mut differ = Vec::new();
    for (line, (name, bytes)) in EXPECTED.lines().zip(common::FILES) {
        let (expected_name, expected) = line.split_once(' ').unwrap();
        assert_eq!(expected_name, *name);
        let r = nsd_recognize::recognize(bytes, &format!("{name}.dst"), &cfg).unwrap();
        let [regions, covers, outlines, columns] = common::steps(bytes, &cfg).map(|b| hex(&b));
        let found = format!(
            "{} {regions} {covers} {outlines} {columns}",
            hex(&r.nsd.unwrap())
        );
        if found != expected {
            differ.push(*name);
        }
    }
    assert_eq!(EXPECTED.lines().count(), common::FILES.len());
    assert!(
        differ.is_empty(),
        "A.1: byte diversi dal nativo: {differ:?}"
    );
}

/// PES and JEF: the same `.nsd` as the native build.
#[wasm_bindgen_test]
fn a1_same_bytes_as_native_other_formats() {
    let cfg = Config::default();
    let found: String = (formati::FORMAT_FILES.iter())
        .map(|(name, bytes)| {
            let r = nsd_recognize::recognize(bytes, name, &cfg).unwrap();
            format!("{name} {}\n", hex(&r.nsd.unwrap()))
        })
        .collect();
    assert_eq!(found, include_str!("attesi_formati.txt"));
}

/// The exported function, as JavaScript calls it.
#[wasm_bindgen_test]
fn exported_function() {
    let (name, bytes) = common::FILES[0];
    let out = nsd_recognize_wasm::recognize(bytes, &format!("{name}.dst"), None).unwrap();
    assert!(out.is_object());
}
