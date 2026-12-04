//! Helpers shared by the reader tests.
//!
//! [`read`] runs every check that holds for every output of the reader:
//! G.1 (two readings, same bytes), G.3 (valid against stitches.schema.json),
//! W.7 (numbers, indentation, no BOM).

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use nsd_rec_model::{to_json_bytes, Command, Config, ReadConfig, Stitches, Warning};
use nsd_rec_read_dst::read_dst;
use serde_json::Value;

/// Root of the repository.
pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn validator() -> &'static jsonschema::Validator {
    static VALIDATOR: OnceLock<jsonschema::Validator> = OnceLock::new();
    VALIDATOR.get_or_init(|| {
        let dir = repo_root().join("spec/recognition/schema");
        let load = |name: &str| -> Value {
            serde_json::from_slice(&std::fs::read(dir.join(name)).unwrap()).unwrap()
        };
        let common = load("common.schema.json");
        let stitches = load("stitches.schema.json");
        let registry = jsonschema::Registry::new()
            .add("urn:nsd:recognition:common", common)
            .unwrap()
            .prepare()
            .unwrap();
        // The validator owns everything it needs once built.
        let registry: &'static _ = Box::leak(Box::new(registry));
        jsonschema::options()
            .with_registry(registry)
            .build(&stitches)
            .unwrap()
    })
}

/// G.3: `bytes` is valid against stitches.schema.json.
pub fn assert_schema_valid(bytes: &[u8]) {
    let value: Value = serde_json::from_slice(bytes).unwrap();
    let errors: Vec<String> = validator()
        .iter_errors(&value)
        .map(|e| format!("{} @ {}", e, e.instance_path()))
        .collect();
    assert!(errors.is_empty(), "stitches.json non valido: {errors:#?}");
}

/// W.7: no BOM, two-space indentation, final newline, numbers per SPEC.
pub fn assert_w7(bytes: &[u8]) {
    assert!(!bytes.starts_with(b"\xEF\xBB\xBF"), "BOM");
    let text = std::str::from_utf8(bytes).expect("UTF-8");
    assert!(text.ends_with('\n'), "manca l'a capo finale");
    let mut previous = 0usize;
    for line in text.lines() {
        assert!(!line.starts_with('\t'), "tabulazione");
        let indent = line.len() - line.trim_start_matches(' ').len();
        assert_eq!(indent % 2, 0, "indentazione dispari: «{line}»");
        assert!(indent <= previous + 2, "indentazione a salti: «{line}»");
        previous = indent;
    }
    for number in number_tokens(text) {
        assert!(!number.contains(['e', 'E']), "esponente: {number}");
        assert_ne!(number, "-0", "-0");
        if let Some((_, decimals)) = number.split_once('.') {
            assert!(decimals.len() <= 6, "più di 6 decimali: {number}");
            assert!(!decimals.ends_with('0'), "zero finale: {number}");
        }
    }
}

/// Number tokens of a JSON text, outside strings.
pub fn number_tokens(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    let mut in_string = false;
    while i < bytes.len() {
        let c = bytes[i];
        if in_string {
            match c {
                b'\\' => i += 1,
                b'"' => in_string = false,
                _ => {}
            }
            i += 1;
        } else if c == b'"' {
            in_string = true;
            i += 1;
        } else if c == b'-' || c.is_ascii_digit() {
            let start = i;
            while i < bytes.len()
                && matches!(bytes[i], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9')
            {
                i += 1;
            }
            out.push(&text[start..i]);
        } else {
            i += 1;
        }
    }
    out
}

/// Reads `bytes` twice with `cfg` and runs G.1, G.3 and W.7.
pub fn read_bytes_with(bytes: &[u8], name: &str, cfg: &ReadConfig) -> Stitches {
    let first = read_dst(bytes, name, cfg).expect("lettura riuscita");
    let second = read_dst(bytes, name, cfg).expect("lettura riuscita");
    let a = to_json_bytes(&first);
    let b = to_json_bytes(&second);
    assert_eq!(a, b, "G.1: due letture, byte diversi");
    assert_schema_valid(&a);
    assert_w7(&a);
    first
}

/// [`read_bytes_with`] with the default configuration.
pub fn read_bytes(bytes: &[u8]) -> Stitches {
    read_bytes_with(bytes, "prova.dst", &ReadConfig::default())
}

/// Builds a file with the testkit and reads it.
pub fn read(desc: &str) -> Stitches {
    read_bytes(&nsd_rec_testkit::build(desc).expect("descrizione valida"))
}

/// Builds a file with the testkit and reads it with a configuration.
pub fn read_cfg(desc: &str, config_json: &str) -> Stitches {
    let cfg = Config::from_json(config_json).unwrap().read;
    read_bytes_with(
        &nsd_rec_testkit::build(desc).expect("descrizione valida"),
        "prova.dst",
        &cfg,
    )
}

/// Codes of the warnings, in order.
pub fn codes(s: &Stitches) -> Vec<&str> {
    s.warnings.iter().map(|w| w.code.as_str()).collect()
}

/// The only warning with `code`.
pub fn warning<'a>(s: &'a Stitches, code: &str) -> &'a Warning {
    let found: Vec<&Warning> = s.warnings.iter().filter(|w| w.code == code).collect();
    assert_eq!(found.len(), 1, "avvisi {code}: {:?}", s.warnings);
    found[0]
}

/// Commands of the records.
pub fn commands(s: &Stitches) -> Vec<Command> {
    s.records.iter().map(|r| r.command).collect()
}

/// Pairs (x, y) of the records.
pub fn positions(s: &Stitches) -> Vec<(f64, f64)> {
    s.records.iter().map(|r| (r.x, r.y)).collect()
}

/// Ranges as pairs.
pub fn pairs(ranges: &[nsd_rec_model::Range]) -> Vec<(usize, usize)> {
    ranges.iter().map(|r| (r.0, r.1)).collect()
}

/// A small deterministic generator (no randomness in the tests' inputs).
pub struct Lcg(pub u64);

impl Lcg {
    pub fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }

    /// Uniform in `-max..=max`.
    pub fn step(&mut self, max: i32) -> i32 {
        (self.next() % (2 * max as u64 + 1)) as i32 - max
    }
}
