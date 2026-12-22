//! Checks shared by the tests of steps 2–6 and of the whole chain.
//!
//! - [`dst_files`]: every DST of the test collection (`engine/tests/dst/`)
//!   and the example of the contract;
//! - [`assert_valid`]: G.3 / W.6, an output against its schema;
//! - [`assert_w7`]: W.7, the layout of every JSON the engine writes.
//!
//! The schemas are read from the repository at run time, so a test always
//! checks the schemas of its own commit.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde_json::{json, Value};

/// Root of the repository.
pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// A DST file of the tests: short name and path.
#[derive(Debug, Clone)]
pub struct DstFile {
    /// Folder name (`019-test100k`) or `esempio`.
    pub name: String,
    pub path: PathBuf,
}

impl DstFile {
    pub fn bytes(&self) -> Vec<u8> {
        std::fs::read(&self.path).unwrap()
    }

    /// The name given to the engine: the file name the user would have.
    pub fn file_name(&self) -> String {
        format!("{}.dst", self.name)
    }
}

/// `spec/recognition/examples/esempio.dst`, then every
/// `engine/tests/dst/<NNN>-<nome>/disegno.dst`, sorted.
pub fn dst_files() -> Vec<DstFile> {
    let root = repo_root();
    let mut out = vec![DstFile {
        name: "esempio".to_owned(),
        path: root.join("spec/recognition/examples/esempio.dst"),
    }];
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(root.join("engine/tests/dst"))
        .into_iter()
        .flatten()
        .map(|e| e.unwrap().path())
        .filter(|p| p.join("disegno.dst").is_file())
        .collect();
    dirs.sort();
    for dir in dirs {
        out.push(DstFile {
            name: dir.file_name().unwrap().to_string_lossy().into_owned(),
            path: dir.join("disegno.dst"),
        });
    }
    out
}

/// The files of `engine/tests/formati/<folder>/` with one of `extensions`,
/// sorted: path and name.
pub fn format_files(folder: &str, extensions: &[&str]) -> Vec<(PathBuf, String)> {
    let dir = repo_root().join("engine/tests/formati").join(folder);
    let mut out: Vec<(PathBuf, String)> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .map(|p| (p.clone(), p.file_name().unwrap().to_string_lossy().into()))
        .filter(|(_, name): &(PathBuf, String)| {
            let extension = name.rsplit_once('.').map_or("", |(_, e)| e);
            extensions.contains(&extension.to_ascii_lowercase().as_str())
        })
        .collect();
    out.sort();
    out
}

/// A truth file of M3 (`engine/tests/verita/<nome>.nsd`, written by hand)
/// and the DST that NOVAstitch Designer made of it (`<nome>.dst`).
#[derive(Debug, Clone)]
pub struct TruthFile {
    pub name: String,
    pub nsd: PathBuf,
    pub dst: PathBuf,
}

impl TruthFile {
    /// The hand-written design.
    pub fn design(&self) -> Value {
        load(self.nsd.clone())
    }

    pub fn dst_bytes(&self) -> Vec<u8> {
        std::fs::read(&self.dst).unwrap()
    }

    pub fn file_name(&self) -> String {
        format!("{}.dst", self.name)
    }
}

