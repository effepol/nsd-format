//! K.12, WebAssembly side: the memory of the module after the largest design
//! of the collection (019, over 100,000 stitches). A file of its own: the
//! memory of a module never shrinks, and the other tests share theirs.

#![cfg(target_arch = "wasm32")]

#[allow(dead_code)]
mod common;

use wasm_bindgen_test::{console_log, wasm_bindgen_test};

/// More than this is a defect, MB.
const MOST: usize = 1024;

#[wasm_bindgen_test]
fn k12_memory() {
    let mb = || core::arch::wasm32::memory_size::<0>() * 64 / 1024;
    let (name, bytes) = (common::FILES.iter())
        .find(|f| f.0.starts_with("019"))
        .unwrap();
    let before = mb();
    let cfg = nsd_rec_model::Config::default();
    nsd_recognize::recognize(bytes, name, &cfg).unwrap();
    console_log!("K.12 {name}: {before} MB prima, {} MB dopo", mb());
    assert!(mb() <= MOST);
}
