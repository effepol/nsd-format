//! Parameters of the recognition engine: step 5 of the chain
//! (spec/recognition/CONTRATTO.md §2.5–2.7 and §3.6).
//!
//! One object per shape, in sewing order:
//!
//! - **running** (`RunningParams` **[D]**): `length` = median stitch,
//!   `repeats`, `beanRepeats`;
//! - **satin** (`SatinParams` **[D]**): `spacing` on the longer rail,
//!   `maxStitchLength`/`splitStaggers` for a split satin, the underlay
//!   switches always written, the underlay values from the absorbed layers,
//!   `pullComp`/`pullCompPct` 0 and their names in `nova.edited` (D1 → a);
//! - **manual**: every penetration, ties among the nodes (`ties: "none"`);
//! - commands: `trimAfter` / `link: "jump"` from what follows the run on its
//!   last object, `link: "join"` on the others; one group per run with more
//!   than one object;
//! - ties: `machine.lockStart`/`lockEnd` = the most frequent style, an
//!   object's own `lock` only where it differs; `forceLock` for a tie inside
//!   a run;
//! - `machine.maxStitch` when the file has stitches longer than
//!   `params.maxStitch.above` (12.1 mm): the longest, rounded up to
//!   `params.maxStitch.step`, at most `params.maxStitch.cap` (§1.3);
//! - the loss report (§2.7).

mod corners;
pub mod groups;
pub mod order;
pub mod report;
pub mod sides;
mod special;
mod thread;
use thread::Verdict;
mod variety;

use std::collections::BTreeMap;

use nsd_rec_model::{
    engine, Absorbed, Approximation, CheckConfig, Classified, ClassifiedLayer, Command, Geometry,
    LayerClass, Line, Machine, Node, Object, ObjectRecognition, Objects, ParamsConfig, Point,
    Range, RunEnd, Shape, ShapeKind, Shapes, Stitches, SubPath, TieAt, FORMAT_VERSION,
    OBJECTS_FORMAT,
};
use nsd_rec_segment::{block_of, run_end_of};
use nsd_rec_shape::geom::{self, Rails};
use serde_json::{json, Map, Value};

/// Code of the sequins kept only in the provenance (§1.5, D3 → a).
pub const SEQUINS: &str = "sequins.notInNsd";
/// A fill left as `manual` by the configuration (`params.fills`).
pub const FILL_NOT_YET: &str = "fill.notYet";
/// A fill written as the simplest tatami, whatever its method.
pub const FILL_PLAIN: &str = "fill.plainTatami";
/// A `manual` because no translation was good enough (the report says why).
pub const MANUAL_UNRECOGNIZED: &str = "manual.unrecognized";
/// The thread of the parameters is not that of the original (M5).
pub const THREAD: &str = "threadMismatch";
/// Too wide or too loose for a satin: the points stay as they are (M5).
pub const SATIN_LIMITS: &str = "satin.overLimits";
/// The lock style written in `machine` when the design has no tie at all.
pub const DEFAULT_LOCK: &str = "halfStitch";

/// `params`, typed.
#[derive(Debug, Clone, Copy)]
struct Cfg {
    length_step: f64,
    max_stitch_above: f64,
    max_stitch_step: f64,
    max_stitch_cap: f64,
    accept: f64,
    /// Spacing and width no satin may pass, mm (`classify.satin`).
    satin_limits: [f64; 2],
    /// How far the thread of the parameters may be from the sewn one
    /// (`thread::check`): from the first ratio on a doubt, from the second a
    /// `manual`; differences under `thread_slack` mm say nothing.
    thread_doubt: f64,
    thread_manual: f64,
    thread_slack: f64,
    /// Fills as a plain tatami; otherwise a `manual`.
    plain_fills: bool,
    /// Row spacing and stitch length a plain tatami may have, mm.
    fill_rows: [f64; 2],
    fill_stitch: [f64; 2],
    /// Above this the text of the plain tatami says the error, degrees.
    direction_error: f64,
    /// How much of a travel under the stitches may be seen, mm.
    link_shown: f64,
    /// How far from the edge of a satin a thread is hidden, mm.
    link_margin: f64,
    /// A satin sewn wider apart than this (mm) whose edges go in and out by
    /// more than this share takes its spacing from the number of its rows.
    sparse: f64,
    jagged: f64,
    same_road: Option<f64>,
    link_same_road: f64,
    /// An end farther out of a satin is on the thread that leaves it.
    end_outside: f64,
    /// The same for the thread that comes to it.
    start_outside: f64,
    /// A cut where the way of the original was hidden and is no join.
    trim_hidden: bool,
    /// How sharp the first pass of a satin must be (`sides::first_pass`).
    first_pass: [f64; 2],
    /// Ways that are not one straight stitch become running objects; off
    /// (Signor Poletti, 22/12): only straight hidden joins, otherwise a cut.
    travel: bool,
    /// Ends, joins and cuts as in the original (`params.route` `"original"`)
    /// instead of the fewest cuts.
    as_original: bool,
    /// Ends where the needle was (`params.ends` `"needle"`), not in the
    /// middle of the caps.
    needle_ends: bool,
    /// The same, on the rail that gives the slant (`"slant"`).
    slant_ends: bool,
    /// A corner this far from every stitch was rebuilt, mm.
    corner_rebuilt: f64,
    /// A split row cut this far from even pieces is a variety, mm.
    split_beside: f64,
    /// Penetrations of two rows this close along the row are in line (mm);
    /// a fill repeats its pattern when this share of them is in line.
    fill_lattice: f64,
    fill_repeat: f64,
    /// A penetration is on the lattice of a variety this near (mm), and the
    /// variety is there when this share of rows and stitches is on it.
    variety_near: f64,
    variety_share: f64,
    /// A travel this close to the outline runs along it, mm.
    fill_edge: f64,
    /// Underlay stitches this close to the outline, along it, are its edge
    /// run (mm); the run is there when it is this share of the outline.
    under_edge: f64,
    under_edge_share: f64,
    /// A second pass at right angles with this share of the rows of the
    /// first: the two cross.
    under_cross: f64,
    /// A running path that fills its shape going round (M4, step 5): rays
    /// from its middle cross it at least this many times, and this share of
    /// the gaps is within a third of the median.
    ring_crossings: f64,
    ring_regular: f64,
    /// Appliqué (M4, step 7): a placement line this long at least (mm); the
    /// cover within this many objects after it; a point this far outside the
    /// band of the cover is still in it (mm), and this share in it.
    applique_min: f64,
    applique_reach: usize,
    applique_band: f64,
    applique_share: f64,
    /// Foam: a cap this wide at most (mm), on a satin this dense (spacing at
    /// most, mm); the satin's spacing is multiplied by the factor.
    foam_cap: f64,
    foam_spacing: f64,
    foam_density: f64,
}

impl Cfg {
    fn new(cfg: &ParamsConfig, check: &CheckConfig, accept: f64, limits: [f64; 2]) -> Cfg {
        let defaults: Value =
            serde_json::from_str(nsd_rec_model::DEFAULT_CONFIG_JSON).expect("default config");
        let get = |path: &[&str]| -> f64 {
            let mut v = serde_json::to_value(cfg).expect("ParamsConfig is JSON");
            let mut d = defaults["params"].clone();
            for k in path {
                v = v.get(k).cloned().unwrap_or(Value::Null);
                d = d.get(k).cloned().unwrap_or(Value::Null);
            }
            v.as_f64().or(d.as_f64()).unwrap_or(0.0)
        };
        let pair = |k: &str| -> [f64; 2] {
            let own = cfg.extra.get(k).cloned();
            let own = own.and_then(|v| serde_json::from_value(v).ok());
            own.or_else(|| serde_json::from_value(defaults["params"][k].clone()).ok())
                .expect("two numbers")
        };
        let word = |k: &str| cfg.extra.get(k).and_then(Value::as_str).unwrap_or("");
        Cfg {
            fill_rows: pair("fillRowSpacing"),
            fill_stitch: pair("fillStitchLength"),
            direction_error: check.direction_error,
            link_shown: get(&["linkShown"]),
            link_margin: get(&["linkMargin"]),
            sparse: get(&["satinSparse"]),
            jagged: get(&["satinJagged"]),
            same_road: (cfg.extra.get("linkInSight") != Some(&Value::Bool(false)))
                .then(|| get(&["linkSameRoad"])),
            link_same_road: get(&["linkSameRoad"]),
            end_outside: get(&["endOutside"]),
            first_pass: [get(&["firstPassNear"]), get(&["firstPassOpen"])],
            start_outside: get(&["startOutside"]),
            trim_hidden: (cfg.extra.get("trimHidden")).or(defaults["params"].get("trimHidden"))
                == Some(&Value::Bool(true)),
            travel: cfg
                .extra
                .get("travelObjects")
                .and_then(Value::as_bool)
                .unwrap_or_else(|| {
                    defaults["params"]["travelObjects"]
                        .as_bool()
                        .unwrap_or(false)
                }),
            as_original: word("route") != "fewerTrims",
            slant_ends: word("ends") == "slant",
            needle_ends: word("ends") != "middle",
            corner_rebuilt: get(&["cornerRebuilt"]),
            split_beside: get(&["splitBeside"]),
            fill_lattice: get(&["fillLattice"]),
            fill_repeat: get(&["fillRepeat"]),
            variety_near: get(&["varietyNear"]),
            variety_share: get(&["varietyShare"]),
            fill_edge: get(&["fillEdge"]),
            under_edge: get(&["fillUnderlayEdge"]),
            under_edge_share: get(&["fillUnderlayEdgeShare"]),
            under_cross: get(&["fillUnderlayCross"]),
            ring_crossings: get(&["ringCrossings"]),
            ring_regular: get(&["ringRegular"]),
            applique_min: get(&["appliqueMin"]),
            applique_reach: get(&["appliqueReach"]) as usize,
            applique_band: get(&["appliqueBand"]),
            applique_share: get(&["appliqueShare"]),
            foam_cap: get(&["foamCap"]),
            foam_spacing: get(&["foamSpacing"]),
            foam_density: get(&["foamDensity"]),
            length_step: get(&["lengthStep"]),
            max_stitch_above: get(&["maxStitch", "above"]),
            max_stitch_step: get(&["maxStitch", "step"]),
            max_stitch_cap: get(&["maxStitch", "cap"]),
            accept,
            satin_limits: limits,
            thread_doubt: get(&["threadDoubt"]),
            thread_manual: get(&["threadManual"]),
            thread_slack: get(&["threadSlack"]),
            plain_fills: cfg.extra.get("fills").and_then(Value::as_str) != Some("manual"),
        }
    }

    fn len(&self, x: f64) -> f64 {
        step(x, self.length_step)
    }
}

/// `x` rounded to a multiple of `s`, written without float noise.
fn step(x: f64, s: f64) -> f64 {
    if s <= 0.0 {
        return x;
    }
    let v = (x / s).round() * s;
    (v * 1e6).round() / 1e6
}

fn penetrations(st: &Stitches, r: Range) -> Vec<Point> {
    st.records[r.0..=r.1]
        .iter()
        .filter(|x| x.command.is_penetration())
        .map(|x| [x.x, x.y])
        .collect()
}

/// Sorted ranges, contiguous ones joined.
fn join_ranges(mut v: Vec<Range>) -> Vec<Range> {
    v.sort();
    let mut out: Vec<Range> = Vec::new();
    for r in v {
        match out.last_mut() {
            Some(l) if r.0 <= l.1 + 1 => l.1 = l.1.max(r.1),
            _ => out.push(r),
        }
    }
    out
}

/// What a tie became: its style. The size, the turn and the place are the
/// reference engine's, as for an underlay (Signor Poletti, 23/12).
#[derive(Debug, Clone)]
struct FoundTie {
    style: String,
}

