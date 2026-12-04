//! Validation of a `.nsd` (cargo feature `validate`, CONTRATTO.md §3.7).
//!
//! The document against the standard's schema (`schema/nsd.schema.json`
//! with `core.schema.json`); the provenance of the document and of every
//! object against `spec/recognition/schema/recognition.schema.json`. The
//! schemas are built into the binary.

use std::sync::OnceLock;

use serde_json::{json, Value};

use crate::RECOGNITION_KEY;

const CORE: &str = include_str!("../../../../schema/core.schema.json");
const NSD: &str = include_str!("../../../../schema/nsd.schema.json");
const COMMON: &str = include_str!("../../../../spec/recognition/schema/common.schema.json");
const EXTENSION: &str = include_str!("../../../../spec/recognition/schema/recognition.schema.json");

struct Validators {
    nsd: jsonschema::Validator,
    document: jsonschema::Validator,
    object: jsonschema::Validator,
}

fn validators() -> &'static Validators {
    static V: OnceLock<Validators> = OnceLock::new();
    V.get_or_init(|| {
        let parse = |text: &str| -> Value { serde_json::from_str(text).expect("schema is JSON") };
        let registry = jsonschema::Registry::new()
            .add("urn:nsd:schema:core", parse(CORE))
            .expect("core schema")
            .add("urn:nsd:recognition:common", parse(COMMON))
            .expect("common schema")
            .add("urn:nsd:recognition:extension", parse(EXTENSION))
            .expect("extension schema")
            .prepare()
            .expect("schema registry");
        let registry: &'static _ = Box::leak(Box::new(registry));
        let build = |schema: &Value| {
            jsonschema::options()
                .with_registry(registry)
                .build(schema)
                .expect("valid schema")
        };
        Validators {
            nsd: build(&parse(NSD)),
            document: build(&json!({"$ref": "urn:nsd:recognition:extension#/$defs/document"})),
            object: build(&json!({"$ref": "urn:nsd:recognition:extension#/$defs/object"})),
        }
    })
}

fn errors(v: &jsonschema::Validator, value: &Value, at: &str) -> Vec<String> {
    v.iter_errors(value)
        .map(|e| format!("{at}{}: {e}", e.instance_path()))
        .collect()
}

/// Checks the bytes of a `.nsd`. `Err` lists every error found.
pub fn validate_nsd(bytes: &[u8]) -> Result<(), Vec<String>> {
    let value: Value = serde_json::from_slice(bytes).map_err(|e| vec![e.to_string()])?;
    let v = validators();
    let mut out = errors(&v.nsd, &value, "");
    match value
        .get("nova")
        .and_then(|n| n.get("ext"))
        .and_then(|e| e.get(RECOGNITION_KEY))
    {
        Some(doc) => out.extend(errors(&v.document, doc, "/nova/ext/recognition")),
        None => out.push(format!("manca nova.ext[\"{RECOGNITION_KEY}\"]")),
    }
    for (i, object) in value["objects"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        match object.get(RECOGNITION_KEY) {
            Some(rec) => out.extend(errors(&v.object, rec, &format!("/objects/{i}/recognition"))),
            None => out.push(format!("/objects/{i}: manca \"{RECOGNITION_KEY}\"")),
        }
    }
    if out.is_empty() {
        Ok(())
    } else {
        Err(out)
    }
}