/// Every `engine/tests/verita/<nome>.nsd` with its `<nome>.dst`, sorted.
pub fn truth_files() -> Vec<TruthFile> {
    let dir = repo_root().join("engine/tests/verita");
    let mut out: Vec<TruthFile> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "nsd"))
        .map(|nsd| {
            let name = nsd.file_stem().unwrap().to_string_lossy().into_owned();
            TruthFile {
                dst: dir.join(format!("{name}.dst")),
                name,
                nsd,
            }
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    for f in &out {
        assert!(
            f.dst.is_file(),
            "manca {}: eseguire genera.sh",
            f.dst.display()
        );
    }
    out
}

/// The truth file `name`.
pub fn truth_file(name: &str) -> TruthFile {
    truth_files()
        .into_iter()
        .find(|f| f.name == name)
        .unwrap_or_else(|| panic!("file di verità sconosciuto: {name}"))
}

fn load(path: PathBuf) -> Value {
    serde_json::from_slice(&std::fs::read(&path).unwrap())
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

struct Validators {
    intermediates: Vec<(&'static str, jsonschema::Validator)>,
    nsd: jsonschema::Validator,
    document: jsonschema::Validator,
    object: jsonschema::Validator,
}

fn validators() -> &'static Validators {
    static V: OnceLock<Validators> = OnceLock::new();
    V.get_or_init(|| {
        let root = repo_root();
        let rec = root.join("spec/recognition/schema");
        let std_dir = root.join("schema");
        let mut registry = jsonschema::Registry::new();
        for (id, path) in [
            ("urn:nsd:recognition:common", rec.join("common.schema.json")),
            (
                "urn:nsd:recognition:extension",
                rec.join("recognition.schema.json"),
            ),
            ("urn:nsd:schema:core", std_dir.join("core.schema.json")),
        ] {
            registry = registry.add(id, load(path)).unwrap();
        }
        let registry: &'static _ = Box::leak(Box::new(registry.prepare().unwrap()));
        let build = |schema: &Value| {
            jsonschema::options()
                .with_registry(registry)
                .build(schema)
                .unwrap()
        };
        let intermediates = [
            "stitches",
            "segments",
            "regions",
            "classified",
            "shapes",
            "objects",
        ]
        .into_iter()
        .map(|kind| (kind, build(&load(rec.join(format!("{kind}.schema.json"))))))
        .collect();
        Validators {
            intermediates,
            nsd: build(&load(std_dir.join("nsd.schema.json"))),
            document: build(&json!({"$ref": "urn:nsd:recognition:extension#/$defs/document"})),
            object: build(&json!({"$ref": "urn:nsd:recognition:extension#/$defs/object"})),
        }
    })
}

fn errors(v: &jsonschema::Validator, value: &Value) -> Vec<String> {
    v.iter_errors(value)
        .map(|e| format!("{e} @ {}", e.instance_path()))
        .collect()
}

/// Key of the recognition data in an `.nsd`.
pub const RECOGNITION_KEY: &str = "io.github.effepol.recognition";

/// Validation errors of `value` as a file of `kind`: `stitches`, `segments`,
/// `classified`, `shapes`, `objects` (their schema in
/// `spec/recognition/schema/`) or `nsd` (the standard's schema, then the
/// extension `io.github.effepol.recognition` of the document and of every
/// object).
pub fn schema_errors(kind: &str, value: &Value) -> Vec<String> {
    let v = validators();
    if kind != "nsd" {
        let (_, validator) = v
            .intermediates
            .iter()
            .find(|(k, _)| *k == kind)
            .unwrap_or_else(|| panic!("tipo sconosciuto: {kind}"));
        return errors(validator, value);
    }
    let mut out = errors(&v.nsd, value);
    match value.pointer("/nova/ext/io.github.effepol.recognition") {
        Some(doc) => out.extend(errors(&v.document, doc)),
        None => out.push("manca nova.ext[io.github.effepol.recognition]".to_owned()),
    }
    for (i, object) in value["objects"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        match object.get(RECOGNITION_KEY) {
            Some(rec) => out.extend(
                errors(&v.object, rec)
                    .into_iter()
                    .map(|e| format!("objects[{i}]: {e}")),
            ),
            None => out.push(format!("objects[{i}]: manca {RECOGNITION_KEY}")),
        }
    }
    out
}

/// G.3 / W.6: `bytes` is a valid file of `kind` (see [`schema_errors`]).
pub fn assert_valid(kind: &str, bytes: &[u8]) {
    let value: Value = serde_json::from_slice(bytes).expect("JSON");
    let errors = schema_errors(kind, &value);
    assert!(errors.is_empty(), "{kind} non valido: {errors:#?}");
}

/// W.7: no BOM, two-space indentation, final newline, numbers per SPEC §3.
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
