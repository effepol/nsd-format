//! Parameters of the recognition engine: step 5 of the chain
//! (spec/recognition/CONTRATTO.md §2.5–2.7 and §3.6).
//!
//! M2 writes one `manual` object per shape (one per run):
//!
//! - `ties: "none"`: the ties are among the nodes;
//! - `thread`: the colour block of the run;
//! - `trimAfter: true` when a trim follows the run, `link: "jump"` when 1–2
//!   jumps follow it, nothing before a colour change or the end;
//! - `machine`: `ties: true`, `lockStart`/`lockEnd` `halfStitch` (provisional);
//! - recognition data: confidence 0, `unknown` → `manual`, the records of the
//!   run, the approximation `m2.manualOnly`, and `sequins.notInNsd` when the
//!   run launches sequins (§1.5, D3 → a).

use std::collections::BTreeMap;

use nsd_rec_model::{
    engine, Approximation, Classified, Command, Machine, Node, Object, ObjectRecognition, Objects,
    ParamsConfig, Range, RunEnd, Shapes, Stitches, SubPath, FORMAT_VERSION, OBJECTS_FORMAT,
};
use nsd_rec_segment::{block_of, run_end_of};
use serde_json::{Map, Value};

/// Code of the approximation of M2 (CONTRATTO.md §2.7).
pub const MANUAL_ONLY: &str = "m2.manualOnly";
/// Its text.
pub const MANUAL_ONLY_DETAIL: &str = "Tappa tecnica: nessun riconoscimento";
/// Code of the sequins kept only in the provenance (§1.5, D3 → a).
pub const SEQUINS: &str = "sequins.notInNsd";

/// Provisional lock style of `machine` until M3 measures the ties.
pub const PROVISIONAL_LOCK: &str = "halfStitch";

/// One object per shape of `sh`, in the same order.
pub fn params(st: &Stitches, cl: &Classified, sh: &Shapes, cfg: &ParamsConfig) -> Objects {
    let layers: BTreeMap<&str, Range> = cl
        .layers
        .iter()
        .map(|l| (l.id.as_str(), l.records))
        .collect();
    let mut objects = Vec::new();
    for shape in &sh.shapes {
        let ranges: Vec<Range> = shape
            .cover
            .iter()
            .chain(&shape.absorbed)
            .filter_map(|id| layers.get(id.as_str()).copied())
            .collect();
        let Some(first) = ranges.iter().map(|r| r.0).min() else {
            continue;
        };
        let last = ranges.iter().map(|r| r.1).max().unwrap_or(first);
        let records = Range(first, last);
        let thread = block_of(st, first).map_or(1, |b| b as u32 + 1);
        let (end, _) = run_end_of(st, last).unwrap_or((RunEnd::End, None));
        let nodes = st.records[first..=last]
            .iter()
            .filter(|r| r.command.is_penetration())
            .map(|r| Node::at([r.x, r.y]))
            .collect();
        let mut approximations = vec![Approximation::new(MANUAL_ONLY, MANUAL_ONLY_DETAIL)];
        let sequins = st.records[first..=last]
            .iter()
            .filter(|r| r.command == Command::SequinEject)
            .count();
        if sequins > 0 {
            approximations.push(Approximation::new(
                SEQUINS,
                &format!(
                    "{sequins} lanci di paillettes: l'NSD non ha paillettes, \
                     nel manual sono punti normali"
                ),
            ));
        }
        let mut stitch = Map::new();
        stitch.insert("type".to_owned(), Value::from("manual"));
        objects.push(Object {
            id: format!("o{}", objects.len() + 1),
            shape: shape.id.clone(),
            thread,
            group: None,
            paths: vec![SubPath {
                closed: false,
                nodes,
                extra: Map::new(),
            }],
            stitch,
            ties: "none".to_owned(),
            lock: None,
            force_lock: None,
            trim_after: (end == RunEnd::Trim).then_some(true),
            link: (end == RunEnd::Jump).then(|| "jump".to_owned()),
            nova: None,
            recognition: ObjectRecognition {
                confidence: 0.0,
                recognized: "unknown".to_owned(),
                equivalent: "manual".to_owned(),
                records: vec![records],
                absorbed: None,
                approximations,
                deviation: None,
                alternatives: None,
                extra: Map::new(),
            },
            extra: Map::new(),
        });
    }
    Objects {
        format: OBJECTS_FORMAT.to_owned(),
        version: FORMAT_VERSION,
        source: sh.source.clone(),
        engine: engine(),
        config: Some(serde_json::to_value(cfg).expect("ParamsConfig is JSON")),
        warnings: Vec::new(),
        machine: Machine {
            ties: true,
            lock_start: PROVISIONAL_LOCK.to_owned(),
            lock_end: PROVISIONAL_LOCK.to_owned(),
            lock_length: None,
            lock_scale: None,
            extra: Map::new(),
        },
        objects,
        extra: Map::new(),
    }
}
