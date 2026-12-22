//! WebAssembly module of the recognition engine (CONTRATTO.md §3.8).
//!
//! ```text
//! recognize(bytes: Uint8Array, name: string, config?: string)
//!     → { nsd: string, warnings: Warning[], summary: Summary }
//! recognizeWithIntermediates(bytes, name, config?)
//!     → the same, plus stitches, regions, classified, shapes, objects
//!       (the text of each intermediate file)
//! ```
//!
//! `bytes` is a DST, PES or JEF file: the format comes from the bytes, or from
//! the extension of `name` when they do not say.
//!
//! Meant for a Web Worker: no threads, no network. No schema validation here
//! (decision of M2: it stays out of the module to keep it small). An error
//! is thrown as a string.

use nsd_rec_model::{Config, Warning};
use nsd_recognize::Step;
use serde::Serialize;
use serde_json::Value;
use wasm_bindgen::prelude::*;

/// What `recognize` returns.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Output {
    /// The text of the `.nsd`.
    pub nsd: String,
    pub warnings: Vec<Warning>,
    /// `summary` of the provenance in the `.nsd`.
    pub summary: Value,
    #[serde(flatten)]
    pub intermediates: Option<Intermediates>,
}

/// The text of every intermediate file, for debugging.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Intermediates {
    pub stitches: String,
    /// `segments.json` in the mode `commands`.
    pub regions: String,
    pub classified: String,
    pub shapes: String,
    pub objects: String,
}

/// The chain on `bytes`, as the WebAssembly functions run it.
pub fn run(
    bytes: &[u8],
    name: &str,
    config: Option<&str>,
    with_intermediates: bool,
) -> Result<Output, String> {
    let cfg = match config {
        None => Config::default(),
        Some(text) => Config::from_json(text).map_err(|e| e.to_string())?,
    };
    let r = nsd_recognize::recognize(bytes, name, &cfg).map_err(|e| e.to_string())?;
    let nsd_bytes = r.nsd.clone().ok_or("nessun .nsd")?;
    let doc: Value = serde_json::from_slice(&nsd_bytes).map_err(|e| e.to_string())?;
    let summary = doc["nova"]["ext"]["io.github.effepol.recognition"]["summary"].clone();
    let text = |step: Step| -> String {
        String::from_utf8(r.intermediate_bytes(step).unwrap_or_default()).unwrap_or_default()
    };
    let intermediates = with_intermediates.then(|| Intermediates {
        stitches: text(Step::Read),
        regions: text(Step::Regions),
        classified: text(Step::Classify),
        shapes: text(Step::Shape),
        objects: text(Step::Params),
    });
    Ok(Output {
        nsd: String::from_utf8(nsd_bytes).map_err(|e| e.to_string())?,
        warnings: r.warnings(),
        summary,
        intermediates,
    })
}

#[allow(deprecated)] // JsValue::from_serde: JSON.parse of serde_json's text.
fn to_js(out: &Output) -> Result<JsValue, JsValue> {
    JsValue::from_serde(out).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Bytes of a DST, PES or JEF → `{ nsd, warnings, summary }`.
#[wasm_bindgen]
pub fn recognize(bytes: &[u8], name: &str, config: Option<String>) -> Result<JsValue, JsValue> {
    let out = run(bytes, name, config.as_deref(), false).map_err(|e| JsValue::from_str(&e))?;
    to_js(&out)
}

/// As [`recognize`], plus the text of every intermediate file.
#[wasm_bindgen(js_name = recognizeWithIntermediates)]
pub fn recognize_with_intermediates(
    bytes: &[u8],
    name: &str,
    config: Option<String>,
) -> Result<JsValue, JsValue> {
    let out = run(bytes, name, config.as_deref(), true).map_err(|e| JsValue::from_str(&e))?;
    to_js(&out)
}

#[cfg(test)]
mod tests {
    use super::run;

    #[test]
    fn output() {
        let bytes = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../spec/recognition/examples/esempio.dst"
        ))
        .unwrap();
        let out = run(&bytes, "esempio.dst", None, false).unwrap();
        assert!(out.nsd.starts_with("{\n"));
        assert_eq!(out.summary["objects"], 2);
        assert!(out.intermediates.is_none());
        let out = run(
            &bytes,
            "esempio.dst",
            Some("{\"read\":{\"trimJumps\":4}}"),
            true,
        )
        .unwrap();
        let i = out.intermediates.unwrap();
        assert!(i.stitches.contains("nsd-recognition/stitches"));
        assert!(i.objects.contains("nsd-recognition/objects"));
        assert!(run(&bytes, "e.dst", Some("[]"), false).is_err());
        assert!(run(b"", "e.dst", None, false).is_err());
    }
}
