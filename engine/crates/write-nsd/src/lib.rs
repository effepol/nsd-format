//! NSD writer of the recognition engine: step 6 of the chain
//! (spec/recognition/CONTRATTO.md §1.3, §1.4 and §3.7).
//!
//! Moves the objects into the hoop and writes the `.nsd`: threads, hoop,
//! fabric, options, objects, groups and the provenance of the engine in
//! `nova.ext["io.github.effepol.recognition"]`. Numbers and layout are those
//! of [`nsd_rec_model::to_json_bytes`].
//!
//! With the cargo feature `validate`, [`validate_nsd`] checks a `.nsd`
//! against the standard's schema and the extension's (decision of M2: always
//! in the tests, on request in the command line, never in WebAssembly).

#[cfg(feature = "validate")]
mod validate;

use std::fmt;

use nsd_rec_model::{
    to_json_bytes, Config, Engine, Machine, Object, ObjectRecognition, Objects, Source, SplitGroup,
    Stitches, SubPath, Warning, WriteConfig, ENGINE_NAME, ENGINE_VERSION,
};
use serde::Serialize;
use serde_json::{Map, Value};

#[cfg(feature = "validate")]
pub use validate::validate_nsd;

/// Key of the recognition data in an `.nsd` (document and objects).
pub const RECOGNITION_KEY: &str = "io.github.effepol.recognition";
/// Version of the extension's data.
pub const RECOGNITION_VERSION: u32 = 1;
/// `nova.schemaVersion` written by the engine.
pub const NOVA_SCHEMA_VERSION: u32 = 1;
/// Fabric of every recognised design (decision of 04/12, §1.3).
pub const FABRIC: &str = "cotton";
/// Thread weight of the design and of every thread (decision of 04/12).
pub const THREAD_WEIGHT: u32 = 40;
/// DST unit in mm.
pub const DST_UNIT: f64 = 0.1;

/// A defect of the engine found while writing: never a problem of the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteError {
    /// `stitches` and `objects` come from different files (`source.mismatch`).
    SourceMismatch,
    /// An object uses a thread the design does not have.
    Thread { object: String, thread: u32 },
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WriteError::SourceMismatch => write!(
                f,
                "source.mismatch: stitches e objects vengono da file diversi"
            ),
            WriteError::Thread { object, thread } => {
                write!(f, "l'oggetto {object} usa il filo {thread}, che non esiste")
            }
        }
    }
}

impl std::error::Error for WriteError {}

/// Where the design goes in the hoop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    /// Size of the stitched area (mm).
    pub width: f64,
    pub height: f64,
    /// Side of the square hoop (mm).
    pub side: f64,
    /// Position of the start point in the hoop (mm): x_nsd = x + offset.
    pub offset: [f64; 2],
}

/// Side of the hoop for a design of `width` × `height` mm: the smallest of
/// `write.hoopSizes` that holds the larger side plus `write.margin` per side,
/// then steps of `write.hoopStepAfter` after the last size.
pub fn hoop_side(width: f64, height: f64, cfg: &WriteConfig) -> f64 {
    let need = width.max(height) + 2.0 * cfg.margin;
    let fits = |side: f64| side >= need - 1e-9;
    let mut sizes = cfg.hoop_sizes.clone();
    sizes.sort_by(f64::total_cmp);
    if let Some(&side) = sizes.iter().find(|&&s| fits(s)) {
        return side;
    }
    let mut side = sizes[sizes.len() - 1];
    while !fits(side) {
        side += cfg.hoop_step_after;
    }
    side
}

/// Hoop and offset of `st` (§1.4): the hoop around the penetrations, the
/// design in the middle, the offset rounded to `write.snapOffset`.
pub fn placement(st: &Stitches, cfg: &WriteConfig) -> Placement {
    let b = st.bounds;
    let width = b.max_x - b.min_x;
    let height = b.max_y - b.min_y;
    let side = hoop_side(width, height, cfg);
    let offset = [
        snap(side / 2.0, b.min_x, b.max_x, cfg.snap_offset),
        snap(side / 2.0, b.min_y, b.max_y, cfg.snap_offset),
    ];
    Placement {
        width,
        height,
        side,
        offset,
    }
}

