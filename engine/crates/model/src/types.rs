//! Types of `common.schema.json` and `stitches.schema.json`.
//!
//! Field names in camelCase, as in the schemas. Every object keeps the fields
//! it does not know in `extra` (`#[serde(flatten)]`), so a file read and
//! written again loses nothing. No map depends on a hash: unknown fields are
//! in `serde_json::Map` (sorted), header fields in [`HeaderFields`] (file order).

use std::fmt;

use serde::de::{MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

/// `format` of stitches.json.
pub const STITCHES_FORMAT: &str = "nsd-recognition/stitches";
/// `unit` of stitches.json.
pub const UNIT_MM: &str = "mm";
/// `frame` of stitches.json.
pub const FRAME_START_Y_DOWN: &str = "start-y-down";

/// The machine file the chain started from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub name: String,
    pub format: String,
    /// SHA-256 of every byte of the file, 64 lowercase hex digits.
    pub sha256: String,
    pub bytes: u64,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// The program that wrote the file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Engine {
    pub name: String,
    pub version: String,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A warning: stable code (CONTRATTO.md §1.5) and a message for people.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Warning {
    pub code: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Warning {
    /// A warning without record or item.
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Warning {
            code: code.to_owned(),
            message: message.into(),
            record: None,
            item: None,
            extra: Map::new(),
        }
    }

    /// The same warning, pointing at a record.
    pub fn at(mut self, record: usize) -> Self {
        self.record = Some(record);
        self
    }
}

/// Inclusive range of record indices `[first, last]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Range(pub usize, pub usize);

/// Bounding box in mm.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bounds {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

/// Command of a record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Command {
    Stitch,
    Jump,
    Color,
    SequinMode,
    SequinEject,
    End,
}

impl Command {
    /// `stitch` and `sequinEject`: the needle goes through the fabric.
    pub fn is_penetration(self) -> bool {
        matches!(self, Command::Stitch | Command::SequinEject)
    }
}

/// One record: absolute position in mm after the record, and its command.
/// Written as `[x, y, command]`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(from = "(f64, f64, Command)", into = "(f64, f64, Command)")]
pub struct Record {
    pub x: f64,
    pub y: f64,
    pub command: Command,
}

impl From<(f64, f64, Command)> for Record {
    fn from((x, y, command): (f64, f64, Command)) -> Self {
        Record { x, y, command }
    }
}

impl From<Record> for (f64, f64, Command) {
    fn from(r: Record) -> Self {
        (r.x, r.y, r.command)
    }
}

/// `+X -X +Y -Y` of the header, in mm, as the header stores them.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Extents {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plus_x: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minus_x: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plus_y: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minus_y: Option<f64>,
}

/// A `TC` line of the header.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeaderThread {
    /// `#rrggbb`.
    pub color: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catalog: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Header lines, prefix -> value, in the order of the file. The first line
/// of a prefix wins. Written as a JSON object.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HeaderFields(Vec<(String, String)>);

impl HeaderFields {
    pub fn new() -> Self {
        HeaderFields(Vec::new())
    }

    /// Adds a line unless the prefix is already there. Returns whether it was added.
    pub fn insert_first(&mut self, key: String, value: String) -> bool {
        if self.get(&key).is_some() {
            return false;
        }
        self.0.push((key, value));
        true
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }
}

impl Serialize for HeaderFields {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (k, v) in &self.0 {
            map.serialize_entry(k, v)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for HeaderFields {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct FieldsVisitor;

        impl<'de> Visitor<'de> for FieldsVisitor {
            type Value = HeaderFields;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an object of strings")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<HeaderFields, A::Error> {
                let mut fields = HeaderFields::new();
                while let Some((k, v)) = access.next_entry::<String, String>()? {
                    fields.insert_first(k, v);
                }
                Ok(fields)
            }
        }

        deserializer.deserialize_map(FieldsVisitor)
    }
}

/// The header of the machine file.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Header {
    pub present: bool,
    /// Byte where the records start: 512 with a header, 0 or 512 without.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_start: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Every header line, prefix -> value, in the order of the file.
    pub fields: HeaderFields,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stitch_count: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_changes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extents: Option<Extents>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threads: Option<Vec<HeaderThread>>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// stitches.json: every record of the machine file (step 1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stitches {
    pub format: String,
    pub version: u32,
    pub source: Source,
    pub engine: Engine,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config: Option<Value>,
    pub warnings: Vec<Warning>,
    pub unit: String,
    pub frame: String,
    pub header: Header,
    pub records: Vec<Record>,
    pub blocks: Vec<Range>,
    pub trims: Vec<Range>,
    pub bounds: Bounds,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[cfg(test)]
mod tests {
    use super::{Command, Range, Record, Stitches};
    use crate::to_json_bytes;
    use serde_json::Value;

    const EXAMPLE: &str = include_str!("../../../../spec/recognition/examples/stitches.json");

    #[test]
    fn the_example_reads() {
        let s: Stitches = serde_json::from_str(EXAMPLE).unwrap();
        assert_eq!(s.records.len(), 53);
        assert_eq!(
            s.records[13],
            Record {
                x: 10.2,
                y: 0.2,
                command: Command::Jump
            }
        );
        assert_eq!(s.blocks, [Range(0, 52)]);
        assert_eq!(s.header.fields.get("AX"), Some("+  300"));
        assert_eq!(s.header.last, Some([30.0, 3.0]));
    }

    /// Every number as f64: `1.0` and `1` are the same value.
    fn numbers_as_f64(v: Value) -> Value {
        match v {
            Value::Number(n) => Value::from(n.as_f64().unwrap()),
            Value::Array(a) => Value::Array(a.into_iter().map(numbers_as_f64).collect()),
            Value::Object(o) => {
                Value::Object(o.into_iter().map(|(k, v)| (k, numbers_as_f64(v))).collect())
            }
            other => other,
        }
    }

    /// Read and written again, the example keeps every value.
    #[test]
    fn the_example_round_trips() {
        let s: Stitches = serde_json::from_str(EXAMPLE).unwrap();
        let again: Value = serde_json::from_slice(&to_json_bytes(&s)).unwrap();
        let original: Value = serde_json::from_str(EXAMPLE).unwrap();
        assert_eq!(numbers_as_f64(again), numbers_as_f64(original));
    }

    #[test]
    fn unknown_fields_are_kept() {
        let mut v: Value = serde_json::from_str(EXAMPLE).unwrap();
        v["nuovo"] = Value::from("x");
        v["source"]["altro"] = Value::from(1);
        v["header"]["campo"] = Value::Bool(true);
        let s: Stitches = serde_json::from_value(v.clone()).unwrap();
        let again: Value = serde_json::from_slice(&to_json_bytes(&s)).unwrap();
        assert_eq!(numbers_as_f64(again), numbers_as_f64(v));
    }
}