/// A tie of an object: where, inside the run, what.
type Tie = (TieAt, bool, FoundTie);

fn found_tie(l: &ClassifiedLayer) -> Option<Tie> {
    let t = l.tie.as_ref()?;
    Some((
        t.at,
        t.mid_run.unwrap_or(false),
        FoundTie {
            style: t.style.clone(),
        },
    ))
}

/// One object per shape of `sh`, in the same order.
pub fn params(
    st: &Stitches,
    cl: &Classified,
    sh: &Shapes,
    cfg: &ParamsConfig,
    check: &CheckConfig,
) -> Objects {
    let accept = cl
        .config
        .as_ref()
        .and_then(|c| c.get("accept"))
        .and_then(Value::as_f64)
        .unwrap_or(0.6);
    // The limits of step 3 are for the layers it scores: the columns cut from a
    // region never met them (M5).
    let limits = [("maxSpacing", 1.1), ("maxWidth", 15.0)].map(|(k, d)| {
        let own = (cl.config.as_ref()).and_then(|c| c.get("satin")?.get(k)?.as_f64());
        own.unwrap_or(d)
    });
    let c = Cfg::new(cfg, check, accept, limits);
    let layers: BTreeMap<&str, &ClassifiedLayer> =
        cl.layers.iter().map(|l| (l.id.as_str(), l)).collect();
    let run_layers: BTreeMap<&str, Vec<&ClassifiedLayer>> = {
        let mut m: BTreeMap<&str, Vec<&ClassifiedLayer>> = BTreeMap::new();
        for l in &cl.layers {
            m.entry(l.run.as_str()).or_default().push(l);
        }
        m
    };
    let per_run: BTreeMap<&str, usize> = {
        let mut m = BTreeMap::new();
        for s in &sh.shapes {
            *m.entry(s.run.as_str()).or_insert(0) += 1;
        }
        m
    };

    let shared = report::shared_underlay(&layers, &sh.shapes, |l| penetrations(st, l.records));

    // First pass: every object with its ties.
    let mut built: Vec<(Object, Vec<Tie>)> = Vec::new();
    let mut shapes = sh.shapes.clone();
    for (k, shape) in sh.shapes.iter().enumerate() {
        let cover = shape
            .cover
            .iter()
            .filter_map(|id| layers.get(id.as_str()).copied())
            .collect::<Vec<_>>();
        let absorbed = shape
            .absorbed
            .iter()
            .filter_map(|id| layers.get(id.as_str()).copied())
            .collect::<Vec<_>>();
        let Some(main) = cover.first().copied() else {
            continue;
        };
        let run = run_layers
            .get(shape.run.as_str())
            .cloned()
            .unwrap_or_default();
        let last_of_run = sh.shapes.get(k + 1).is_none_or(|n| n.run != shape.run);
        let make = |shape: &Shape, absorbed: &[&ClassifiedLayer]| {
            object(
                st,
                &c,
                shape,
                main,
                absorbed,
                &run,
                last_of_run,
                per_run[shape.run.as_str()] > 1,
                shared[k],
                built.len(),
            )
        };
        let mut made = make(shape, &absorbed);
        let (note, ratio) = match thread::check(st, &c, &made.0, &own_records(shape, &cover)) {
            Verdict::Good(ratio) => (None, ratio),
            Verdict::Doubt(text, ratio) => (Some((THREAD, text)), ratio),
            Verdict::Manual(code, text, ratio) => {
                let was = made.0.recognition.recognized;
                // Every record of it: nothing is a parameter any more.
                shapes[k] = as_sewn(st, shape, &cover, &absorbed);
                made = make(&shapes[k], &[]);
                made.0.recognition.recognized = was;
                (Some((code, text)), ratio)
            }
        };
        let known = &mut made.0.recognition;
        known.confidence = thread::confidence(&c, known.confidence, ratio);
        if let Some((code, text)) = note {
            let old = |a: &Approximation| a.code == MANUAL_UNRECOGNIZED;
            known.approximations.retain(|a| !old(a));
            known.approximations.push(Approximation::new(code, &text));
        }
        built.push(made);
    }
    // From here on the shapes as they were written.
    let sh = &Shapes {
        shapes,
        ..sh.clone()
    };

    // Machine: the most frequent style at the start and at the end.
    let most = |at: TieAt| -> Option<String> {
        let mut count: BTreeMap<&str, usize> = BTreeMap::new();
        for (_, ties) in &built {
            for (a, mid, t) in ties {
                if *a == at && !mid {
                    *count.entry(t.style.as_str()).or_insert(0) += 1;
                }
            }
        }
        count
            .iter()
            .max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0)))
            .map(|(s, _)| (*s).to_owned())
    };
    let lock_start = most(TieAt::Start).unwrap_or_else(|| DEFAULT_LOCK.to_owned());
    let lock_end = most(TieAt::End).unwrap_or_else(|| lock_start.clone());

    // Second pass: an object's own lock where its style differs.
    let mut objects = Vec::new();
    for (mut o, ties) in built {
        let mut lock = Map::new();
        for (at, _mid, t) in &ties {
            let (machine_style, key) = match at {
                TieAt::Start => (&lock_start, "start"),
                TieAt::End => (&lock_end, "end"),
            };
            if &t.style != machine_style {
                lock.insert(key.to_owned(), Value::from(t.style.clone()));
            }
        }
        if !lock.is_empty() && o.stitch.get("type") != Some(&Value::from("manual")) {
            o.lock = Some(Value::Object(lock));
        }
        objects.push(o);
    }

    let mut items: Vec<order::Item> = (sh.shapes.iter()).map(|s| item(st, &layers, s)).collect();
    // What every object covers, to know what was sewn between two of them.
    let mut sewn = vec![false; st.records.len()];
    for s in &sh.shapes {
        let cover: Vec<&ClassifiedLayer> = (s.cover.iter())
            .filter_map(|id| layers.get(id.as_str()).copied())
            .collect();
        for r in own_records(s, &cover) {
            sewn[r.0..=r.1].fill(true);
        }
    }
    for (i, s) in items.iter_mut().skip(1).zip(sh.shapes.windows(2)) {
        i.before = thread_between(st, &layers, &sewn, &s[0], &s[1]);
    }
    for (k, (i, s)) in items.iter_mut().zip(&sh.shapes).enumerate() {
        i.exit = exit(st, s, sh.shapes.get(k + 1));
    }
    if items.len() == objects.len() {
        // From cover to cover, where nothing was sewn in between: also when
        // the underlay of the second came before the first.
        for k in 1..items.len() {
            if let (Some(Range(_, z)), Some(Range(y, _))) = (items[k - 1].sewn, items[k].sewn) {
                if z < y && !sewn[z + 1..y].contains(&true) {
                    items[k].straight_on = nsd_rec_shape::moving(&penetrations(st, Range(z, y)));
                }
            }
        }
        if c.needle_ends {
            for i in &mut items {
                i.at_the_needle();
                i.slant = c.slant_ends;
            }
        }
        for (o, i) in objects.iter_mut().zip(&items) {
            let start = i
                .needle
                .map(|[a, b]| [i.reached[0].unwrap_or(a), b])
                .filter(|_| i.satin && o.stitch["type"] == "satin");
            let first = start.and_then(|[a, _]| sides::first_pass(o, &i.cloth, a, c.first_pass));
            if let Some(first) = first {
                o.recognition.extra.insert("firstPass".into(), first.into());
            }
        }
        let shown = [c.link_shown, c.link_margin];
        objects = if c.as_original {
            order::as_original(
                objects,
                &items,
                shown,
                c.link_same_road,
                [c.start_outside, c.end_outside],
                c.trim_hidden,
            )
        } else {
            order::order(objects, &items, shown, c.same_road, c.travel)
        };
    }

    // Appliqué and foam (M4, step 7), then the ids again in order.
    variety::varieties(st, &mut objects, &c);
    special::applique(st, &mut objects, &c);
    special::foam(st, &mut objects, &c);
    for o in objects.iter_mut().filter(|o| o.stitch["type"] != "satin") {
        o.recognition.extra.remove("firstPass");
    }
    for (n, o) in objects.iter_mut().enumerate() {
        o.id = format!("o{}", n + 1);
    }

    // machine.maxStitch (§1.3, rule of M3).
    let mut extra = Map::new();
    if let Some(m) = max_stitch(st, &c) {
        extra.insert("maxStitch".to_owned(), Value::from(m));
    }
    Objects {
        format: OBJECTS_FORMAT.to_owned(),
        version: FORMAT_VERSION,
        source: sh.source.clone(),
        engine: engine(),
        config: Some(serde_json::to_value(cfg).expect("ParamsConfig is JSON")),
        warnings: report::service_size(&objects).into_iter().collect(),
        machine: Machine {
            ties: true,
            lock_start,
            lock_end,
            extra,
        },
        objects,
        split_groups: Vec::new(),
        extra: Map::new(),
    }
}

/// `shape` stitch by stitch, when no type gives it back: with what it had
/// absorbed, in the order it was sewn.
fn as_sewn(
    st: &Stitches,
    shape: &Shape,
    cover: &[&ClassifiedLayer],
    absorbed: &[&ClassifiedLayer],
) -> Shape {
    let mut own = own_records(shape, cover);
    own.extend(absorbed.iter().map(|l| l.records));
    own.sort_by_key(|r| r.0);
    let points: Vec<Point> = own.iter().flat_map(|r| penetrations(st, *r)).collect();
    Shape {
        kind: ShapeKind::Manual,
        ways: (points.first().zip(points.last())).map(|(a, b)| vec![[*a, *b]]),
        geometry: Geometry::Manual { points },
        records: Some(own),
        paths: None,
        tolerance: None,
        deviation: None,
        line: None,
        rows: None,
        absorbed: Vec::new(),
        ..shape.clone()
    }
}

/// The records of a shape that are its own cover.
fn own_records(shape: &Shape, cover: &[&ClassifiedLayer]) -> Vec<Range> {
    match &shape.records {
        Some(r) => r.clone(),
        None => cover.iter().map(|l| l.records).collect(),
    }
}

/// Where the needle of the original begins and ends the shape: a satin at the
/// first and the last hole of its cover, on the rail it was (its underlay
/// begins inside the column, and there the editor would split the cover); a
/// line at its own ends; a fill at its first and last penetration, underlay
/// and ties with it. The links are not the object.
fn needle(
    st: &Stitches,
    layers: &BTreeMap<&str, &ClassifiedLayer>,
    shape: &Shape,
    own: &[Range],
) -> Option<([Point; 2], Option<Range>)> {
    let (first, last) = match shape.kind {
        ShapeKind::Running => return Some((*shape.ways.as_deref()?.first()?, None)),
        ShapeKind::Satin => {
            // Not on a scrap sewn before or after.
            let longest = own.iter().map(|r| r.1 - r.0).max()?;
            let mut long: Vec<Range> = own.to_vec();
            long.retain(|r| 2 * (r.1 - r.0) >= longest);
            let first = long.iter().map(|r| r.0).min()?;
            let last = long.iter().map(|r| r.1).max()?;
            // After a tie the first hole of the cover is the last of the tie:
            // the next one is across the column, or halfway in a split satin.
            let tied = (shape.absorbed.iter())
                .filter_map(|id| layers.get(id.as_str()))
                .any(|l| l.class == LayerClass::Tie && l.records.1 + 1 == first);
            (if tied { first - 1 } else { first }, last)
        }
        _ => {
            let with = (shape.absorbed.iter())
                .filter_map(|id| layers.get(id.as_str()))
                .filter(|l| l.class != LayerClass::Link)
                .map(|l| l.records);
            let all: Vec<Range> = own.iter().copied().chain(with).collect();
            (
                all.iter().map(|r| r.0).min()?,
                all.iter().map(|r| r.1).max()?,
            )
        }
    };
    let p = penetrations(st, Range(first, last));
    Some(([*p.first()?, *p.last()?], Some(Range(first, last))))
}