/// `half − (min + max) / 2`, rounded to `step`. Computed in tenths of a mm
/// when `step` is a multiple of 0.1 mm, so the result is exact on the grid
/// of the DST.
fn snap(half: f64, min: f64, max: f64, step: f64) -> f64 {
    let raw = half - (min + max) / 2.0;
    if step <= 0.0 {
        return raw;
    }
    let step_units = step / DST_UNIT;
    if (step_units - step_units.round()).abs() < 1e-9 && step_units.round() >= 1.0 {
        let s = step_units.round();
        let units = |v: f64| (v / DST_UNIT).round();
        // Twice the offset, in tenths: an integer.
        let twice = 2.0 * units(half) - units(min) - units(max);
        let n = (twice / 2.0 / s).round();
        return n * s / 10.0;
    }
    (raw / step).round() * step
}

/// `v + offset`, exact on the grid of the DST when both are on it.
fn shift(v: f64, offset: f64) -> f64 {
    let (a, b) = (v / DST_UNIT, offset / DST_UNIT);
    if (a - a.round()).abs() < 1e-6 && (b - b.round()).abs() < 1e-6 {
        (a.round() + b.round()) / 10.0
    } else {
        v + offset
    }
}

/// Writes the `.nsd` of `obj`, read from `st`, with the configuration `cfg`.
pub fn write_nsd(st: &Stitches, obj: &Objects, cfg: &Config) -> Result<Vec<u8>, WriteError> {
    if st.source.sha256 != obj.source.sha256 {
        return Err(WriteError::SourceMismatch);
    }
    let w = &cfg.write;
    let place = placement(st, w);
    let thread_count = st.blocks.len() as u32;

    // Threads: one per block.
    let header_colors: Vec<&str> = st
        .header
        .threads
        .iter()
        .flatten()
        .map(|t| t.color.as_str())
        .collect();
    let threads: Vec<Thread> = (1..=thread_count)
        .map(|n| {
            let i = (n - 1) as usize;
            let color = match header_colors.get(i) {
                Some(c) if w.use_header_colors => (*c).to_owned(),
                _ => w.palette[i % w.palette.len()].clone(),
            };
            Thread {
                id: format!("t{n}"),
                name: w.thread_name.replace("{n}", &n.to_string()),
                color,
                weight: THREAD_WEIGHT,
            }
        })
        .collect();

    // Objects, moved into the hoop.
    let mut objects = Vec::new();
    let mut group_names = Map::new();
    for o in &obj.objects {
        if o.thread == 0 || o.thread > thread_count {
            return Err(WriteError::Thread {
                object: o.id.clone(),
                thread: o.thread,
            });
        }
        let split = |g: &&String| obj.split_groups.iter().any(|s| s.id == **g);
        let group = (o.group.as_ref())
            .filter(|g| w.group_runs || split(g))
            .cloned();
        if let Some(g) = &group {
            let split = obj.split_groups.iter().position(|s| s.id == *g);
            let name = match split {
                Some(n) => w.split_name.replace("{n}", &(n + 1).to_string()),
                None => group_name(g, o.thread, w),
            };
            group_names.insert(g.clone(), Value::from(name));
        }
        objects.push(NsdObject {
            id: &o.id,
            thread: format!("t{}", o.thread),
            group,
            paths: o.paths.iter().map(|p| moved(p, place.offset)).collect(),
            stitch: &o.stitch,
            routed: o.routed,
            start: o.start.map(|p| at(p, place.offset)),
            end: o.end.map(|p| at(p, place.offset)),
            ties: &o.ties,
            lock: o.lock.as_ref(),
            force_lock: o.force_lock,
            trim_after: o.trim_after,
            link: o.link.as_deref(),
            nova: o.nova.as_ref(),
            recognition: &o.recognition,
        });
    }

    let mut warnings = st.warnings.clone();
    warnings.extend(obj.warnings.iter().cloned());
    let doc = Document {
        version: 1,
        name: design_name(st, w),
        threads,
        fabric: FABRIC,
        hoop: Hoop {
            name: hoop_name(place.side),
            width: place.side,
            height: place.side,
            shape: "rect",
        },
        machine: &obj.machine,
        options: Options {
            origin: place.offset,
            thread_weight: THREAD_WEIGHT,
        },
        group_names: (!group_names.is_empty()).then_some(group_names),
        objects,
        nova: Nova {
            schema_version: NOVA_SCHEMA_VERSION,
            app: App {
                name: ENGINE_NAME,
                version: ENGINE_VERSION,
            },
            ext: Ext {
                recognition: Provenance {
                    version: RECOGNITION_VERSION,
                    engine: nsd_rec_model::engine(),
                    mode: cfg.mode.name(),
                    source: &st.source,
                    config: serde_json::to_value(cfg).expect("Config is JSON"),
                    hoop: ProvenanceHoop {
                        content: Size {
                            width: place.width,
                            height: place.height,
                        },
                        margin: w.margin,
                        size: place.side,
                    },
                    transform: Transform {
                        unit: DST_UNIT,
                        flip_y: true,
                        offset: place.offset,
                    },
                    summary: summary(st, &obj.objects),
                    warnings,
                },
            },
            split_groups: (obj.split_groups.iter())
                .map(|g| split_group(g, place.offset))
                .collect(),
        },
    };
    Ok(to_json_bytes(&doc))
}