/// The penetrations from the last one of shape `a` to the first one of shape
/// `b`; empty if `a` goes on after `b` began.
fn thread_between(
    st: &Stitches,
    layers: &BTreeMap<&str, &ClassifiedLayer>,
    sewn: &[bool],
    a: &Shape,
    b: &Shape,
) -> Vec<Point> {
    // With their underlay: what is under the next object is no way to it.
    let records = |s: &Shape| {
        let layer = |id: &String| layers.get(id.as_str()).copied();
        let cover: Vec<&ClassifiedLayer> = s.cover.iter().filter_map(layer).collect();
        let under = s.absorbed.iter().filter_map(layer);
        let under = under.filter(|l| l.class == LayerClass::Underlay);
        let mut all = own_records(s, &cover);
        all.extend(under.map(|l| l.records));
        all
    };
    // A part of a drawing is from the first to the last point of its line:
    // the thread that comes to it and leaves it is the way.
    let at = |s: &Shape, last: bool| -> Option<usize> {
        let all = records(s);
        if let (Geometry::Running { polyline, .. }, Some(_)) = (&s.geometry, s.repeats) {
            let end = if last {
                polyline.last()?
            } else {
                polyline.first()?
            };
            let here = |i: &usize| {
                let x = &st.records[*i];
                x.command.is_penetration() && geom::dist([x.x, x.y], *end) < 1e-3
            };
            let mut found = all.iter().flat_map(|r| r.0..=r.1).filter(here);
            let found = if last {
                found.next_back()
            } else {
                found.next()
            };
            if found.is_some() {
                return found;
            }
        }
        if last {
            all.iter().map(|r| r.1).max()
        } else {
            all.iter().map(|r| r.0).min()
        }
    };
    let (mut last, first) = (at(a, true), at(b, false));
    // A satin ends where its cover ends, not on a scrap sewn after the next
    // one (002 o3).
    if let (Some(x), Some(y)) = (last, first) {
        if x > y {
            last = cover_end(a, y).map(|r| r.1).or(last);
        }
    }
    // Something else was sewn in between: the thread did not go from one to
    // the other. (A part of a drawing owns the way that comes to it.)
    if let (Some(x), Some(y), None) = (last, first, b.repeats) {
        if x < y && sewn[x + 1..y].contains(&true) {
            return Vec::new();
        }
    }
    match (last, first) {
        (Some(x), Some(y)) if a.run == b.run && x < y => {
            nsd_rec_shape::moving(&penetrations(st, Range(x, y)))
        }
        _ => Vec::new(),
    }
}

/// How wide the first row of a satin may be against the ones after it.
const ROW: [f64; 2] = [0.75, 1.35];

/// What `order` needs of a shape: its ends, the cloth it covers.
fn item(st: &Stitches, layers: &BTreeMap<&str, &ClassifiedLayer>, shape: &Shape) -> order::Item {
    let cover: Vec<&ClassifiedLayer> = (shape.cover.iter())
        .filter_map(|id| layers.get(id.as_str()).copied())
        .collect();
    let satin = shape.kind == ShapeKind::Satin;
    let mut cloth = Vec::new();
    for r in own_records(shape, &cover) {
        let pts = nsd_rec_shape::moving(&penetrations(st, r));
        // A line hides nothing, and neither do teeth far apart.
        if shape.kind == ShapeKind::Running || teeth_of(shape).is_some() {
            continue;
        }
        if satin {
            // Row by row: the stitches of a split row together.
            let rows = geom::crossings(&pts);
            cloth.extend(rows.iter().map(|c| (pts[c.first], pts[c.last])));
        } else {
            cloth.extend(pts.windows(2).map(|w| (w[0], w[1])));
        }
    }
    let rows = match &shape.geometry {
        Geometry::Running { polyline, closed } => {
            let ring = closed.then(|| polyline[0]);
            let line: Vec<Point> = polyline.iter().copied().chain(ring).collect();
            line.windows(2).map(|w| (w[0], w[1])).collect()
        }
        Geometry::Satin { rails } if teeth_of(shape).is_some() => rails[0]
            .iter()
            .copied()
            .zip(rails[1].iter().copied())
            .collect(),
        _ => cloth.clone(),
    };
    let mut ways = shape.ways.clone().unwrap_or_default();
    if ways.is_empty() {
        if let Geometry::Manual { points } = &shape.geometry {
            if let (Some(a), Some(b)) = (points.first(), points.last()) {
                ways.push([*a, *b]);
            }
        }
    }
    let needle = needle(st, layers, shape, &own_records(shape, &cover));
    order::Item {
        needle: needle.map(|n| n.0),
        sewn: needle.and_then(|n| n.1),
        // The first hole of the first row, where the thread came before it. If
        // one of the stitches before is as wide as one of the next two, it is
        // a row the shape lost, and the needle did begin there.
        row_start: (shape.rows.zip(needle.and_then(|n| n.1)))
            .filter(|(r, n)| satin && n.0 + 1 < r.0 && r.0 <= n.1)
            .and_then(|(r, n)| {
                let p = penetrations(st, n);
                let long = |k: usize| p.get(k + 1).map(|b| geom::dist(p[k], *b));
                let like = |k: usize, next: usize| {
                    let share = long(k).zip(long(next)).map(|(a, b)| a / b);
                    share.is_some_and(|s| (ROW[0]..=ROW[1]).contains(&s))
                };
                let before = p.len() - penetrations(st, Range(r.0 - 1, n.1)).len();
                let lost = (0..before).any(|k| like(k, k + 1) || like(k, k + 2));
                p.get(before).filter(|_| !lost).copied()
            }),
        // The last hole of the last row, where the thread goes on after it.
        row_end: (shape.rows.zip(needle.and_then(|n| n.1)))
            .filter(|(r, n)| satin && n.0 < r.1 && r.1 < n.1)
            .and_then(|(r, n)| penetrations(st, Range(n.0, r.1)).last().copied()),
        reached: match (shape.rows, needle.and_then(|n| n.1)) {
            (Some(r), Some(n)) if satin => {
                let hole = |i: usize| penetrations(st, Range(i, i)).first().copied();
                let first = (r.0 == n.0 && n.0 > 0).then(|| hole(n.0 - 1)).flatten();
                [first, (r.1 == n.1 + 1).then(|| hole(r.1)).flatten()]
            }
            _ => [None; 2],
        },
        straight_on: Vec::new(),
        run: shape.run.clone(),
        satin,
        slant: false,
        ring: ways.iter().any(|w| w[0] == w[1]),
        ways,
        cloth,
        rows,
        before: Vec::new(),
        exit: None,
        outline: match &shape.geometry {
            Geometry::Satin { rails } => {
                (rails[0].iter().chain(rails[1].iter().rev()).copied()).collect()
            }
            _ => Vec::new(),
        },
    }
}

/// Where the cover of a satin ends in the original: the last of its long
/// stretches, at least half as long as the longest (as in its order).
fn exit(st: &Stitches, shape: &Shape, next: Option<&Shape>) -> Option<Point> {
    let before = next.and_then(|n| n.records.as_deref()?.iter().map(|r| r.0).min());
    let end = cover_end(shape, before.unwrap_or(usize::MAX))?;
    penetrations(st, end).last().copied()
}

/// The last long stretch of a satin sewn before the record `before`.
fn cover_end(shape: &Shape, before: usize) -> Option<Range> {
    if shape.kind != ShapeKind::Satin {
        return None;
    }
    let records = shape.records.as_deref()?;
    let long = |r: &&Range| r.1 - r.0;
    let longest = records.iter().map(|r| long(&r)).max()?;
    let long = |r: &&Range| 2 * (r.1 - r.0) >= longest && r.1 < before;
    records.iter().rfind(long).copied()
}

/// The longest stitch of the file (mm), between consecutive penetrations
/// joined by a `stitch` record.
pub fn longest_stitch(st: &Stitches) -> f64 {
    let mut prev: Option<Point> = None;
    let mut max: f64 = 0.0;
    for r in &st.records {
        match r.command {
            Command::Stitch => {
                let p = [r.x, r.y];
                if let Some(q) = prev {
                    max = max.max(geom::dist(p, q));
                }
                prev = Some(p);
            }
            Command::SequinEject => prev = Some([r.x, r.y]),
            _ => prev = None,
        }
    }
    max
}

/// `machine.maxStitch`: only when a stitch is longer than `above`.
fn max_stitch(st: &Stitches, c: &Cfg) -> Option<f64> {
    let longest = longest_stitch(st);
    if longest <= c.max_stitch_above + 1e-9 {
        return None;
    }
    let s = c.max_stitch_step.max(1e-9);
    // Rounded up on the 0.1 grid; the float of the distance may be a hair
    // above a value that is on the grid.
    let up = (libm::ceil(longest / s - 1e-6) * s * 1e6).round() / 1e6;
    Some(up.min(c.max_stitch_cap))
}

fn subpath(nodes: &[Point], closed: bool) -> SubPath {
    SubPath {
        closed,
        nodes: nodes.iter().map(|p| Node::at(*p)).collect(),
        extra: Map::new(),
    }
}

fn absorbed_as(l: &ClassifiedLayer) -> String {
    match l.class {
        LayerClass::Tie => {
            let t = l.tie.as_ref();
            let at = if t.map(|t| t.at) == Some(TieAt::End) {
                "end"
            } else {
                "start"
            };
            format!("lock.{at}={}", t.map_or("halfStitch", |t| t.style.as_str()))
        }
        LayerClass::Underlay => {
            let kind = l
                .underlay
                .as_ref()
                .and_then(|u| u.get("kind"))
                .and_then(Value::as_str)
                .unwrap_or("other");
            match kind {
                "centerWalk" => "stitch.centerWalk",
                "contour" => "stitch.contourUnderlay",
                "fillRows" => "stitch.underlay",
                _ => "stitch.zigzagUnderlay",
            }
            .to_owned()
        }
        _ => "link=join".to_owned(),
    }
}