/// A `SplitGroup` of `nsd.schema.json`, moved into the hoop.
fn split_group(g: &SplitGroup, offset: [f64; 2]) -> Value {
    let lines = |l: &[[[f64; 2]; 2]]| -> Vec<[[f64; 2]; 2]> {
        l.iter().map(|r| r.map(|p| at(p, offset))).collect()
    };
    let paths: Vec<SubPath> = g.paths.iter().map(|p| moved(p, offset)).collect();
    serde_json::json!({
        "id": g.id,
        "source": {
            "id": format!("{}.source", g.id),
            "thread": format!("t{}", g.thread),
            "paths": paths,
            "stitch": { "type": "satin" },
        },
        "cuts": lines(&g.cuts),
        "rungs": lines(&g.rungs),
        "start": g.start.map(|p| at(p, offset)),
        "end": g.end.map(|p| at(p, offset)),
        "stitch": g.stitch,
        "pieceIds": g.piece_ids,
        "linkIds": g.link_ids,
        "overlap": g.overlap,
        "laps": lines(&g.laps),
        "underlay": g.underlay,
    })
}

/// A point moved into the hoop, to a tenth of a micron.
fn at(p: [f64; 2], offset: [f64; 2]) -> [f64; 2] {
    let r4 = |v: f64| (v * 1e4).round() / 1e4;
    [r4(shift(p[0], offset[0])), r4(shift(p[1], offset[1]))]
}

fn moved(p: &SubPath, offset: [f64; 2]) -> SubPath {
    let mut out = p.clone();
    for n in &mut out.nodes {
        n.p = [shift(n.p[0], offset[0]), shift(n.p[1], offset[1])];
        for h in [&mut n.i, &mut n.o].into_iter().flatten() {
            *h = [shift(h[0], offset[0]), shift(h[1], offset[1])];
        }
    }
    out
}

/// `LA` of the header, or the file name without extension when the label is
/// empty or a placeholder (`write.placeholderLabels`).
pub fn design_name(st: &Stitches, w: &WriteConfig) -> String {
    let label = st.header.label.as_deref().unwrap_or("").trim();
    if !label.is_empty() && !w.placeholder_labels.iter().any(|p| p.trim() == label) {
        return label.to_owned();
    }
    let name = st.source.name.as_str();
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    match base.rfind('.') {
        Some(dot) if dot > 0 => base[..dot].to_owned(),
        _ => base.to_owned(),
    }
}

/// `Telaio N × N cm`.
fn hoop_name(side: f64) -> String {
    let cm = nsd_rec_model::format_number(side / 10.0).replace('.', ",");
    format!("Telaio {cm} × {cm} cm")
}

/// `write.groupName` for the run id `b<thread>.r<run>`.
fn group_name(group: &str, thread: u32, w: &WriteConfig) -> String {
    let run = group.rsplit_once(".r").map_or(group, |(_, r)| r).to_owned();
    w.group_name
        .replace("{thread}", &thread.to_string())
        .replace("{run}", &run)
}

fn summary(st: &Stitches, objects: &[Object]) -> Summary {
    let penetrations = |r: &nsd_rec_model::Range| {
        st.records[r.0..=r.1.min(st.records.len() - 1)]
            .iter()
            .filter(|x| x.command.is_penetration())
            .count() as u64
    };
    let manual: Vec<&Object> = objects
        .iter()
        .filter(|o| o.stitch.get("type") == Some(&Value::from("manual")))
        .collect();
    let mean = if objects.is_empty() {
        0.0
    } else {
        objects
            .iter()
            .map(|o| o.recognition.confidence)
            .sum::<f64>()
            / objects.len() as f64
    };
    Summary {
        records: st.records.len() as u64,
        stitches: st
            .records
            .iter()
            .filter(|r| r.command.is_penetration())
            .count() as u64,
        objects: objects.len() as u64,
        manual_objects: manual.len() as u64,
        manual_stitches: manual
            .iter()
            .flat_map(|o| &o.recognition.records)
            .map(penetrations)
            .sum(),
        mean_confidence: mean,
    }
}