/// Builds one object and the ties it absorbed.
#[allow(clippy::too_many_arguments)]
fn object(
    st: &Stitches,
    c: &Cfg,
    shape: &Shape,
    cover: &ClassifiedLayer,
    absorbed: &[&ClassifiedLayer],
    run: &[&ClassifiedLayer],
    last_of_run: bool,
    grouped: bool,
    shared: usize,
    index: usize,
) -> (Object, Vec<Tie>) {
    let own = own_records(shape, &[cover]);
    let mut records = own.clone();
    records.extend(absorbed.iter().map(|l| l.records));
    let records = join_ranges(records);
    let first = records[0].0;
    let last = records[records.len() - 1].1;
    let thread = block_of(st, first).map_or(1, |b| b as u32 + 1);
    let mut approximations: Vec<Approximation> = Vec::new();
    let mut stitch = Map::new();
    let mut nova = None;
    let equivalent;
    let mut recognized = nsd_rec_classify::class_name(cover.class).to_owned();
    let ties: Vec<Tie> = absorbed.iter().filter_map(|l| found_tie(l)).collect();
    for l in absorbed {
        if let Some(a) = l.tie.as_ref().and_then(|t| t.extra.get("approximation")) {
            if let (Some(code), Some(detail)) = (a["code"].as_str(), a["detail"].as_str()) {
                approximations.push(Approximation::new(code, detail));
            }
        }
    }
    let paths: Vec<SubPath>;
    match (&shape.geometry, shape.kind) {
        (Geometry::Running { .. }, ShapeKind::Running)
            if ring_fill(&running_stitches(st, cover), c).is_some() =>
        {
            let (outline, s, method) =
                ring_fill(&running_stitches(st, cover), c).expect("a ring fill");
            stitch = s;
            recognized = format!("fill.{method}");
            equivalent = recognized.clone();
            nova = Some(json!({"edited": ["stitch.pullComp"]}));
            approximations.push(Approximation::new(
                if method == "tatami" {
                    FILL_PLAIN
                } else {
                    "fill.rings"
                },
                &if method == "tatami" {
                    "File rade, tutte nella stessa direzione: tatami con il passo misurato"
                        .to_owned()
                } else {
                    format!(
                        "Filo che riempie la sagoma girando in tondo, tradotto nel riempimento \
                         «{method}»: sagoma, passo tra gli anelli e verso; i punti li rifà il \
                         Designer"
                    )
                },
            ));
            paths = vec![outline];
        }
        (Geometry::Running { polyline, closed }, ShapeKind::Running) => {
            let get = |k: &str| {
                cover
                    .running
                    .as_ref()
                    .and_then(|r| r.get(k))
                    .and_then(Value::as_u64)
                    .unwrap_or(0)
            };
            let repeats = shape.repeats.unwrap_or_else(|| get("repeats").max(1));
            let bean = get("beanRepeats");
            let path = running_stitches(st, cover);
            let lens: Vec<f64> = path
                .windows(2)
                .map(|w| geom::dist(w[0], w[1]))
                .filter(|d| *d > 1e-9)
                .collect();
            let length = geom::median(&lens).unwrap_or(2.5);
            stitch.insert("type".into(), "running".into());
            stitch.insert("length".into(), c.len(length).into());
            stitch.insert("repeats".into(), repeats.into());
            stitch.insert("beanRepeats".into(), bean.into());
            if bean > 0 {
                recognized = "running.triple".to_owned();
            } else if repeats > 1 {
                recognized = "running.repeated".to_owned();
            }
            equivalent = "running".to_owned();
            paths = (shape.paths.clone()).unwrap_or_else(|| vec![subpath(polyline, *closed)]);
        }
        (_, ShapeKind::Satin) if teeth_of(shape).is_some() => {
            let (l, method) = teeth_of(shape).expect("a line of teeth");
            stitch = teeth_stitch(c, l, method);
            equivalent = format!("satin.{method}");
            recognized.clone_from(&equivalent);
            nova = Some(json!({"edited": ["stitch.pullComp", "stitch.pullCompPct"]}));
            approximations.push(constant_width(l));
            paths = vec![l.path.clone()];
        }
        (Geometry::Satin { rails }, ShapeKind::Satin) => {
            let (s, e, approx) = satin_stitch(st, c, cover, absorbed, &own, rails, run);
            stitch = s;
            equivalent = e;
            approximations.extend(approx);
            if cover
                .satin
                .as_ref()
                .and_then(|x| x.get("split"))
                .and_then(Value::as_bool)
                .unwrap_or(false)
            {
                recognized = "satin.split".to_owned();
            }
            nova = Some(json!({"edited": ["stitch.pullComp", "stitch.pullCompPct"]}));
            if let Some(l) = &shape.line {
                // One line with its width: no second rail.
                stitch.insert("width".into(), c.len(l.width).into());
                stitch.remove("secondRail");
                approximations.push(constant_width(l));
            }
            paths = match (&shape.line, &shape.paths) {
                (Some(l), _) => vec![l.path.clone()],
                (None, Some(p)) if p.len() == 2 => p.clone(),
                _ => rails.iter().map(|r| subpath(r, false)).collect(),
            };
        }
        (Geometry::Fill { .. }, ShapeKind::Fill) if c.plain_fills && shape.paths.is_some() => {
            stitch = fill_stitch(st, c, run, cover, &own);
            let rings = shape.paths.as_deref().unwrap_or(&[]);
            travels(&mut stitch, st, absorbed, &own, rings, c.fill_edge);
            fill_underlay(&mut stitch, st, run, cover, absorbed, &own, rings, c);
            equivalent = if stitch["underlay"] == true {
                "fill.tatami+underlay"
            } else {
                "fill.tatami"
            }
            .to_owned();
            "fill.tatami".clone_into(&mut recognized);
            nova = Some(json!({"edited": ["stitch.pullComp"]}));
            let mut text = "Riempimento tradotto in un tatami: contorno, direzione, passo delle \
                            file, lunghezza e sfalsamento dei punti; nessuna varietà"
                .to_owned();
            let off = turned(st, &own, stitch["angle"].as_f64().unwrap_or(0.0));
            if off > c.direction_error {
                text += &format!(
                    ". Le file dell'originale hanno più direzioni: con un angolo solo l'errore \
                     medio è {off:.0}°"
                );
            }
            approximations.push(Approximation::new(FILL_PLAIN, &text));
            paths = shape.paths.clone().unwrap_or_default();
        }
        (Geometry::Manual { points }, _) => {
            stitch.insert("type".into(), "manual".into());
            equivalent = "manual".to_owned();
            if cover.class == LayerClass::Fill {
                recognized = "fill.tatami".to_owned();
                approximations.push(Approximation::new(
                    FILL_NOT_YET,
                    "Riempimento riconosciuto ma non tradotto, per configurazione \
                     (params.fills): i punti restano in un manual",
                ));
            } else if !cover.candidates.is_empty() {
                let best = cover
                    .candidates
                    .iter()
                    .find(|k| k.class != LayerClass::Unknown)
                    .map_or_else(
                        || "nessun tipo candidato".to_owned(),
                        |k| {
                            format!(
                                "il più vicino, {}, ha confidenza {:.2} e adattamento {:.2}",
                                nsd_rec_classify::class_name(k.class),
                                k.confidence,
                                k.fit.unwrap_or(0.0)
                            )
                        },
                    );
                approximations.push(Approximation::new(
                    MANUAL_UNRECOGNIZED,
                    &format!("Nessuna traduzione riproduce questi punti: {best}"),
                ));
            }
            paths = vec![subpath(points, false)];
        }
        _ => {
            stitch.insert("type".into(), "manual".into());
            equivalent = "manual".to_owned();
            if cover.class == LayerClass::Fill {
                "fill.tatami".clone_into(&mut recognized);
                approximations.push(Approximation::new(
                    FILL_NOT_YET,
                    "Riempimento riconosciuto ma lasciato punto per punto (params.fills = manual)",
                ));
            }
            let pts: Vec<Point> = records.iter().flat_map(|r| penetrations(st, *r)).collect();
            paths = vec![subpath(&pts, false)];
        }
    }
    let is_manual = stitch.get("type") == Some(&Value::from("manual"));
    approximations.extend(report::scraps(shape));
    if !is_manual {
        // What the service was, and what the drawing is beyond the stitches.
        approximations.extend(report::dropped(absorbed));
        let under = [
            "centerWalk",
            "contourUnderlay",
            "zigzagUnderlay",
            "underlay",
        ];
        if shared > 1 && under.iter().any(|k| stitch.get(*k) == Some(&true.into())) {
            approximations.push(report::multi_cover(shared));
        }
        let kept = report::kept(&paths);
        let mut needles: Vec<Point> = own.iter().flat_map(|r| penetrations(st, *r)).collect();
        if let (Some(_), Geometry::Satin { rails }) = (&shape.line, &shape.geometry) {
            // Between the two edges: where its rows cross the middle.
            let rows = geom::crossings(&nsd_rec_shape::moving(&needles));
            let pts = nsd_rec_shape::moving(&needles);
            let middle = |a: Point, b: Point| [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])];
            needles = if teeth_of(shape).is_some() {
                let pairs = rails[0].iter().zip(&rails[1]);
                pairs.map(|(a, b)| middle(*a, *b)).collect()
            } else {
                rows.iter()
                    .map(|c| middle(pts[c.first], pts[c.last]))
                    .collect()
            };
        }
        approximations.extend(report::rebuilt(&kept, &needles, c.corner_rebuilt));
        if stitch.get("type") == Some(&"satin".into()) {
            // Around a corner the stitches of one column turn little by little
            // (a jump would have cut it): normal, or a curve, which has none.
            stitch.insert("cornerStyle".into(), "normal".into());
        }
    }
    // Deviation of the shape over half the tolerance (§2.7).
    if let (Some(d), Some(t)) = (shape.deviation, shape.tolerance) {
        if d.max > t / 2.0 {
            approximations.push(Approximation::new(
                "shape.simplified",
                &format!(
                    "Forma semplificata: scarto massimo {:.3} mm (tolleranza {} mm)",
                    d.max, t
                ),
            ));
        }
    }
    if !is_manual && cover.confidence < c.accept {
        approximations.push(Approximation::new(
            "lowConfidence",
            &format!(
                "Tipo scelto perché riproduce i punti (adattamento {:.2}), con confidenza {:.2}",
                cover.fit.unwrap_or(0.0),
                cover.confidence
            ),
        ));
    }
    let sequins = records
        .iter()
        .flat_map(|r| st.records[r.0..=r.1].iter())
        .filter(|r| r.command == Command::SequinEject)
        .count();
    if sequins > 0 {
        approximations.push(Approximation::new(
            SEQUINS,
            &format!("{sequins} lanci di paillettes: l'NSD non ha paillettes, nell'oggetto sono punti normali"),
        ));
    }
    // Ties of the object.
    let has = |at: TieAt| ties.iter().any(|(a, _, _)| *a == at);
    let ties_field = if is_manual {
        "none"
    } else {
        match (has(TieAt::Start), has(TieAt::End)) {
            (true, true) => "both",
            (true, false) => "start",
            (false, true) => "end",
            _ => "none",
        }
    };
    let force_lock = (!is_manual && ties.iter().any(|(_, mid, _)| *mid)).then_some(true);
    let (end, _) = run_end_of(st, last).unwrap_or((RunEnd::End, None));
    let (trim_after, link) = if last_of_run {
        (
            (end == RunEnd::Trim).then_some(true),
            (end == RunEnd::Jump).then(|| "jump".to_owned()),
        )
    } else {
        (None, Some("join".to_owned()))
    };
    let absorbed_list: Vec<Absorbed> = absorbed
        .iter()
        .map(|l| Absorbed {
            class: l.class,
            records: l.records,
            as_field: absorbed_as(l),
            confidence: Some(l.confidence),
            extra: Map::new(),
        })
        .collect();
    let alternatives = alternatives(c, cover);
    let o = Object {
        id: format!("o{}", index + 1),
        shape: shape.id.clone(),
        thread,
        group: grouped.then(|| shape.run.clone()),
        paths,
        stitch,
        ties: ties_field.to_owned(),
        lock: None,
        force_lock,
        trim_after,
        link,
        routed: (shape.repeats.is_some() && shape.paths.is_some()).then_some(true),
        start: None,
        end: None,
        nova: if is_manual { None } else { nova },
        recognition: ObjectRecognition {
            confidence: cover.confidence,
            recognized,
            equivalent,
            records,
            absorbed: (!absorbed_list.is_empty()).then_some(absorbed_list),
            approximations,
            deviation: None,
            alternatives,
            extra: Map::new(),
        },
        extra: Map::new(),
    };
    (o, ties)
}

fn constant_width(l: &Line) -> Approximation {
    Approximation::new(
        "line.constantWidth",
        &format!(
            "Larghezza costante: scritta come una linea larga {:.2} mm (scarto {:.2} mm)",
            l.width, l.spread
        ),
    )
}

/// A line of teeth and how they are sewn.
fn teeth_of(shape: &Shape) -> Option<(&Line, &str)> {
    let l = shape.line.as_ref()?;
    Some((l, l.method.as_deref()?))
}

/// The satin along a middle line with its method: nothing under it.
fn teeth_stitch(c: &Cfg, l: &Line, method: &str) -> Map<String, Value> {
    let mut s = Map::new();
    s.insert("type".into(), "satin".into());
    s.insert("method".into(), method.into());
    s.insert("width".into(), c.len(l.width).into());
    s.insert("spacing".into(), c.len(l.spacing.unwrap_or(2.0)).into());
    if l.swapped == Some(true) {
        s.insert("swapRails".into(), true.into());
    }
    for k in ["pullComp", "pullCompPct", "pushComp"] {
        s.insert(k.into(), 0.into());
    }
    for k in [
        "centerWalk",
        "contourUnderlay",
        "zigzagUnderlay",
        "underlayAuto",
    ] {
        s.insert(k.into(), false.into());
    }
    s
}

/// The other translations judged possible, under `accept` only (§2.7):
/// their class and confidence; the stitch with the defaults of that type.
fn alternatives(c: &Cfg, cover: &ClassifiedLayer) -> Option<Vec<Value>> {
    if cover.confidence >= c.accept {
        return None;
    }
    let v: Vec<Value> = cover
        .candidates
        .iter()
        .filter(|k| k.class != cover.class)
        .filter(|k| matches!(k.class, LayerClass::Running | LayerClass::Satin))
        .map(|k| {
            json!({
                "stitch": {"type": nsd_rec_classify::class_name(k.class)},
                "confidence": k.confidence,
            })
        })
        .collect();
    (!v.is_empty()).then_some(v)
}