// The document, in the order of the keys of esempio.nsd.

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Document<'a> {
    version: u32,
    name: String,
    threads: Vec<Thread>,
    fabric: &'static str,
    hoop: Hoop,
    machine: &'a Machine,
    options: Options,
    #[serde(skip_serializing_if = "Option::is_none")]
    group_names: Option<Map<String, Value>>,
    objects: Vec<NsdObject<'a>>,
    nova: Nova<'a>,
}

#[derive(Serialize)]
struct Thread {
    id: String,
    name: String,
    color: String,
    weight: u32,
}

#[derive(Serialize)]
struct Hoop {
    name: String,
    width: f64,
    height: f64,
    shape: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Options {
    origin: [f64; 2],
    thread_weight: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NsdObject<'a> {
    id: &'a str,
    thread: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    group: Option<String>,
    paths: Vec<SubPath>,
    stitch: &'a Map<String, Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    routed: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    start: Option<[f64; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    end: Option<[f64; 2]>,
    ties: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    lock: Option<&'a Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    force_lock: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    trim_after: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    link: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    nova: Option<&'a Value>,
    #[serde(rename = "io.github.effepol.recognition")]
    recognition: &'a ObjectRecognition,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Nova<'a> {
    schema_version: u32,
    app: App,
    ext: Ext<'a>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    split_groups: Vec<Value>,
}

#[derive(Serialize)]
struct App {
    name: &'static str,
    version: &'static str,
}

#[derive(Serialize)]
struct Ext<'a> {
    #[serde(rename = "io.github.effepol.recognition")]
    recognition: Provenance<'a>,
}

#[derive(Serialize)]
struct Provenance<'a> {
    version: u32,
    engine: Engine,
    mode: &'static str,
    source: &'a Source,
    config: Value,
    hoop: ProvenanceHoop,
    transform: Transform,
    summary: Summary,
    warnings: Vec<Warning>,
}

#[derive(Serialize)]
struct ProvenanceHoop {
    content: Size,
    margin: f64,
    size: f64,
}

#[derive(Serialize)]
struct Size {
    width: f64,
    height: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Transform {
    unit: f64,
    flip_y: bool,
    offset: [f64; 2],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    records: u64,
    stitches: u64,
    objects: u64,
    manual_objects: u64,
    manual_stitches: u64,
    mean_confidence: f64,
}

#[cfg(test)]
mod tests {
    use super::{hoop_name, hoop_side, shift, snap};
    use nsd_rec_model::WriteConfig;

    /// The examples of §3.7.
    #[test]
    fn hoops() {
        let w = WriteConfig::default();
        assert_eq!(hoop_side(92.0, 60.0, &w), 150.0);
        assert_eq!(hoop_side(30.0, 30.0, &w), 50.0);
        assert_eq!(hoop_side(31.0, 10.0, &w), 100.0);
        assert_eq!(hoop_side(120.0, 40.0, &w), 150.0);
        assert_eq!(hoop_side(480.1, 10.0, &w), 550.0);
        assert_eq!(hoop_side(0.0, 0.0, &w), 50.0);
        assert_eq!(hoop_name(150.0), "Telaio 15 × 15 cm");
        assert_eq!(hoop_name(125.0), "Telaio 12,5 × 12,5 cm");
    }

    #[test]
    fn offsets() {
        // esempio.dst: 0–30 × 0–3 in a 50 mm hoop.
        assert_eq!(snap(25.0, 0.0, 30.0, 0.1), 10.0);
        assert_eq!(snap(25.0, 0.0, 3.0, 0.1), 23.5);
        // Half a tenth: rounded away from zero, at most 0.05 mm off centre.
        assert_eq!(snap(25.0, 0.0, 0.1, 0.1), 25.0);
        assert_eq!(snap(25.0, -0.3, 0.0, 0.1), 25.2);
        assert_eq!(snap(25.0, 0.0, 3.0, 0.0), 23.5);
        assert_eq!(shift(-12.1, 23.5), 11.4);
        assert_eq!(shift(0.1, 0.2), 0.3);
    }
}