/// The penetrations of a running cover, bean and repeats folded: the stitches
/// whose median is the `length`.
fn running_stitches(st: &Stitches, cover: &ClassifiedLayer) -> Vec<Point> {
    let pts = nsd_rec_shape::moving(&penetrations(st, cover.records));
    let bean = cover
        .running
        .as_ref()
        .and_then(|r| r.get("beanRepeats"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    if bean == 0 {
        return pts;
    }
    // Forward stitches only: a b a b c b c → a b c.
    let step = bean as usize + 1;
    let mut out = vec![pts[0]];
    let mut i = 0;
    while i + step < pts.len() {
        out.push(pts[i + 1]);
        i += step;
    }
    out
}

/// The satin stitch, its equivalent and its approximations.
#[allow(clippy::too_many_arguments)]
fn satin_stitch(
    st: &Stitches,
    c: &Cfg,
    cover: &ClassifiedLayer,
    absorbed: &[&ClassifiedLayer],
    own: &[Range],
    rails: &[Vec<Point>],
    run: &[&ClassifiedLayer],
) -> (Map<String, Value>, String, Vec<Approximation>) {
    let mut s = Map::new();
    let mut approx = Vec::new();
    // The longest piece of the column says the spacing and the split.
    let piece = own.iter().max_by_key(|r| penetrations(st, **r).len());
    let pts = nsd_rec_shape::moving(&penetrations(st, *piece.unwrap_or(&cover.records)));
    let raw = Rails::from_points(&pts);
    // The rails are those of this piece, not of two halves.
    let sewn: usize = own.iter().map(|r| penetrations(st, *r).len()).sum();
    let whole = 10 * pts.len() >= 8 * sewn;
    // Spacing on the longer rail (RD2): median distance between consecutive
    // penetrations.
    let spacing = raw.as_ref().map_or(0.4, |r| {
        // Edges in and out like fur, and the short stitches of a bend: the way
        // between two tips is longer than the column goes on. Evened out, the
        // rail says how much, and which of the two is the longer (the arch of
        // the m of 614).
        // A short one is evened out already by its rails.
        const EVEN: usize = 20;
        let evened = |rail: &[Point]| -> Vec<Point> {
            if rail.len() < EVEN {
                return rail.to_vec();
            }
            (0..rail.len())
                .map(|i| {
                    let w = &rail[i.saturating_sub(4)..(i + 5).min(rail.len())];
                    let n = w.len() as f64;
                    [0, 1].map(|d| w.iter().map(|p| p[d]).sum::<f64>() / n)
                })
                .collect()
        };
        let (ea, eb) = (evened(&r.a), evened(&r.b));
        let (rail, even) = if geom::length(&eb) > geom::length(&ea) {
            (&r.b, eb)
        } else {
            (&r.a, ea)
        };
        let gaps: Vec<f64> = rail
            .windows(2)
            .map(|w| geom::dist(w[0], w[1]))
            .filter(|d| *d > 1e-9)
            .collect();
        let drawn = rails.iter().map(|r| geom::length(r));
        let along = drawn.fold(0.0, f64::max);
        let along = if !whole {
            // The rails go on past this piece: its own length, evened out.
            geom::length(&even)
        } else if rail.len() >= EVEN {
            along.max(geom::length(&even))
        } else {
            along
        };
        // The reference engine measures across the stitches, not along the rail:
        // the same for a square column, half of it for one leaning 60° (604).
        let lean = |ra: &[Point], rb: &[Point], rail: &[Point]| -> Option<f64> {
        let across: Vec<f64> = (rail.windows(2).enumerate())
            .filter(|(_, w)| geom::dist(w[0], w[1]) > 1e-9)
            .map(|(k, w)| {
                // The way of the two passes that leave and reach the gap.
                let way = [0, 1].map(|d| rb[k][d] - ra[k][d] + rb[k + 1][d] - ra[k + 1][d]);
                let gap = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
                let size = geom::dist(way, [0.0, 0.0]) * geom::dist(gap, [0.0, 0.0]);
                (way[0] * gap[1] - way[1] * gap[0]).abs() / size.max(1e-9)
            })
            .collect();
            geom::median(&across)
        };
        // Beyond 75° the stitches run along the rails: these are not its rows,
        // and the measure would pile the thread up (the V of the M of 018).
        // In the collection rows have 0.32 or more, those ways 0.21 or less: at
        // 0.34 a tip of 601 was one or the other for a rounding.
        const LEAN: f64 = 0.26;
        let across = lean(&r.a, &r.b, rail)
            .filter(|a| *a >= LEAN)
            .unwrap_or(1.0);
        let med = geom::median(&gaps).unwrap_or(0.4);
        let sp = along / gaps.len().max(1) as f64;
        // Only where it is sewn wide apart: the corners of a letter look the
        // same.
        if (whole || rail.len() >= EVEN) && med > c.sparse && sp < c.jagged * med {
            approx.push(Approximation::new(
                "satin.variableSpacing",
                &format!("Bordi frastagliati: usata la densità media lungo la colonna {sp:.2} mm"),
            ));
            // From tip to tip of the teeth the way runs along the stitches: how
            // the rows lean is said by the edges evened out.
            let (ea, eb) = (evened(&r.a), evened(&r.b));
            let across = lean(&ea, &eb, &even).filter(|a| *a >= LEAN);
            return (sp * across.unwrap_or(1.0)).max(0.2);
        }
        let mean = gaps.iter().sum::<f64>() / gaps.len().max(1) as f64;
        let sd = libm::sqrt(gaps.iter().map(|g| (g - mean) * (g - mean)).sum::<f64>() / gaps.len().max(1) as f64);
        if sd > 0.25 * mean {
            approx.push(Approximation::new(
                "satin.variableSpacing",
                &format!(
                    "Densità variabile lungo la colonna (media {mean:.2} mm, deviazione {sd:.2} mm): \
                     usata la mediana {:.2} mm",
                    med * across
                ),
            ));
        }
        // Under this it is the teeth of a scrap, not a density.
        // On the grid of the DST 0,57 mm is 0,5 and 0,6 by turns: the mean of
        // the gaps a step away from the median.
        let near: Vec<f64> = (gaps.iter().copied())
            .filter(|g| (g - med).abs() <= 0.11)
            .collect();
        let even = near.iter().sum::<f64>() / near.len().max(1) as f64;
        let even = if near.is_empty() { med } else { even };
        (even * across).max(med.min(0.2))
    });
    s.insert("type".into(), "satin".into());
    s.insert("spacing".into(), c.len(spacing).into());
    s.insert("pullComp".into(), 0.into());
    s.insert("pullCompPct".into(), 0.into());
    s.insert("pushComp".into(), 0.into());
    // Split satin.
    if let Some(r) = &raw {
        let split: Vec<&geom::Crossing> = r
            .crossings
            .iter()
            .filter(|x| x.last > x.first + 1)
            .collect();
        if split.len() * 2 > r.crossings.len() {
            // Longest piece, rounded up: every crossing splits in the same
            // number of pieces again.
            let piece = split
                .iter()
                .map(|x| {
                    let len = geom::dist(pts[x.first], pts[x.last]);
                    len / (x.last - x.first) as f64
                })
                .fold(0.0, f64::max);
            let up = libm::ceil(piece / c.length_step.max(1e-9)) * c.length_step + c.length_step;
            s.insert("maxStitchLength".into(), step(up, c.length_step).into());
            s.insert("splitStaggers".into(), 0.into());
            approx.extend(report::split_variety(&pts, c.split_beside));
        }
    }
    // Short stitches on the inside of the turns, as sewn; otherwise none.
    if !raw.as_ref().is_some_and(short_rows) {
        s.insert("shortStitchInset".into(), 0.into());
    }
    approx.push(Approximation::new(
        "compensation.inShape",
        "Binari ricavati dalle penetrazioni: la compensazione d'origine è dentro la forma, pullComp = 0",
    ));

    // Underlay: which kinds are there, and nothing of how they are sewn; the
    // reference engine makes them by its own rules (Signor Poletti, 23/12).
    let kinds = cover_kinds(run, cover);
    let sewn: Vec<&str> = (absorbed.iter())
        .filter(|l| l.class == LayerClass::Underlay)
        .map(|l| underlay_kind(l))
        .collect();
    let on = |name: &str| match &kinds {
        Some(k) => k.iter().any(|x| x == name),
        None if name == "zigzag" => (sewn.iter()).any(|k| !matches!(*k, "centerWalk" | "contour")),
        None => sewn.contains(&name),
    };
    let mut equivalent = "satin".to_owned();
    for (name, switch) in [
        ("centerWalk", "centerWalk"),
        ("contour", "contourUnderlay"),
        ("zigzag", "zigzagUnderlay"),
    ] {
        s.insert(switch.into(), on(name).into());
        if on(name) {
            equivalent = format!("{equivalent}+{switch}");
        }
    }
    if kinds.is_none() && on("zigzag") && !sewn.contains(&"zigzag") {
        approx.push(Approximation::new(
            "underlay.nearestKind",
            "Sottopunto di un altro tipo: tradotto nello zigzag, il più vicino per copertura",
        ));
    }
    s.insert("underlayAuto".into(), false.into());
    (s, equivalent, approx)
}

/// Rows shorter than both their neighbours, one after the other at least
/// three times: the short stitches of a turn.
fn short_rows(r: &Rails) -> bool {
    const SHORT: f64 = 0.85;
    let w: Vec<f64> = (r.a.iter().zip(&r.b))
        .map(|(a, b)| geom::dist(*a, *b))
        .collect();
    let short = |i: usize| w[i] < SHORT * w[i - 1].min(w[i + 1]);
    let found: Vec<usize> = (1..w.len().max(2) - 1).filter(|&i| short(i)).collect();
    found.windows(3).any(|x| x[2] - x[0] <= 6)
}

/// The kind of an underlay, as step 3 says it.
fn underlay_kind(l: &ClassifiedLayer) -> &str {
    (l.underlay.as_ref())
        .and_then(|u| u.get("kind"))
        .and_then(Value::as_str)
        .unwrap_or("other")
}

/// The kinds of underlay the cover of `layer` has, if step 3 says them.
fn cover_kinds(run: &[&ClassifiedLayer], layer: &ClassifiedLayer) -> Option<Vec<String>> {
    let id = layer.extra.get("cover")?;
    let first = run.iter().find(|l| l.extra.get("cover") == Some(id))?;
    serde_json::from_value(first.extra.get("underlayKinds")?.clone()).ok()
}

/// The layers of underlay under the same cover as `layer`.
fn cover_underlay<'a>(
    run: &[&'a ClassifiedLayer],
    layer: &ClassifiedLayer,
) -> Vec<&'a ClassifiedLayer> {
    let id = layer.extra.get("cover");
    let of = |l: &&ClassifiedLayer| -> bool {
        let of = l.underlay.as_ref().and_then(|u| u.get("of"));
        let top = run
            .iter()
            .find(|x| of.and_then(Value::as_str) == Some(&x.id));
        top.is_some_and(|x| x.extra.get("cover") == id)
    };
    run.iter().copied().filter(of).collect()
}

/// Mean difference between the rows of a fill and one direction, degrees,
/// every stitch by its length.
fn turned(st: &Stitches, own: &[Range], angle: f64) -> f64 {
    /// Shorter ones turn from row to row, mm.
    const ROW: f64 = 1.0;
    let (mut sum, mut all) = (0.0, 0.0);
    for w in own.iter().flat_map(|r| {
        let p = penetrations(st, *r);
        (1..p.len()).map(|i| (p[i - 1], p[i])).collect::<Vec<_>>()
    }) {
        let l = geom::dist(w.0, w.1);
        if l >= ROW {
            sum += l * geom::orientation_diff(geom::orientation(w.0, w.1), angle);
            all += l;
        }
    }
    if all > 0.0 {
        sum / all
    } else {
        0.0
    }
}

/// The direction most of the thread of the rows has, near `mean`, degrees, if
/// more than half of it has the same within half a degree. The mean also counts
/// the short stitches at the ends, and in a shape of 3 mm they turn it.
fn row_angle(st: &Stitches, own: &[Range], mean: f64) -> Option<f64> {
    const ROW: f64 = 1.0;
    const SAME: f64 = 0.5;
    let mut rows: Vec<(f64, f64)> = Vec::new();
    for r in own {
        for w in penetrations(st, *r).windows(2) {
            let l = geom::dist(w[0], w[1]);
            if l >= ROW {
                let off = geom::orientation(w[0], w[1]) - mean;
                rows.push(((off + 90.0).rem_euclid(180.0) - 90.0, l));
            }
        }
    }
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    let all: f64 = rows.iter().map(|r| r.1).sum();
    let mut sum = 0.0;
    let middle = rows.iter().find(|r| {
        sum += r.1;
        2.0 * sum >= all
    })?;
    let same = rows.iter().filter(|r| (r.0 - middle.0).abs() <= SAME);
    (2.0 * same.map(|r| r.1).sum::<f64>() > all).then_some(mean + middle.0)
}

/// A fill as the simplest tatami of the standard: its outline, the direction
/// and the spacing of its rows (M3B; the varieties come with M4).
fn fill_stitch(
    st: &Stitches,
    c: &Cfg,
    run: &[&ClassifiedLayer],
    cover: &ClassifiedLayer,
    own: &[Range],
) -> Map<String, Value> {
    let get = |k: &str| {
        let f = cover.fill.as_ref();
        f.and_then(|f| f.get(k)).and_then(Value::as_f64)
    };
    let mut lens: Vec<f64> = own.iter().flat_map(|r| stitch_lengths(st, *r)).collect();
    lens.sort_by(f64::total_cmp);
    let longest = lens.get(lens.len() * 9 / 10).copied().unwrap_or(4.0);
    let rows = c.len(1.0 / get("density").unwrap_or(2.5).max(0.5));
    let mut s = Map::new();
    s.insert("type".into(), "fill".into());
    s.insert("method".into(), "tatami".into());
    let angle = get("direction").unwrap_or(0.0);
    let angle = (row_angle(st, own, angle).unwrap_or(angle)).rem_euclid(180.0);
    s.insert("angle".into(), (step(angle, 1.0) % 180.0).into());
    // From the rows themselves (M4, step 1): 1/density counts the underlay
    // too (012: 0,30 mm of rows, 0,20 from the density).
    let rows_of: Vec<Vec<Point>> = own
        .iter()
        .flat_map(|r| tatami_rows(&nsd_rec_shape::moving(&penetrations(st, *r))))
        .collect();
    let measured = row_measures(&rows_of, c.fill_lattice);
    let rows = measured.spacing.map_or(rows, |x| step(x, 0.01));
    let longest = measured.stitch.unwrap_or(longest);
    s.insert(
        "rowSpacing".into(),
        rows.clamp(c.fill_rows[0], c.fill_rows[1]).into(),
    );
    let longest = step(longest, 0.1).clamp(c.fill_stitch[0], c.fill_stitch[1]);
    s.insert("maxStitchLength".into(), longest.into());
    // The pattern repeats every so many rows: written only when it is
    // clear (D9); scattered penetrations keep the default.
    if let Some((k, share)) = measured.repeat {
        if share >= c.fill_repeat {
            s.insert("staggers".into(), k.into());
        }
    }
    s.insert("pullComp".into(), 0.into());
    let under = cover_kinds(run, cover).is_some_and(|k| !k.is_empty());
    s.insert("underlay".into(), under.into());
    s.insert("underlayAuto".into(), false.into());
    s
}

/// The travels of the original between the sections of a fill (M4, step
/// 3): inside the shape it travels under the rows, `underpath: true`; along
/// the outline only, `false`. The length of their stitches is
/// `travelLength`. Without travels nothing is written (the Designer's
/// default).
fn travels(
    s: &mut Map<String, Value>,
    st: &Stitches,
    absorbed: &[&ClassifiedLayer],
    own: &[Range],
    rings: &[SubPath],
    edge: f64,
) {
    let (Some(lo), Some(hi)) = (own.iter().map(|r| r.0).min(), own.iter().map(|r| r.1).max())
    else {
        return;
    };
    let rings: Vec<Vec<Point>> = rings.iter().map(sampled).collect();
    if rings.is_empty() {
        return;
    }
    let inside = |p: Point| rings.iter().filter(|r| geom::inside(p, r)).count() % 2 == 1;
    let near = |p: Point| rings.iter().any(|r| geom::point_polyline(p, r).0 <= edge);
    let (mut within, mut along, mut all) = (0usize, 0usize, 0usize);
    let mut lengths: Vec<f64> = Vec::new();
    for l in absorbed.iter().filter(|l| l.class == LayerClass::Link) {
        let r = l.records;
        if r.0 <= lo || r.1 >= hi {
            continue;
        }
        let p = nsd_rec_shape::moving(&penetrations(st, Range(r.0 - 1, r.1)));
        let long: f64 = p.windows(2).map(|w| geom::dist(w[0], w[1])).sum();
        // One step from a row to the next is not a travel.
        if long < 3.0 {
            continue;
        }
        let (mut a, mut b, mut n) = (0, 0, 0);
        for w in p.windows(2) {
            for k in 0..=4 {
                let t = f64::from(k) / 4.0;
                let x = [
                    w[0][0] + (w[1][0] - w[0][0]) * t,
                    w[0][1] + (w[1][1] - w[0][1]) * t,
                ];
                n += 1;
                if near(x) {
                    b += 1;
                } else if inside(x) {
                    a += 1;
                }
            }
        }
        (within, along, all) = (within + a, along + b, all + n);
        if 2 * a >= n {
            lengths.extend(p.windows(2).map(|w| geom::dist(w[0], w[1])));
        }
    }
    if all == 0 {
        return;
    }
    if 2 * within >= all {
        s.insert("underpath".into(), true.into());
    } else if 2 * along >= all {
        s.insert("underpath".into(), false.into());
    }
    if lengths.len() >= 5 {
        lengths.sort_by(f64::total_cmp);
        s.insert(
            "travelLength".into(),
            step(lengths[lengths.len() / 2], 0.1).into(),
        );
    }
}

/// The underlay of a fill from its stitches (M4, step 4; rule 17): whether it
/// is there and of which kind, the edge run along the outline, rows inside,
/// rows that cross. Their angle, spacing, inset and stitch length are the
/// reference engine's (Signor Poletti, 23/12). Every switch is written: in the
/// Designer `underlay` is on by default.
#[allow(clippy::too_many_arguments)]
fn fill_underlay(
    s: &mut Map<String, Value>,
    st: &Stitches,
    run: &[&ClassifiedLayer],
    cover: &ClassifiedLayer,
    absorbed: &[&ClassifiedLayer],
    own: &[Range],
    rings: &[SubPath],
    c: &Cfg,
) {
    let rings: Vec<Vec<Point>> = rings.iter().map(sampled).collect();
    if rings.is_empty() {
        s.insert("underlayEdge".into(), false.into());
        return;
    }
    let on = s.get("underlay") == Some(&Value::Bool(true));
    let mut layers = if on {
        cover_underlay(run, cover)
    } else {
        Vec::new()
    };
    let edge_of = |p: Point| {
        let near = rings.iter().map(|r| (geom::point_polyline(p, r), r));
        near.min_by(|a, b| a.0 .0.total_cmp(&b.0 .0))
    };
    let dir = |a: Point, b: Point| libm::atan2(b[1] - a[1], b[0] - a[0]).to_degrees();
    let rel = |a: f64| (a + 90.0).rem_euclid(180.0) - 90.0;
    let points = |l: &ClassifiedLayer| {
        let r = Range(l.records.0.saturating_sub(1), l.records.1);
        nsd_rec_shape::moving(&penetrations(st, r))
    };
    // The longest way along the outline in one go, as a share of its ring:
    // stitches near it, turning with it. The ways from a row to the next go
    // along the edge too, but in pieces.
    let along_edge = |ls: &[&ClassifiedLayer]| -> f64 {
        // Pieces sewn one after the other are one way.
        let mut ways: Vec<Range> = Vec::new();
        for l in ls {
            match ways.last_mut() {
                Some(w) if w.1 + 1 == l.records.0 => w.1 = l.records.1,
                _ => ways.push(l.records),
            }
        }
        let mut best: f64 = 0.0;
        for r in ways {
            let r = Range(r.0.saturating_sub(1), r.1);
            let p = nsd_rec_shape::moving(&penetrations(st, r));
            let (mut part, mut off) = (0.0, 0);
            for w in p.windows(2) {
                let m = [(w[0][0] + w[1][0]) / 2.0, (w[0][1] + w[1][1]) / 2.0];
                let on = edge_of(m).and_then(|((d, at), ring)| {
                    let (a, b) = (at_length(ring, at - 0.5), at_length(ring, at + 0.5));
                    let on = d <= c.under_edge && rel(dir(w[0], w[1]) - dir(a, b)).abs() <= 30.0;
                    on.then(|| geom::length(ring))
                });
                if let Some(round) = on {
                    part += geom::dist(w[0], w[1]) / round;
                    best = best.max(part);
                    off = 0;
                } else {
                    off += 1;
                    // A corner may take a stitch or two.
                    if off > 2 {
                        part = 0.0;
                    }
                }
            }
        }
        best
    };
    // A run along the edge sewn before the rows is the edge run, even where
    // step 3 took it for a travel (505: «bordo»).
    let first = own.iter().map(|r| r.0).min().unwrap_or(0);
    let before: Vec<&ClassifiedLayer> = absorbed
        .iter()
        .filter(|l| l.class == LayerClass::Link && l.records.1 < first)
        .copied()
        .collect();
    if !before.is_empty() && along_edge(&before) >= c.under_edge_share {
        layers.extend(before);
        s.insert("underlay".into(), true.into());
    }
    if layers.is_empty() {
        s.insert("underlayEdge".into(), false.into());
        return;
    }
    let edge = along_edge(&layers) >= c.under_edge_share;
    s.insert("underlayEdge".into(), edge.into());
    // The rows inside, at the angle most of them share. The records are y
    // down: an NSD angle turns the other way.
    let rows: Vec<Vec<Point>> = layers
        .iter()
        .flat_map(|l| tatami_rows(&points(l)))
        .collect();
    let fill_rows: Vec<Vec<Point>> = own
        .iter()
        .flat_map(|r| tatami_rows(&nsd_rec_shape::moving(&penetrations(st, *r))))
        .collect();
    let mut fa: Vec<f64> = fill_rows
        .iter()
        .map(|r| dir(r[0], r[r.len() - 1]).rem_euclid(180.0))
        .collect();
    if fa.len() < 10 {
        return;
    }
    fa.sort_by(f64::total_cmp);
    let fill = fa[fa.len() / 2];
    let inner: Vec<(f64, &Vec<Point>)> = rows
        .iter()
        .filter(|r| {
            let m = [
                (r[0][0] + r[r.len() - 1][0]) / 2.0,
                (r[0][1] + r[r.len() - 1][1]) / 2.0,
            ];
            edge_of(m).is_some_and(|((d, _), _)| d > c.under_edge)
        })
        .map(|r| (rel(fill - dir(r[0], r[r.len() - 1])), r))
        .collect();
    let mut bins: BTreeMap<i64, usize> = BTreeMap::new();
    for (a, _) in &inner {
        *bins.entry((a / 10.0).round() as i64).or_default() += 1;
    }
    let Some((&top, _)) = bins.iter().max_by_key(|(k, n)| (**n, -k.abs())) else {
        return;
    };
    let main: Vec<(f64, &Vec<Point>)> = inner
        .into_iter()
        .filter(|(a, _)| rel(a - top as f64 * 10.0).abs() <= 10.0)
        .collect();
    if main.len() < 4 {
        return;
    }
    // A second pass at right angles to the first: the two cross (504:
    // «incrociato»).
    let cross = bins.iter().any(|(k, n)| {
        *n >= 4
            && *n as f64 >= c.under_cross * main.len() as f64
            && rel((k - top) as f64 * 10.0 - 90.0).abs() <= 10.0
    });
    s.insert("underlayCross".into(), cross.into());
}

/// A running path that fills a shape going round it (M4, step 5; Signor
/// Poletti, 22/12: they are fills, 512 too): rings that follow the outline
/// (`contour`, rings joined by short steps toward the middle; `spiral`,
/// one continuous thread), or circles round a point that the outline cuts
/// (`circular`). Rays from the inner end of the path cross it many times,
/// at nearly even gaps. A gap of more than three rings inside is a hole:
/// not sure, it stays running (020 o14).
fn ring_fill(path: &[Point], c: &Cfg) -> Option<(SubPath, Map<String, Value>, &'static str)> {
    let mut p: Vec<Point> = Vec::new();
    for q in path {
        if p.last().is_none_or(|l| geom::dist(*l, *q) > 0.05) {
            p.push(*q);
        }
    }
    let total: f64 = p.windows(2).map(|w| geom::dist(w[0], w[1])).sum();
    if p.len() < 40 || total < 100.0 {
        return None;
    }
    let n = p.len() as f64;
    let mid = [
        p.iter().map(|x| x[0]).sum::<f64>() / n,
        p.iter().map(|x| x[1]).sum::<f64>() / n,
    ];
    // The middle: an end of the path or the middle of its points, whichever
    // the rays from it cross most (a double spiral ends outside, 020 o13).
    const RAYS: usize = 16;
    let cast = |centre: Point| -> Vec<Vec<f64>> {
        let mut rays: Vec<Vec<f64>> = Vec::new();
        for k in 0..RAYS {
            let t = 2.0 * core::f64::consts::PI * k as f64 / RAYS as f64;
            let u = [libm::cos(t), libm::sin(t)];
            let side = |q: Point| (q[0] - centre[0]) * -u[1] + (q[1] - centre[1]) * u[0];
            let mut s: Vec<f64> = Vec::new();
            for w in p.windows(2) {
                let (a, b) = (side(w[0]), side(w[1]));
                if a * b < 0.0 {
                    let f = a / (a - b);
                    let x = [
                        w[0][0] + (w[1][0] - w[0][0]) * f,
                        w[0][1] + (w[1][1] - w[0][1]) * f,
                    ];
                    let along = (x[0] - centre[0]) * u[0] + (x[1] - centre[1]) * u[1];
                    if along > 0.0 {
                        s.push(along);
                    }
                }
            }
            s.sort_by(f64::total_cmp);
            rays.push(s);
        }
        rays
    };
    let least = |r: &Vec<Vec<f64>>| {
        let mut n: Vec<usize> = r.iter().map(Vec::len).collect();
        n.sort_unstable();
        n[RAYS / 4]
    };
    let mut centre = mid;
    let mut rays = cast(mid);
    for q in [p[0], p[p.len() - 1]] {
        let r = cast(q);
        if least(&r) > least(&rays) {
            (centre, rays) = (q, r);
        }
    }
    let mut counts: Vec<usize> = rays.iter().map(Vec::len).collect();
    counts.sort_unstable();
    if (counts[RAYS / 2] as f64) < c.ring_crossings {
        return None;
    }
    let mut gaps: Vec<f64> = rays
        .iter()
        .flat_map(|s| s.windows(2).map(|w| w[1] - w[0]))
        .filter(|g| *g > 0.05)
        .collect();
    gaps.sort_by(f64::total_cmp);
    let gap = gaps[gaps.len() / 2];
    let even = gaps
        .iter()
        .filter(|g| (**g - gap).abs() < 0.35 * gap)
        .count();
    if (even as f64) < c.ring_regular * gaps.len() as f64 {
        return None;
    }
    // A hole: a gap of more than three rings between rings.
    let holes = rays
        .iter()
        .filter(|s| s.windows(2).any(|w| w[1] - w[0] > 3.0 * gap))
        .count();
    // or a middle left empty: the thread goes round something else.
    let empty = rays
        .iter()
        .filter(|s| s.first().is_some_and(|f| *f > 3.0 * gap))
        .count();
    if holes >= 3 || empty >= RAYS / 2 {
        return None;
    }
    // Rings that follow the outline keep their distance from it on every
    // ray; circles keep their distance from the middle.
    let spread = |v: &[f64]| {
        let m = v.iter().sum::<f64>() / v.len().max(1) as f64;
        libm::sqrt(v.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / v.len().max(1) as f64)
    };
    // Circles: a ring halfway in, crossed by every ray, keeps its distance
    // from the centre, which is an end of the thread (the spiral starts or
    // ends there), and the outline does not.
    let is_circles = |r: &Vec<Vec<f64>>| {
        let full: Vec<&Vec<f64>> = r.iter().filter(|s| s.len() >= 4).collect();
        if full.len() < RAYS * 3 / 4 {
            return false;
        }
        let k = full.iter().map(|s| s.len()).min().unwrap_or(0) / 2;
        let round: Vec<f64> = full.iter().map(|s| s[k]).collect();
        let outer: Vec<f64> = full.iter().map(|s| s[s.len() - 1]).collect();
        let mean = round.iter().sum::<f64>() / round.len().max(1) as f64;
        // A travel under the rings adds a crossing on a few rays: most of them
        // tell (a square sewn in circles by the reference engine).
        let most = |v: &[f64]| {
            let m = geom::median(v).unwrap_or(0.0);
            let near = v.iter().filter(|x| (**x - m).abs() <= 0.8 * gap).count();
            near as f64 >= 0.75 * v.len() as f64
        };
        (spread(&round) <= (0.3 * gap).max(0.03 * mean) || most(&round) && !most(&outer))
            && spread(&outer) > 2.0 * gap
    };
    // The centre of a spiral: the middle of its first turn, from either end.
    let first_turn = |rev: bool| -> Point {
        let walk: Vec<Point> = if rev {
            p.iter().rev().copied().collect()
        } else {
            p.clone()
        };
        let mut turned: f64 = 0.0;
        let mut k = 2;
        while k < walk.len() && turned.abs() < 2.0 * core::f64::consts::PI {
            let a = libm::atan2(
                walk[k - 1][1] - walk[k - 2][1],
                walk[k - 1][0] - walk[k - 2][0],
            );
            let b = libm::atan2(walk[k][1] - walk[k - 1][1], walk[k][0] - walk[k - 1][0]);
            let mut d = b - a;
            if d > core::f64::consts::PI {
                d -= 2.0 * core::f64::consts::PI;
            } else if d < -core::f64::consts::PI {
                d += 2.0 * core::f64::consts::PI;
            }
            turned += d;
            k += 1;
        }
        let n = k as f64;
        [
            walk[..k].iter().map(|q| q[0]).sum::<f64>() / n,
            walk[..k].iter().map(|q| q[1]).sum::<f64>() / n,
        ]
    };
    // Or the middle of the drawing, when the thread begins in a corner.
    let side = |i: usize| {
        let v = || p.iter().map(|q| q[i]);
        (v().fold(f64::MAX, f64::min) + v().fold(f64::MIN, f64::max)) / 2.0
    };
    let centres = [
        first_turn(false),
        first_turn(true),
        p[0],
        p[p.len() - 1],
        [side(0), side(1)],
    ];
    let circled = centres.into_iter().find(|q| is_circles(&cast(*q)));
    let circles = circled.is_some();
    // Rings go all round the middle: nearly every ray crosses them (rows
    // back and forth would leave the rays along them empty).
    let round_all = rays.iter().filter(|s| s.len() >= 2).count();
    if round_all < RAYS * 3 / 4 {
        return None;
    }
    let follows = !circles;
    // Steps from one ring to the next run toward the middle: a contour.
    let radial = p
        .windows(2)
        .filter(|w| {
            let d = geom::dist(w[0], w[1]);
            let r = [w[0][0] - centre[0], w[0][1] - centre[1]];
            let rl = libm::hypot(r[0], r[1]);
            if d < 0.3 * gap || d > 2.0 * gap || rl < 2.0 * gap {
                return false;
            }
            let cos = ((w[1][0] - w[0][0]) * r[0] + (w[1][1] - w[0][1]) * r[1]) / (d * rl);
            cos.abs() > 0.87
        })
        .count();
    let rings = counts[RAYS / 2];
    let method = if circles && !follows {
        "circular"
    } else if radial as f64 >= 0.5 * rings as f64 {
        "contour"
    } else {
        "spiral"
    };
    // The way round, on the first turn (y down: positive is clockwise).
    let mut turn = 0.0;
    for w in p.windows(3).take(p.len() / 3) {
        let a = libm::atan2(w[1][1] - w[0][1], w[1][0] - w[0][0]);
        let b = libm::atan2(w[2][1] - w[1][1], w[2][0] - w[1][0]);
        let mut d = b - a;
        while d > core::f64::consts::PI {
            d -= 2.0 * core::f64::consts::PI;
        }
        while d < -core::f64::consts::PI {
            d += 2.0 * core::f64::consts::PI;
        }
        if d.abs() < 2.5 {
            turn += d;
        }
    }
    // The outline: the hull of the thread, which the rings must fill
    // everywhere (a shape that goes in is not sure: it stays running).
    let hull = convex_hull(&p);
    let area = polygon_area(&hull);
    if hull.len() < 3 || area <= 0.0 {
        return None;
    }
    let (lo, hi) = hull
        .iter()
        .fold(([f64::MAX; 2], [f64::MIN; 2]), |(lo, hi), q| {
            (
                [lo[0].min(q[0]), lo[1].min(q[1])],
                [hi[0].max(q[0]), hi[1].max(q[1])],
            )
        });
    let cell = gap.max(0.5);
    let (w, h) = (
        ((hi[0] - lo[0]) / cell).ceil() as usize + 1,
        ((hi[1] - lo[1]) / cell).ceil() as usize + 1,
    );
    let mut near = vec![false; w * h];
    for q in &p {
        let (x, y) = (
            ((q[0] - lo[0]) / cell) as i64,
            ((q[1] - lo[1]) / cell) as i64,
        );
        for dy in -2..=2 {
            for dx in -2..=2 {
                let (a, b) = (x + dx, y + dy);
                if a >= 0 && b >= 0 && (a as usize) < w && (b as usize) < h {
                    near[b as usize * w + a as usize] = true;
                }
            }
        }
    }
    let (mut inside, mut empty) = (0usize, 0usize);
    for y in 0..h {
        for x in 0..w {
            let q = [
                lo[0] + (x as f64 + 0.5) * cell,
                lo[1] + (y as f64 + 0.5) * cell,
            ];
            if geom::inside(q, &hull) {
                inside += 1;
                if !near[y * w + x] {
                    empty += 1;
                }
            }
        }
    }
    if empty as f64 > 0.02 * inside as f64 {
        return None;
    }
    let mut closed_hull = hull.clone();
    closed_hull.push(hull[0]);
    let outline = match nsd_rec_shape::outline::circle(&closed_hull, 0.35) {
        Some(c) => c.path,
        None => nsd_rec_shape::outline::smooth_line(&hull, true, 0.35, 30.0),
    };
    if let Some(s) = sparse_tatami(&p, c) {
        return Some((outline, s, "tatami"));
    }
    let ring = hull;
    let mut lens: Vec<f64> = p.windows(2).map(|w| geom::dist(w[0], w[1])).collect();
    lens.sort_by(f64::total_cmp);
    let mut s = Map::new();
    s.insert("type".into(), "fill".into());
    s.insert("method".into(), method.into());
    s.insert("rowSpacing".into(), step(gap, 0.01).into());
    s.insert(
        "maxStitchLength".into(),
        step(lens[lens.len() / 2], 0.1).into(),
    );
    s.insert("contourClockwise".into(), (turn > 0.0).into());
    let back = geom::dist(p[0], p[p.len() - 1]) <= 3.0 * gap && method != "circular";
    s.insert("contourDouble".into(), back.into());
    if method == "circular" {
        let (lo, hi) = ring
            .iter()
            .fold(([f64::MAX; 2], [f64::MIN; 2]), |(lo, hi), q| {
                (
                    [lo[0].min(q[0]), lo[1].min(q[1])],
                    [hi[0].max(q[0]), hi[1].max(q[1])],
                )
            });
        // The centre of the circles, the one they keep their distance from.
        let centre = circled.unwrap_or(centre);
        let rel = |i: usize| step((centre[i] - lo[i]) / (hi[i] - lo[i]).max(1e-9), 0.01);
        s.insert("center".into(), json!([rel(0), rel(1)]));
    }
    s.insert("pullComp".into(), 0.into());
    s.insert("underlay".into(), false.into());
    s.insert("underlayEdge".into(), false.into());
    s.insert("underlayAuto".into(), false.into());
    Some((outline, s, method))
}

/// Rows all one way, there and back, too far apart for a cover (over 0.29 mm,
/// `coverage.minDensity`): a tatami, not rings (M5: at 0.3 mm and more every
/// tatami of the editor came out a spiral).
fn sparse_tatami(p: &[Point], c: &Cfg) -> Option<Map<String, Value>> {
    let stitches: Vec<(f64, f64)> = (p.windows(2))
        .map(|w| (geom::dist(w[0], w[1]), geom::orientation(w[0], w[1])))
        .collect();
    let all: f64 = stitches.iter().map(|x| x.0).sum();
    // The common direction, as an axis.
    let (sin, cos) = (stitches.iter()).fold((0.0, 0.0), |(s, k), (l, a)| {
        let t = 2.0 * a.to_radians();
        (s + l * libm::sin(t), k + l * libm::cos(t))
    });
    let angle = (libm::atan2(sin, cos).to_degrees() / 2.0).rem_euclid(180.0);
    let along: f64 = (stitches.iter())
        .filter(|(_, a)| geom::orientation_diff(*a, angle) <= c.direction_error)
        .map(|x| x.0)
        .sum();
    if along < 0.8 * all {
        return None;
    }
    let measured = row_measures(&tatami_rows(p), c.fill_lattice);
    let (spacing, length) = (measured.spacing?, measured.stitch?);
    let mut s = Map::new();
    s.insert("type".into(), "fill".into());
    s.insert("method".into(), "tatami".into());
    s.insert("angle".into(), (step(angle, 1.0) % 180.0).into());
    s.insert("rowSpacing".into(), step(spacing, 0.01).into());
    s.insert("maxStitchLength".into(), step(length, 0.1).into());
    if let Some((k, share)) = measured.repeat {
        if share >= c.fill_repeat {
            s.insert("staggers".into(), k.into());
        }
    }
    s.insert("pullComp".into(), 0.into());
    s.insert("underlay".into(), false.into());
    s.insert("underlayEdge".into(), false.into());
    s.insert("underlayAuto".into(), false.into());
    Some(s)
}

/// The convex hull of points (monotone chain), counter-clockwise.
fn convex_hull(points: &[Point]) -> Vec<Point> {
    let mut p: Vec<Point> = points.to_vec();
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    p.dedup();
    if p.len() < 3 {
        return p;
    }
    let cross = |o: Point, a: Point, b: Point| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    let mut lower: Vec<Point> = Vec::new();
    for q in &p {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], *q) <= 0.0 {
            lower.pop();
        }
        lower.push(*q);
    }
    let mut upper: Vec<Point> = Vec::new();
    for q in p.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], *q) <= 0.0 {
            upper.pop();
        }
        upper.push(*q);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

/// The area of a polygon (absolute).
fn polygon_area(p: &[Point]) -> f64 {
    let n = p.len();
    (0..n)
        .map(|i| {
            let (a, b) = (p[i], p[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        .abs()
        / 2.0
}

/// The point of a polyline at arc length `t` (clamped to its ends).
fn at_length(line: &[Point], t: f64) -> Point {
    let mut left = t.max(0.0);
    for w in line.windows(2) {
        let d = geom::dist(w[0], w[1]);
        if left <= d && d > 0.0 {
            let u = left / d;
            return [
                w[0][0] + (w[1][0] - w[0][0]) * u,
                w[0][1] + (w[1][1] - w[0][1]) * u,
            ];
        }
        left -= d;
    }
    line[line.len() - 1]
}

/// A closed path, sampled along its curves.
fn sampled(p: &SubPath) -> Vec<Point> {
    let n = p.nodes.len();
    let mut out = Vec::new();
    for k in 0..n {
        let (a, b) = (&p.nodes[k], &p.nodes[(k + 1) % n]);
        let c = [a.p, a.o.unwrap_or(a.p), b.i.unwrap_or(b.p), b.p];
        for u in 0..16 {
            let t = f64::from(u) / 16.0;
            let m = 1.0 - t;
            out.push([
                m * m * m * c[0][0]
                    + 3.0 * m * m * t * c[1][0]
                    + 3.0 * m * t * t * c[2][0]
                    + t * t * t * c[3][0],
                m * m * m * c[0][1]
                    + 3.0 * m * m * t * c[1][1]
                    + 3.0 * m * t * t * c[2][1]
                    + t * t * t * c[3][1],
            ]);
        }
    }
    out
}

/// The rows of a fill: stitches in a straight line (within 8°), from one
/// turn to the next, at least 2 mm from end to end.
fn tatami_rows(p: &[Point]) -> Vec<Vec<Point>> {
    let dir = |a: Point, b: Point| libm::atan2(b[1] - a[1], b[0] - a[0]).to_degrees();
    let turn = |a: f64, b: f64| {
        let d = (a - b).rem_euclid(360.0);
        d.min(360.0 - d)
    };
    let mut out: Vec<Vec<Point>> = Vec::new();
    let mut cur: Vec<Point> = Vec::new();
    for w in p.windows(2) {
        let straight = cur.len() >= 2
            && turn(dir(cur[cur.len() - 2], cur[cur.len() - 1]), dir(w[0], w[1])) < 8.0;
        if !straight {
            if cur.len() >= 2 {
                out.push(std::mem::take(&mut cur));
            }
            cur = vec![w[0]];
        }
        cur.push(w[1]);
    }
    if cur.len() >= 2 {
        out.push(cur);
    }
    out.retain(|r| geom::dist(r[0], r[r.len() - 1]) > 2.0);
    out
}

/// What the rows of a fill say about it.
struct RowMeasures {
    /// Distance from one row to the next, across the row.
    spacing: Option<f64>,
    /// Median length of the stitches inside the rows (not the first and the
    /// last, cut by the edge).
    stitch: Option<f64>,
    /// The repeat (rows) at which most penetrations come back in line, and
    /// the share in line.
    repeat: Option<(u32, f64)>,
}

fn row_measures(rows: &[Vec<Point>], near: f64) -> RowMeasures {
    let along = |r: &Vec<Point>| {
        let (a, b) = (r[0], r[r.len() - 1]);
        let l = geom::dist(a, b).max(1e-9);
        [(b[0] - a[0]) / l, (b[1] - a[1]) / l]
    };
    let median = |mut v: Vec<f64>| -> Option<f64> {
        (v.len() >= 10).then(|| {
            v.sort_by(f64::total_cmp);
            v[v.len() / 2]
        })
    };
    let gaps: Vec<f64> = rows
        .windows(2)
        .map(|w| {
            let (p, q) = (&w[0], &w[1]);
            let u = along(p);
            let m = [
                (q[0][0] + q[q.len() - 1][0]) / 2.0,
                (q[0][1] + q[q.len() - 1][1]) / 2.0,
            ];
            ((m[0] - p[0][0]) * u[1] - (m[1] - p[0][1]) * u[0]).abs()
        })
        .collect();
    let inner: Vec<f64> = rows
        .iter()
        .filter(|r| r.len() > 3)
        .flat_map(|r| r[1..r.len() - 1].windows(2).map(|w| geom::dist(w[0], w[1])))
        .collect();
    let mut shares: Vec<(u32, f64)> = Vec::new();
    for k in 1..=8usize {
        let (mut all, mut lined) = (0usize, 0usize);
        for j in k..rows.len() {
            let (a, b) = (&rows[j - k], &rows[j]);
            let u = along(a);
            let inside = &b[1..b.len() - 1];
            for p in &a[1..a.len() - 1] {
                let near_q = inside
                    .iter()
                    .min_by(|x, y| geom::dist(*p, **x).total_cmp(&geom::dist(*p, **y)));
                let Some(q) = near_q else { continue };
                all += 1;
                if ((q[0] - p[0]) * u[0] + (q[1] - p[1]) * u[1]).abs() < near {
                    lined += 1;
                }
            }
        }
        if all >= 20 {
            shares.push((k as u32, lined as f64 / all as f64));
        }
    }
    // Twice the repeat is in line as well: the shortest that does nearly as
    // well as the best (604 o24: 3, not 6).
    let best = shares.iter().map(|x| x.1).fold(0.0, f64::max);
    let repeat = shares.into_iter().find(|x| x.1 >= best - 0.1);
    RowMeasures {
        // Rows 0,25 mm apart fall 0,2 and 0,3 apart on the grid of the DST:
        // the mean of those a step away from the median.
        spacing: median(gaps.clone()).map(|m| {
            let near: Vec<f64> = (gaps.into_iter())
                .filter(|g| (g - m).abs() <= 0.11)
                .collect();
            near.iter().sum::<f64>() / near.len() as f64
        }),
        stitch: median(inner),
        repeat,
    }
}

fn stitch_lengths(st: &Stitches, r: Range) -> Vec<f64> {
    let p = nsd_rec_shape::moving(&penetrations(st, r));
    p.windows(2).map(|w| geom::dist(w[0], w[1])).collect()
}
