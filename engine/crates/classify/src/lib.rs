//! Classification of the recognition engine: step 3 of the chain
//! (spec/recognition/CONTRATTO.md §2.3 and §3.4).
//!
//! For every run of `segments.json`:
//!
//! 1. **Ties** at the two ends, recognised by their profile or by their
//!    figure ([`ties`]); they may move the boundary that the segmentation
//!    found, since the style decides how many penetrations a tie has.
//! 2. **Candidates** for every other layer, from a [`LayerClassifier`] (the
//!    engine's: [`EngineClassifier`]): confidence (trapezoids, edges from the
//!    configuration) and fit (a reconstruction with the shape module's code).
//! 3. **Satin ends**: crossings that do not belong to the column (the stitch
//!    from the underlay to the first rung, a join between two columns) are
//!    cut off as their own layer.
//! 4. **Merges**: consecutive satin layers sewn without a break are one
//!    column (a letter «L» turns its corner in one satin); consecutive running
//!    layers with the same parameters are one line.
//! 5. **Underlay**: a layer before a satin of the same run, with at least
//!    `underlay.coveredShare` of its penetrations inside the satin, is its
//!    underlay: centre walk, contour, zig-zag (cut into passes when one layer
//!    holds several).
//! 6. **Links**: a short running layer between two covers is a `link`
//!    (`join`).
//! 7. **The scale** (§3.4): a layer takes the best class with confidence ≥
//!    `accept` and fit ≥ `minFit`; otherwise the class it can reproduce (fit
//!    ≥ `minFit`) with its low confidence; otherwise `unknown`, which step 4
//!    makes a `manual` of that layer only. Parts absorbed by a cover (ties,
//!    underlay, links) are never `unknown`.
//!
//! Layers cut here get ids `<layer>.a`, `<layer>.b`…; merged layers keep the
//! id of the first.

mod analyze;
mod cfg;
pub mod covers;
pub mod layers;
pub mod ties;

use nsd_rec_model::{
    engine, Block, Candidate, Classified, ClassifiedLayer, ClassifyConfig, Layer, LayerClass,
    Point, Position, Range, Run, Segments, Stitches, TieAt, TieInfo, CLASSIFIED_FORMAT,
    FORMAT_VERSION,
};
use nsd_rec_shape::geom::{self, Rails};
use serde_json::{json, Map, Value};

pub use analyze::{down, up};
pub use cfg::Cfg;

/// What a classifier sees of a layer.
pub struct LayerContext<'a> {
    pub stitches: &'a Stitches,
    pub block: &'a Block,
    pub run: &'a Run,
    /// The layer of segments.json the part comes from.
    pub layer: &'a Layer,
    /// The records classified: the layer, or a part of it once the ties have
    /// taken their penetrations.
    pub records: Range,
    pub config: &'a ClassifyConfig,
}

/// A classifier of layers. Another implementation, also a learned one, can
/// replace the engine's through [`classify_with`].
pub trait LayerClassifier {
    /// Every class considered for the layer, in any order.
    fn classify(&self, ctx: &LayerContext) -> Vec<Candidate>;
}

/// The engine's classifier: running, satin and fill evidence of the
/// penetrations of the layer (module `analyze`).
#[derive(Debug, Clone, Copy, Default)]
pub struct EngineClassifier;

impl LayerClassifier for EngineClassifier {
    fn classify(&self, ctx: &LayerContext) -> Vec<Candidate> {
        let cfg = Cfg::new(ctx.config, None);
        // From the point where the needle enters the layer: the stitch that
        // arrives at its first penetration is part of it.
        let mut pts: Vec<Point> = entry(ctx.stitches, ctx.run.records, ctx.records)
            .into_iter()
            .collect();
        pts.extend(points(ctx.stitches, ctx.records));
        analyze::evidence(&pts, &cfg)
            .candidates()
            .into_iter()
            .map(|(class, confidence, fit)| candidate(class, confidence, Some(fit)))
            .collect()
    }
}

/// `x` rounded to 6 decimals (the precision of every file).
fn round(x: f64, _step: f64) -> f64 {
    (x * 1e6).round() / 1e6
}

fn candidate(class: LayerClass, confidence: f64, fit: Option<f64>) -> Candidate {
    Candidate {
        class,
        confidence: round(confidence.clamp(0.0, 1.0), 1e-6),
        fit: fit.map(|f| round(f.clamp(0.0, 1.0), 1e-6)),
        extra: Map::new(),
    }
}

/// The last penetration before `records`, inside the run `run`.
pub fn entry(st: &Stitches, run: Range, records: Range) -> Option<Point> {
    (run.0..records.0)
        .rev()
        .find(|&i| st.records[i].command.is_penetration())
        .map(|i| [st.records[i].x, st.records[i].y])
}

/// The penetrations of `records`, in order.
pub fn points(st: &Stitches, records: Range) -> Vec<Point> {
    st.records[records.0..=records.1]
        .iter()
        .filter(|r| r.command.is_penetration())
        .map(|r| [r.x, r.y])
        .collect()
}

/// Classifies every layer of `seg` with the engine's classifier.
pub fn classify(st: &Stitches, seg: &Segments, cfg: &ClassifyConfig) -> Classified {
    classify_with(st, seg, cfg, &EngineClassifier)
}

/// A part of a run on its way to classified.json.
#[derive(Debug, Clone)]
struct Part {
    id: String,
    /// The segments layer it comes from (index in the run).
    layer: usize,
    records: Range,
    class: LayerClass,
    confidence: f64,
    fit: Option<f64>,
    candidates: Vec<Candidate>,
    tie: Option<TieInfo>,
    underlay: Option<Value>,
    running: Option<Value>,
    satin: Option<Value>,
    fill: Option<Value>,
    link: Option<Value>,
    /// A travel under a cover: the cover it leads to.
    extra_of: Option<String>,
}

impl Part {
    fn new(id: String, layer: usize, records: Range) -> Part {
        Part {
            id,
            layer,
            records,
            class: LayerClass::Unknown,
            confidence: 0.0,
            fit: None,
            candidates: Vec::new(),
            tie: None,
            underlay: None,
            running: None,
            satin: None,
            fill: None,
            link: None,
            extra_of: None,
        }
    }

    fn is_cover(&self) -> bool {
        matches!(
            self.class,
            LayerClass::Running | LayerClass::Satin | LayerClass::Fill | LayerClass::Unknown
        )
    }

    fn to_layer(&self, run: &str) -> ClassifiedLayer {
        let mut candidates = self.candidates.clone();
        if candidates.is_empty() {
            candidates.push(candidate(self.class, self.confidence, self.fit));
        }
        sort_candidates(&mut candidates);
        ClassifiedLayer {
            id: self.id.clone(),
            run: run.to_owned(),
            records: self.records,
            class: self.class,
            confidence: round(self.confidence.clamp(0.0, 1.0), 1e-6),
            fit: self.fit.map(|f| round(f.clamp(0.0, 1.0), 1e-6)),
            tie: self.tie.clone(),
            underlay: self.underlay.clone(),
            running: self.running.clone(),
            satin: self.satin.clone(),
            fill: self.fill.clone(),
            link: self.link.clone().map(|mut l| {
                if let (Some(of), Some(o)) = (&self.extra_of, l.as_object_mut()) {
                    o.insert("of".to_owned(), Value::from(of.clone()));
                }
                l
            }),
            candidates,
            extra: Map::new(),
        }
    }
}

fn sort_candidates(c: &mut [Candidate]) {
    c.sort_by(|a, b| {
        b.confidence
            .total_cmp(&a.confidence)
            .then_with(|| class_name(a.class).cmp(class_name(b.class)))
    });
}

/// Penetrations of a run: record index and position.
fn pens_of(st: &Stitches, r: Range) -> Vec<(usize, Point)> {
    (r.0..=r.1)
        .filter(|&i| st.records[i].command.is_penetration())
        .map(|i| (i, [st.records[i].x, st.records[i].y]))
        .collect()
}

fn tie_info(at: TieAt, m: &ties::TieMatch, mid_run: bool) -> TieInfo {
    let mut extra = Map::new();
    if let Some((code, detail)) = &m.approximation {
        extra.insert(
            "approximation".to_owned(),
            json!({"code": code, "detail": detail}),
        );
    }
    TieInfo {
        at,
        style: m.style.to_owned(),
        scale: m.scale.map(|s| round(s, 1e-6)),
        length: m.length.map(|l| round(l, 1e-6)),
        mid_run: mid_run.then_some(true),
        extra,
    }
}

/// Classifies every layer of `seg`; `classifier` gives the candidates of the
/// layers that are not ties.
pub fn classify_with(
    st: &Stitches,
    seg: &Segments,
    cfg: &ClassifyConfig,
    classifier: &dyn LayerClassifier,
) -> Classified {
    let c = Cfg::new(cfg, seg.config.as_ref());
    let mut layers = Vec::new();
    for block in &seg.blocks {
        for run in &block.runs {
            let parts = classify_run(st, block, run, cfg, &c, classifier);
            layers.extend(parts.iter().map(|p| p.to_layer(&run.id)));
        }
    }
    coherent_underlay(st, &c, &mut layers);
    Classified {
        format: CLASSIFIED_FORMAT.to_owned(),
        version: FORMAT_VERSION,
        source: seg.source.clone(),
        engine: engine(),
        config: Some(serde_json::to_value(cfg).expect("ClassifyConfig is JSON")),
        warnings: Vec::new(),
        layers,
        extra: Map::new(),
    }
}

/// Underlay kinds of the reference engine, as `underlay.kind`.
const UNDERLAY_KINDS: [&str; 3] = ["centerWalk", "contour", "zigzag"];

/// Coherence of the underlay in the file (decision of 05/12): a digitizer
/// who puts an underlay of a kind on a satin puts it on every satin of the
/// file. With at least `UNDERLAY_MIN_COVERS` satins, for each kind:
///
/// - a centre walk held by a minority of the satins: those passes are
///   travel under the column, not underlay (`link` `travel`);
/// - a centre walk held by the majority, or any contour or zig-zag: a satin
///   without it takes, among the links and the underlay of another kind of
///   its run, the passes that lie inside it and look like that kind.
///
/// Every change is noted in the layer (`consistency`) for the loss report.
fn dense_covers(
    st: &Stitches,
    c: &Cfg,
    layers: &[ClassifiedLayer],
) -> Vec<(usize, analyze::SatinInfo)> {
    layers
        .iter()
        .enumerate()
        .filter(|(_, l)| l.class == LayerClass::Satin)
        .filter_map(|(i, l)| {
            analyze::satin(&analyze::moving(&points(st, l.records)), c)
                .filter(|s| s.spacing <= c.satin.max_spacing)
                .map(|mut s| {
                    s.rails = s.rails.simplified(c.fit_tolerance / 2.0);
                    (i, s)
                })
        })
        .collect()
}

/// Links that cross several columns are cut where they enter and leave a
/// later satin of their run, so a pass inside one column can be found by the
/// coherence rule (the contour of a bowl of «B», sewn in one go with the
/// travel to it, file 509).
fn split_links(st: &Stitches, c: &Cfg, layers: &mut Vec<ClassifiedLayer>) {
    let covers = dense_covers(st, c, layers);
    let mut out: Vec<ClassifiedLayer> = Vec::with_capacity(layers.len());
    let ids: std::collections::BTreeSet<String> = layers.iter().map(|l| l.id.clone()).collect();
    for (k, l) in layers.iter().enumerate() {
        let pens = pens_of(st, l.records);
        if l.class != LayerClass::Link || pens.len() < 2 * c.min_layer_stitches {
            out.push(l.clone());
            continue;
        }
        let later: Vec<&analyze::SatinInfo> = covers
            .iter()
            .filter(|(ci, _)| *ci > k && layers[*ci].run == l.run)
            .map(|(_, s)| s)
            .collect();
        // Which later cover holds each penetration (the first that does).
        let owner: Vec<Option<usize>> = pens
            .iter()
            .map(|(_, p)| {
                later
                    .iter()
                    .position(|s| s.rails.contains(*p, c.fit_tolerance))
            })
            .collect();
        // Stretches of the same owner.
        let mut cuts: Vec<(usize, usize)> = Vec::new();
        let mut a = 0;
        for b in 1..=owner.len() {
            if b == owner.len() || owner[b] != owner[a] {
                cuts.push((a, b - 1));
                a = b;
            }
        }
        // Short stretches go with the one before.
        let mut merged: Vec<(usize, usize, Option<usize>)> = Vec::new();
        for (a, b) in cuts {
            let o = owner[a];
            match merged.last_mut() {
                Some(m) if b + 1 - a < c.min_layer_stitches || m.2 == o => m.1 = b,
                _ => merged.push((a, b, o)),
            }
        }
        if merged.len() < 2 || !merged.iter().any(|m| m.2.is_some()) {
            out.push(l.clone());
            continue;
        }
        let mut first = l.records.0;
        for (n, (_, b, _)) in merged.iter().enumerate() {
            let last = if n + 1 == merged.len() {
                l.records.1
            } else {
                pens[*b].0
            };
            let mut q = l.clone();
            let mut id = format!("{}.p{}", l.id, n + 1);
            while ids.contains(&id) {
                id.push('z');
            }
            q.id = id;
            q.records = Range(first, last);
            out.push(q);
            first = last + 1;
        }
    }
    *layers = out;
}

fn coherent_underlay(st: &Stitches, c: &Cfg, layers: &mut Vec<ClassifiedLayer>) {
    split_links(st, c, layers);
    let covers = dense_covers(st, c, layers);
    if covers.len() < UNDERLAY_MIN_COVERS {
        return;
    }
    let of = |l: &ClassifiedLayer| -> Option<(String, String)> {
        let u = l.underlay.as_ref()?;
        Some((u["of"].as_str()?.to_owned(), u["kind"].as_str()?.to_owned()))
    };
    let has = |layers: &[ClassifiedLayer], cover: &str, kind: &str| {
        layers.iter().any(|l| {
            l.class == LayerClass::Underlay && of(l).is_some_and(|(o, k)| o == cover && k == kind)
        })
    };
    // A sparse, uncertain «satin» before a satin of its run is a zig-zag
    // underlay of the satin that holds most of it (Pulse sews the zig-zag of
    // a letter across several columns).
    for k in 0..layers.len() {
        let l = &layers[k];
        if l.class != LayerClass::Satin || l.confidence >= c.accept {
            continue;
        }
        let pts = analyze::moving(&points(st, l.records));
        let Some(own) = analyze::satin(&pts, c) else {
            continue;
        };
        if own.spacing < c.underlay.min_zigzag_spacing {
            continue;
        }
        let best = covers
            .iter()
            .filter(|(ci, s)| *ci > k && layers[*ci].run == l.run && s.spacing < own.spacing)
            .map(|(ci, s)| (share_inside(&pts, &s.rails, c.fit_tolerance), *ci))
            .max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));
        if let Some((share, ci)) = best.filter(|b| b.0 >= 0.5) {
            let cover = layers[ci].id.clone();
            let rails = &covers.iter().find(|x| x.0 == ci).expect("cover").1.rails;
            let passes = passes_along(&pts, rails).max(1);
            let l = &mut layers[k];
            l.class = LayerClass::Underlay;
            l.satin = None;
            l.underlay = Some(json!({"of": cover, "kind": "zigzag", "passes": passes}));
            let text = format!(
                "Zig-zag rado, incerto come satin ({:.2}), per {:.0} % dentro il satin che lo segue: suo sottopunto",
                l.confidence,
                share * 100.0
            );
            l.extra.insert("consistency".to_owned(), Value::from(text));
        }
    }
    // The covers that are still satins.
    let covers: Vec<(usize, analyze::SatinInfo)> = covers
        .into_iter()
        .filter(|(i, _)| layers[*i].class == LayerClass::Satin)
        .collect();
    for kind in UNDERLAY_KINDS {
        let with: usize = covers
            .iter()
            .filter(|(i, _)| has(layers, &layers[*i].id, kind))
            .count();
        if with == 0 {
            continue;
        }
        // A centre walk on a minority of the satins is travel (the
        // digitizer's rule); a contour or a zig-zag found on some satins is
        // more likely missed on the others than travel.
        let majority = with * 2 > covers.len() || kind != "centerWalk";
        if !majority {
            for l in layers.iter_mut() {
                if l.class != LayerClass::Underlay {
                    continue;
                }
                let Some((cover, k)) = of(l) else { continue };
                if k != kind {
                    continue;
                }
                l.class = LayerClass::Link;
                l.underlay = None;
                l.link = Some(json!({"role": "travel", "of": cover}));
                l.extra.insert(
                    "consistency".to_owned(),
                    Value::from(format!(
                        "Sottopunto «{kind}» su {with} satin su {}: preso per un tragitto sotto la colonna",
                        covers.len()
                    )),
                );
            }
            continue;
        }
        for (ci, s) in &covers {
            let cover_id = layers[*ci].id.clone();
            if has(layers, &cover_id, kind) {
                continue;
            }
            let run = layers[*ci].run.clone();
            // Indices first: the loop changes the layers it looks at.
            let indices: Vec<usize> = (0..*ci).collect();
            for k in indices {
                let l = &layers[k];
                let other_kind = of(l).is_some_and(|(_, kk)| kk != kind);
                // A pass of this kind given to another satin can move here if
                // that satin keeps another pass of the kind.
                let movable = of(l).is_some_and(|(o, kk)| {
                    kk == kind
                        && o != cover_id
                        && layers
                            .iter()
                            .enumerate()
                            .filter(|(j, x)| *j != k && x.class == LayerClass::Underlay)
                            .any(|(_, x)| of(x).is_some_and(|(o2, k2)| o2 == o && k2 == kind))
                });
                let candidate = l.run == run
                    && (l.class == LayerClass::Link
                        || (l.class == LayerClass::Underlay && (other_kind || movable)));
                if !candidate {
                    continue;
                }
                let pts = analyze::moving(&points(st, l.records));
                if pts.len() < c.min_layer_stitches
                    || share_inside(&pts, &s.rails, c.fit_tolerance) < c.underlay.covered_share
                    || looks_like(&pts, &s.rails, c) != kind
                {
                    continue;
                }
                let passes = passes_along(&pts, &s.rails).max(1);
                let l = &mut layers[k];
                l.class = LayerClass::Underlay;
                l.link = None;
                l.underlay = Some(json!({"of": cover_id, "kind": kind, "passes": passes}));
                l.extra.insert(
                    "consistency".to_owned(),
                    Value::from(format!(
                        "Sottopunto «{kind}» sulla maggioranza dei satin ({with} su {}): \
                         questo passaggio dentro la colonna è il suo",
                        covers.len()
                    )),
                );
            }
        }
    }
}

/// Satins needed in a file before the coherence of the underlay applies.
const UNDERLAY_MIN_COVERS: usize = 2;

/// The underlay kind a stretch inside a column looks like.
fn looks_like(pts: &[Point], rails: &Rails, c: &Cfg) -> &'static str {
    let ts: Vec<f64> = pts.iter().map(|q| rails.across(*q).2).collect();
    let mut sides: Vec<bool> = Vec::new();
    for t in &ts {
        let side = if *t < 0.5 - c.underlay.center_band {
            Some(false)
        } else if *t > 0.5 + c.underlay.center_band {
            Some(true)
        } else {
            None
        };
        if let Some(b) = side {
            if sides.last() != Some(&b) {
                sides.push(b);
            }
        }
    }
    let switches = sides.len().saturating_sub(1);
    if switches >= 4 && switches * 8 >= pts.len() {
        return "zigzag";
    }
    let centre = ts
        .iter()
        .filter(|t| (**t - 0.5).abs() <= c.underlay.center_band)
        .count();
    if centre * 2 > ts.len() {
        "centerWalk"
    } else {
        "contour"
    }
}

/// The ties at the two ends of a run, from its penetrations.
fn end_ties(pens: &[(usize, Point)], c: &Cfg) -> (Option<ties::TieMatch>, Option<ties::TieMatch>) {
    let n = pens.len();
    let pts: Vec<Point> = pens.iter().map(|p| p.1).collect();
    let tcfg = c.tie();

    // 1. Ties at the two ends.
    let mut start = ties::recognise(&pts, c.tie.max_stitches, &tcfg);
    let rev: Vec<Point> = pts.iter().rev().copied().collect();
    let mut end = ties::recognise(&rev, c.tie.max_stitches, &tcfg);
    // A body of at least two penetrations must remain between the ties.
    let used = |s: &Option<ties::TieMatch>| s.as_ref().map_or(0, |m| m.count);
    if used(&start) + used(&end) + 1 > n {
        if start.as_ref().map_or(0.0, |m| m.confidence)
            >= end.as_ref().map_or(0.0, |m| m.confidence)
        {
            end = None;
        } else {
            start = None;
        }
        if used(&start) + used(&end) + 1 > n {
            start = None;
            end = None;
        }
    }
    // The first rungs of a satin are not a tie: a «tie» whose crossings are
    // all as wide as the satin that follows it is that satin.
    let rungs = |tie: &[Point], next: &[Point]| -> bool {
        let Some(s) = analyze::satin(&analyze::moving(next), c) else {
            return false;
        };
        if s.confidence < c.accept {
            return false;
        }
        let m = analyze::moving(tie);
        let w = s.width;
        m.len() >= 2
            && m.windows(2).all(|x| {
                let d = geom::dist(x[0], x[1]);
                d >= 0.65 * w && d <= 1.35 * w
            })
    };
    // What follows a tie, without the other end of the run (its own tie).
    let next = |v: &[Point], k: usize| -> Vec<Point> {
        let stop = n.saturating_sub(c.tie.max_stitches).min(k - 1 + 40);
        if stop > k - 1 {
            v[k - 1..stop].to_vec()
        } else {
            Vec::new()
        }
    };
    if let Some(m) = &start {
        let k = m.count;
        if rungs(&pts[..k], &next(&pts, k)) {
            start = None;
        }
    }
    if let Some(m) = &end {
        let k = m.count;
        if rungs(&rev[..k], &next(&rev, k)) {
            end = None;
        }
    }
    (start, end)
}

fn classify_run(
    st: &Stitches,
    block: &Block,
    run: &Run,
    cfg: &ClassifyConfig,
    c: &Cfg,
    classifier: &dyn LayerClassifier,
) -> Vec<Part> {
    let pens = pens_of(st, run.records);
    let n = pens.len();
    let (start, end) = end_ties(&pens, c);
    let used = |s: &Option<ties::TieMatch>| s.as_ref().map_or(0, |m| m.count);
    // Start tie: pens[0 ..= cs-1]; end tie: the penetrations after the
    // anchor pens[n - ce], i.e. pens[n-ce+1 ..= n-1].
    let cs = used(&start);
    let ce = used(&end);
    let inner_first = if cs > 0 {
        pens[cs - 1].0 + 1
    } else {
        run.records.0
    };
    let inner_last = if ce > 0 {
        pens[n - ce].0
    } else {
        run.records.1
    };

    let mut parts: Vec<Part> = Vec::new();
    // A tie keeps the id of the segmentation's tie layer when none of that
    // layer is left between the ties; otherwise `<run>.ts` / `<run>.te`.
    let layer_id = |pos: Position, fallback: &str| {
        run.layers
            .iter()
            .position(|l| l.position == Some(pos))
            .filter(|&i| {
                let l = &run.layers[i];
                let a = l.records.0.max(inner_first);
                let b = l.records.1.min(inner_last);
                a > b || !(a..=b).any(|k| st.records[k].command.is_penetration())
            })
            .map_or_else(
                || (usize::MAX, format!("{}.{fallback}", run.id)),
                |i| (i, run.layers[i].id.clone()),
            )
    };
    if let Some(m) = &start {
        let (li, id) = layer_id(Position::Start, "ts");
        let mut p = Part::new(
            id,
            li.min(run.layers.len() - 1),
            Range(run.records.0, pens[cs - 1].0),
        );
        p.class = LayerClass::Tie;
        p.confidence = m.confidence;
        p.tie = Some(tie_info(TieAt::Start, m, false));
        parts.push(p);
    }

    // 2. Inner layers, clipped to the records between the ties.
    let mut inner: Vec<Part> = Vec::new();
    for (li, l) in run.layers.iter().enumerate() {
        let a = l.records.0.max(inner_first);
        let b = l.records.1.min(inner_last);
        if a > b || !(a..=b).any(|i| st.records[i].command.is_penetration()) {
            continue;
        }
        inner.push(Part::new(l.id.clone(), li, Range(a, b)));
    }
    // Records between the ties that no layer holds (a tie found shorter than
    // the segmentation's): they go to the nearest inner layer.
    if let (Some(f), Some(l)) = (inner.first_mut(), Some(inner_first)) {
        f.records.0 = f.records.0.min(l);
    }
    if let Some(last) = inner.last_mut() {
        last.records.1 = last.records.1.max(inner_last);
    }
    if inner.is_empty() && inner_first <= inner_last {
        let li = run.layers.len() / 2;
        inner.push(Part::new(
            run.layers[li].id.clone(),
            li,
            Range(inner_first, inner_last),
        ));
    }
    // What the ties left of a layer, if shorter than a layer can be, goes
    // with its neighbour.
    let short = |p: &Part| points(st, p.records).len() < c.min_layer_stitches;
    let mut k = 0;
    while inner.len() > 1 && k < inner.len() {
        if short(&inner[k]) {
            let r = inner.remove(k);
            if k < inner.len() {
                inner[k].records.0 = r.records.0;
            } else {
                inner[k - 1].records.1 = r.records.1;
            }
        } else {
            k += 1;
        }
    }
    for p in &mut inner {
        evaluate(st, block, run, cfg, c, classifier, p);
    }

    // 3. Merges (fragments first: a satin's ends are judged on the whole
    // column), then the satin ends, then merges again.
    let inner = merge(st, block, run, cfg, c, classifier, inner);
    let mut cut: Vec<Part> = Vec::new();
    for p in inner {
        cut.extend(peel_satin(st, block, run, cfg, c, classifier, p));
    }
    // 4. Merges.
    let mut merged = merge(st, block, run, cfg, c, classifier, cut);
    trim_running(st, block, run, cfg, c, classifier, &mut merged);
    // 5. Underlay.
    underlay(st, c, &mut merged);
    merge_underlay(st, c, &mut merged);
    // 6. Links.
    links(st, c, &mut merged);
    // Mid-run ties (forceLock).
    mid_ties(st, c, &mut merged);
    // §3.4 step 4: a few unknown penetrations at an end of the run, where
    // no tie was recognised, are an uncertain tie: the nearest style.
    let edge_tie = |p: &Part| {
        p.class == LayerClass::Unknown && points(st, p.records).len() <= c.tie.max_stitches
    };
    if start.is_none() && merged.len() > 1 && edge_tie(&merged[0]) {
        uncertain_tie(&mut merged[0], TieAt::Start);
    }
    if end.is_none() && merged.len() > 1 && edge_tie(&merged[merged.len() - 1]) {
        let n = merged.len();
        uncertain_tie(&mut merged[n - 1], TieAt::End);
    }
    parts.extend(merged);

    if let Some(m) = &end {
        let (li, id) = layer_id(Position::End, "te");
        let first = pens[n - ce + 1].0;
        let mut p = Part::new(
            id,
            li.min(run.layers.len() - 1),
            Range(first, run.records.1),
        );
        p.class = LayerClass::Tie;
        p.confidence = m.confidence;
        p.tie = Some(tie_info(TieAt::End, m, false));
        parts.push(p);
    }
    // A start tie is rare before an underlay (Pulse leaves it off,
    // 05/12): a figure only roughly matched there is the start of the
    // underlay's travel, a link. A back and forth, even irregular, locks
    // the thread: it stays a tie.
    if parts.len() > 1
        && parts[0].class == LayerClass::Tie
        && parts[1].class == LayerClass::Underlay
        && parts[0].tie.as_ref().is_some_and(|t| {
            t.at == TieAt::Start
                && t.extra.get("approximation").and_then(|a| a.get("code"))
                    == Some(&json!("tie.nearestShape"))
        })
    {
        let p = &mut parts[0];
        p.class = LayerClass::Link;
        p.tie = None;
        p.link = Some(json!({"role": "join"}));
    }
    unique_ids(&mut parts);
    // A run made only of ties: its penetrations are a cover of their own.
    if !parts.iter().any(Part::is_cover) {
        let mut p = Part::new(run.layers[0].id.clone(), 0, run.records);
        evaluate(st, block, run, cfg, c, classifier, &mut p);
        return vec![p];
    }
    parts
}

/// An uncertain tie (§3.4, step 4): halfStitch, low confidence,
/// `tie.irregular`.
fn uncertain_tie(p: &mut Part, at: TieAt) {
    let m = ties::TieMatch {
        style: "halfStitch",
        count: 0,
        scale: None,
        length: None,
        confidence: 0.3,
        approximation: Some((
            "tie.irregular",
            "Pochi punti all'estremo del tratto, senza una figura riconosciuta: \
             tradotti nella fermatura a mezzo punto"
                .to_owned(),
        )),
    };
    p.class = LayerClass::Tie;
    p.confidence = m.confidence;
    p.tie = Some(tie_info(at, &m, false));
    p.running = None;
    p.satin = None;
}

/// Every id once: a repeated id (two cuts of different stages can give the
/// same name) gets `.z`, `.zz`… on the later parts, and an underlay or a
/// travel that pointed at that name points at the satin that has it.
fn unique_ids(parts: &mut [Part]) {
    let mut renamed: Vec<(String, String)> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for p in parts.iter_mut() {
        if seen.contains(&p.id) {
            let mut id = format!("{}.z", p.id);
            while seen.contains(&id) {
                id.push('z');
            }
            renamed.push((p.id.clone(), id.clone()));
            p.id = id;
        }
        seen.push(p.id.clone());
    }
    if renamed.is_empty() {
        return;
    }
    let satin_ids: Vec<String> = parts
        .iter()
        .filter(|p| p.class == LayerClass::Satin)
        .map(|p| p.id.clone())
        .collect();
    let fix = |of: &str| -> Option<String> {
        if satin_ids.iter().any(|s| s == of) {
            return None;
        }
        renamed
            .iter()
            .filter(|(old, _)| old == of)
            .map(|(_, new)| new)
            .find(|new| satin_ids.contains(new))
            .cloned()
    };
    for p in parts.iter_mut() {
        if let Some(u) = p.underlay.as_mut() {
            if let Some(new) = u["of"].as_str().and_then(fix) {
                u["of"] = Value::from(new);
            }
        }
        if let Some(of) = p.extra_of.clone() {
            if let Some(new) = fix(&of) {
                p.extra_of = Some(new);
            }
        }
    }
}

/// Candidates and the scale (§3.4, steps 1, 3 and 6) for one part.
fn evaluate(
    st: &Stitches,
    block: &Block,
    run: &Run,
    cfg: &ClassifyConfig,
    c: &Cfg,
    classifier: &dyn LayerClassifier,
    p: &mut Part,
) {
    let ctx = LayerContext {
        stitches: st,
        block,
        run,
        layer: &run.layers[p.layer.min(run.layers.len() - 1)],
        records: p.records,
        config: cfg,
    };
    let mut candidates = classifier.classify(&ctx);
    sort_candidates(&mut candidates);
    let fit_of = |x: &Candidate| x.fit.unwrap_or(1.0);
    // Step 1: confidence ≥ accept and fit ≥ minFit; step 3: fit ≥ minFit
    // with a low confidence; otherwise unknown.
    // Step 3 needs some evidence for the type (confidence above 0): a type
    // that only reproduces the points, with nothing of its look, would be a
    // manual in disguise.
    let chosen = candidates
        .iter()
        .find(|x| x.confidence >= c.accept && fit_of(x) >= c.min_fit)
        .or_else(|| {
            candidates
                .iter()
                .find(|x| x.confidence > 0.0 && fit_of(x) >= c.min_fit)
        })
        .cloned();
    match chosen {
        Some(x) => {
            p.class = x.class;
            p.confidence = x.confidence;
            p.fit = x.fit;
        }
        None => {
            p.class = LayerClass::Unknown;
            p.confidence = 0.0;
            p.fit = None;
        }
    }
    if !candidates.iter().any(|x| x.class == LayerClass::Unknown) {
        candidates.push(candidate(LayerClass::Unknown, 0.0, None));
    }
    p.candidates = candidates;
    details(st, run.records, c, p);
}

/// The details of the chosen class (running repeats, satin split…).
fn details(st: &Stitches, run: Range, c: &Cfg, p: &mut Part) {
    let mut pts: Vec<Point> = entry(st, run, p.records).into_iter().collect();
    pts.extend(points(st, p.records));
    let pts = analyze::moving(&pts);
    p.running = None;
    p.satin = None;
    p.fill = None;
    match p.class {
        LayerClass::Running => {
            if let Some(r) = analyze::running(&pts, c) {
                p.running = Some(json!({"repeats": r.repeats, "beanRepeats": r.bean_repeats}));
            }
        }
        LayerClass::Satin => {
            if let Some(s) = analyze::satin(&pts, c) {
                p.satin = Some(json!({"split": s.split}));
            }
        }
        LayerClass::Fill => {
            p.fill = Some(json!({"method": "tatami"}));
        }
        _ => {}
    }
}

fn letter(k: usize) -> String {
    let mut s = String::new();
    let mut k = k;
    loop {
        s.insert(0, (b'a' + (k % 26) as u8) as char);
        if k < 26 {
            break;
        }
        k = k / 26 - 1;
    }
    s
}

/// Record index of the `k`-th penetration of `records`.
fn pen_record(st: &Stitches, records: Range, k: usize) -> usize {
    (records.0..=records.1)
        .filter(|&i| st.records[i].command.is_penetration())
        .nth(k)
        .unwrap_or(records.1)
}

/// Satin ends that are not rungs of the column: crossings much shorter or
/// longer than the median width, or turned away from their neighbour, at the
/// start or at the end. They become a part of their own (a link).
#[allow(clippy::too_many_arguments)]
fn peel_satin(
    st: &Stitches,
    block: &Block,
    run: &Run,
    cfg: &ClassifyConfig,
    c: &Cfg,
    classifier: &dyn LayerClassifier,
    p: Part,
) -> Vec<Part> {
    // Only a real cover: a sparse zig-zag (an underlay) keeps its ends.
    if p.class != LayerClass::Satin || p.confidence < c.accept {
        return vec![p];
    }
    let all = points(st, p.records);
    // Map moving index -> penetration index.
    let mut moving_idx = Vec::new();
    let mut moving = Vec::new();
    for (k, q) in all.iter().enumerate() {
        if moving.last() != Some(q) {
            moving.push(*q);
            moving_idx.push(k);
        }
    }
    let Some(rails) = Rails::from_points(&moving) else {
        return vec![p];
    };
    let cr = &rails.crossings;
    let width = rails.width();
    let odd = |k: usize| {
        let len = geom::dist(moving[cr[k].first], moving[cr[k].last]);
        let next = if k + 1 < cr.len() {
            k + 1
        } else {
            k.saturating_sub(1)
        };
        let o1 = geom::orientation(moving[cr[k].first], moving[cr[k].last]);
        let o2 = geom::orientation(moving[cr[next].first], moving[cr[next].last]);
        (len - width).abs() > 0.35 * width || geom::orientation_diff(o1, o2) > 45.0
    };
    let mut lead = 0;
    while lead + 3 < cr.len() && odd(lead) {
        lead += 1;
    }
    let mut tail = 0;
    while tail + lead + 3 < cr.len() && odd(cr.len() - 1 - tail) {
        tail += 1;
    }
    if lead == 0 && tail == 0 {
        return vec![p];
    }
    // The core starts at the first penetration of crossing `lead` and ends at
    // the last of crossing len-1-tail. A penetration belongs to the stitch
    // that arrives at it: the lead part ends at the core's first penetration.
    let core_first_pen = moving_idx[cr[lead].first];
    let core_last_pen = moving_idx[cr[cr.len() - 1 - tail].last];
    let mut out = Vec::new();
    let mut k = 0;
    let mut push = |records: Range, out: &mut Vec<Part>| {
        let mut q = Part::new(format!("{}.{}", p.id, letter(k)), p.layer, records);
        k += 1;
        evaluate(st, block, run, cfg, c, classifier, &mut q);
        out.push(q);
    };
    let mut first = p.records.0;
    if lead > 0 {
        let last = pen_record(st, p.records, core_first_pen);
        push(Range(first, last), &mut out);
        first = last + 1;
    }
    let core_last = if tail > 0 {
        pen_record(st, p.records, core_last_pen)
    } else {
        p.records.1
    };
    push(Range(first, core_last), &mut out);
    if tail > 0 && core_last < p.records.1 {
        push(Range(core_last + 1, p.records.1), &mut out);
    }
    // The ends are links whatever they look like (§3.4, step 5).
    let n = out.len();
    for (i, q) in out.iter_mut().enumerate() {
        let is_end = (lead > 0 && i == 0) || (tail > 0 && i == n - 1 && n > 1);
        if is_end {
            q.class = LayerClass::Link;
            q.link = Some(json!({"role": "join"}));
            q.running = None;
            q.satin = None;
        }
    }
    out
}

/// The ends of a running line next to unknown penetrations: stitches that do
/// not look like the line (much longer or shorter than its median, or
/// turning more than twice `running.maxTurn`) go to the unknown part, so the
/// manual holds only what no translation reproduces (§3.4, step 6).
#[allow(clippy::too_many_arguments)]
fn trim_running(
    st: &Stitches,
    block: &Block,
    run: &Run,
    cfg: &ClassifyConfig,
    c: &Cfg,
    classifier: &dyn LayerClassifier,
    parts: &mut [Part],
) {
    for i in 0..parts.len() {
        if parts[i].class != LayerClass::Running {
            continue;
        }
        let pens = pens_of(st, parts[i].records);
        if pens.len() < 2 * c.min_layer_stitches {
            continue;
        }
        let lens: Vec<f64> = pens
            .windows(2)
            .map(|w| geom::dist(w[0].1, w[1].1))
            .collect();
        let Some(med) = geom::median(&lens) else {
            continue;
        };
        let odd = |k: usize| {
            // Stitch k goes from pens[k] to pens[k+1].
            let l = lens[k];
            let bent = k > 0
                && geom::turn(pens[k - 1].1, pens[k].1, pens[k + 1].1) > 2.0 * c.running.max_turn;
            l > 1.6 * med || l < 0.4 * med || bent
        };
        // At the end, before an unknown part.
        if parts
            .get(i + 1)
            .is_some_and(|q| q.class == LayerClass::Unknown)
        {
            let mut k = lens.len();
            while k > c.min_layer_stitches && odd(k - 1) {
                k -= 1;
            }
            if k < lens.len() {
                // pens[k] is the last penetration that stays.
                let cut = pens[k].0;
                parts[i + 1].records.0 = cut + 1;
                parts[i].records.1 = cut;
            }
        }
        // At the start, after an unknown part.
        if i > 0 && parts[i - 1].class == LayerClass::Unknown {
            let pens = pens_of(st, parts[i].records);
            let lens: Vec<f64> = pens
                .windows(2)
                .map(|w| geom::dist(w[0].1, w[1].1))
                .collect();
            let mut k = 0;
            while k + c.min_layer_stitches < lens.len() && odd_start(&pens, &lens, k, med, c) {
                k += 1;
            }
            if k > 0 {
                let cut = pens[k - 1].0;
                parts[i - 1].records.1 = cut;
                parts[i].records.0 = cut + 1;
            }
        }
        let mut p = parts[i].clone();
        evaluate(st, block, run, cfg, c, classifier, &mut p);
        if p.class == LayerClass::Running {
            parts[i] = p;
        }
    }
}

/// The stitch arriving at pens[k] (from the unknown part) does not look like
/// the line.
fn odd_start(pens: &[(usize, Point)], lens: &[f64], k: usize, med: f64, c: &Cfg) -> bool {
    let l = lens[k];
    let bent = k + 2 < pens.len()
        && geom::turn(pens[k].1, pens[k + 1].1, pens[k + 2].1) > 2.0 * c.running.max_turn;
    l > 1.6 * med || l < 0.4 * med || bent
}

/// Consecutive parts that are one object: satin after satin sewn without a
/// break (the first penetration of the second within two spacings of the
/// last of the first, similar widths); running after running with the same
/// repeats and bean repeats and lengths within 20 %.
#[allow(clippy::too_many_arguments)]
fn merge(
    st: &Stitches,
    block: &Block,
    run: &Run,
    cfg: &ClassifyConfig,
    c: &Cfg,
    classifier: &dyn LayerClassifier,
    parts: Vec<Part>,
) -> Vec<Part> {
    let mut out: Vec<Part> = Vec::new();
    for p in parts {
        if let Some(prev) = out.last_mut() {
            // A small fragment next to a satin or a running line of the same
            // stitches (the segmentation cuts periodic patterns at its
            // window's ends) is tried as part of it.
            let small = |q: &Part| points(st, q.records).len() <= 2 * c.tie.max_stitches;
            let cover_like = |q: &Part| {
                matches!(
                    q.class,
                    LayerClass::Satin
                        | LayerClass::Running
                        | LayerClass::Fill
                        | LayerClass::Unknown
                )
            };
            // A short running stretch between two parts is a link, not a
            // piece of a satin: only zig-zag fragments are merged.
            let zig = |q: &Part| {
                matches!(
                    q.class,
                    LayerClass::Satin | LayerClass::Fill | LayerClass::Unknown
                )
            };
            let fragment = ((small(prev) && zig(prev)) || (small(&p) && zig(&p)))
                && cover_like(prev)
                && cover_like(&p);
            if fragment && prev.class != p.class {
                let mut m = Part::new(
                    prev.id.clone(),
                    prev.layer,
                    Range(prev.records.0, p.records.1),
                );
                evaluate(st, block, run, cfg, c, classifier, &mut m);
                let big = if small(prev) { &p } else { &*prev };
                if m.class == big.class && m.confidence >= c.accept {
                    *prev = m;
                    continue;
                }
            }
            // A short running piece after a satin whose stitches cross the
            // column (Pulse alternates a whole and a split stitch where the
            // column turns, and the segmentation cuts there every few
            // stitches): tried as part of the satin, kept if the satin
            // still reproduces its penetrations.
            if prev.class == LayerClass::Satin
                && p.class == LayerClass::Running
                && small(&p)
                && crosses_column(st, c, prev, &p)
            {
                let mut m = Part::new(
                    prev.id.clone(),
                    prev.layer,
                    Range(prev.records.0, p.records.1),
                );
                evaluate(st, block, run, cfg, c, classifier, &mut m);
                if m.class == LayerClass::Satin
                    && m.confidence >= c.accept
                    && m.fit.unwrap_or(0.0) >= c.min_fit
                {
                    *prev = m;
                    continue;
                }
            }
            if prev.class == p.class && joinable(st, c, prev, &p) {
                let mut m = Part::new(
                    prev.id.clone(),
                    prev.layer,
                    Range(prev.records.0, p.records.1),
                );
                evaluate(st, block, run, cfg, c, classifier, &mut m);
                if m.class == prev.class
                    && m.confidence >= c.accept.min(prev.confidence.min(p.confidence))
                    && m.fit.unwrap_or(1.0) >= c.min_fit
                {
                    *prev = m;
                    continue;
                }
            }
        }
        out.push(p);
    }
    out
}

/// The stitches of `b` go across the satin `a`: its longest stitch is at
/// least `classify.satin.fragmentAcross` of the satin's width (a link along
/// the column, or a travel, is made of shorter stitches), and it turns back
/// at least once.
fn crosses_column(st: &Stitches, c: &Cfg, a: &Part, b: &Part) -> bool {
    let pa = analyze::moving(&points(st, a.records));
    let Some(sa) = analyze::satin(&pa, c) else {
        return false;
    };
    let pb = analyze::moving(&points(st, b.records));
    let lens: Vec<f64> = pb.windows(2).map(|w| geom::dist(w[0], w[1])).collect();
    // It turns back at least once, like the satin: a join or a travel goes
    // one way.
    let back = pb.windows(3).any(|w| geom::turn(w[0], w[1], w[2]) > 90.0);
    back && lens.iter().fold(0.0_f64, |m, l| m.max(*l)) >= c.satin.fragment_across * sa.width
}

fn joinable(st: &Stitches, c: &Cfg, a: &Part, b: &Part) -> bool {
    let pa = analyze::moving(&points(st, a.records));
    let pb = analyze::moving(&points(st, b.records));
    match a.class {
        LayerClass::Satin => {
            let (Some(sa), Some(sb)) = (analyze::satin(&pa, c), analyze::satin(&pb, c)) else {
                return false;
            };
            let ratio = sa.width.max(sb.width) / sa.width.min(sb.width).max(1e-9);
            // The column goes on: its last rung and the next one point the
            // same way and the second starts where the first ends.
            let (la, fb) = (
                sa.rails.crossings[sa.rails.crossings.len() - 1],
                sb.rails.crossings[0],
            );
            let oa = geom::orientation(pa[la.first], pa[la.last]);
            let ob = geom::orientation(pb[fb.first], pb[fb.last]);
            let gap = geom::dist(pa[la.last], pb[fb.first]);
            let dense = sa.spacing.max(sb.spacing) / sa.spacing.min(sb.spacing).max(1e-9);
            // Spacing changes in a turning corner (the outer rail opens up);
            // a zig-zag underlay is several times sparser than its cover.
            ratio < 1.5
                && dense < 3.0
                && geom::orientation_diff(oa, ob) <= 45.0
                && gap <= 2.0 * sa.width.max(sb.width)
        }
        LayerClass::Running => {
            let (Some(ra), Some(rb)) = (analyze::running(&pa, c), analyze::running(&pb, c)) else {
                return false;
            };
            // The merged part is judged again by `merge`: the stitch length
            // may change slowly along a line (a spiral).
            ra.repeats == rb.repeats && ra.bean_repeats == rb.bean_repeats
        }
        // Penetrations no type reproduces: one manual, as small as it can be.
        LayerClass::Unknown => true,
        _ => false,
    }
}

/// The satin covers of a run with their rails (moving penetrations): dense
/// satins only (a sparse one may itself be an underlay).
fn satin_covers(st: &Stitches, c: &Cfg, parts: &[Part]) -> Vec<(usize, analyze::SatinInfo)> {
    parts
        .iter()
        .enumerate()
        .filter(|(_, p)| p.class == LayerClass::Satin)
        .filter_map(|(i, p)| {
            let pts = analyze::moving(&points(st, p.records));
            analyze::satin(&pts, c)
                .filter(|s| s.spacing <= c.satin.max_spacing)
                .map(|mut s| {
                    // Fewer rungs for the containment tests.
                    s.rails = s.rails.simplified(c.fit_tolerance / 2.0);
                    (i, s)
                })
        })
        .collect()
}

/// Underlay (§2.3, table; C.5, C.6): parts before a satin of the same run,
/// mostly inside it.
fn underlay(st: &Stitches, c: &Cfg, parts: &mut Vec<Part>) {
    let mut covers = satin_covers(st, c, parts);
    if covers.is_empty() {
        return;
    }
    let mut i = 0;
    while i < parts.len() {
        let p = &parts[i];
        let candidate = matches!(
            p.class,
            LayerClass::Running | LayerClass::Satin | LayerClass::Unknown | LayerClass::Link
        );
        if !candidate {
            i += 1;
            continue;
        }
        let pts = points(st, p.records);
        let own_spacing = if p.class == LayerClass::Satin {
            analyze::satin(&analyze::moving(&pts), c).map(|s| s.spacing)
        } else {
            None
        };
        // A dense satin is a cover, never an underlay.
        if own_spacing.is_some_and(|sp| sp <= c.satin.max_spacing) {
            i += 1;
            continue;
        }
        // The first later satin, denser than the part, that holds it; the
        // part's ends outside it (the travel to the underlay, from it) are
        // links of their own.
        let fits = |s: &analyze::SatinInfo, inner: &[Point]| {
            own_spacing.is_none_or(|sp| sp >= c.underlay.min_zigzag_spacing && s.spacing < sp)
                && share_inside(inner, &s.rails, c.fit_tolerance) >= c.underlay.covered_share
        };
        let mut found = None;
        for (ci, s) in covers.iter().filter(|(ci, _)| *ci > i) {
            let inside: Vec<bool> = pts
                .iter()
                .map(|q| s.rails.contains(*q, c.fit_tolerance))
                .collect();
            let lead = inside.iter().take_while(|x| !**x).count();
            let tail = inside.iter().rev().take_while(|x| !**x).count();
            if lead + tail >= pts.len() {
                continue;
            }
            let inner = &pts[lead..pts.len() - tail];
            if inner.len() >= c.min_layer_stitches && fits(s, inner) {
                found = Some((*ci, s, lead, tail));
                break;
            }
        }
        let Some((ci, s, lead, tail)) = found else {
            // Several covers share the part (the contour of every column of
            // a letter sewn in one go): cut it where the cover that holds
            // its penetrations changes, and look at each piece.
            if let Some(pieces) = split_by_cover(st, c, &parts[i], &pts, &covers, i) {
                let base = parts[i].clone();
                let new_parts: Vec<Part> = pieces
                    .into_iter()
                    .enumerate()
                    .map(|(k, (records, _inside))| {
                        // Every piece is a link until the search finds the
                        // cover that holds it: a piece is never a cover.
                        let mut q = base.clone();
                        q.id = format!("{}.{}", base.id, letter(k));
                        q.records = records;
                        q.class = LayerClass::Link;
                        q.link = Some(json!({"role": "join"}));
                        q.running = None;
                        q.satin = None;
                        q
                    })
                    .collect();
                parts.splice(i..=i, new_parts);
                return underlay_again(st, c, parts, i);
            }
            i += 1;
            continue;
        };
        let ci = &ci;
        if lead > 0 || tail > 0 {
            // Cut the ends off as links and look at the middle again.
            let base = parts[i].clone();
            let mut pieces = Vec::new();
            let n = pts.len();
            let mut first = base.records.0;
            let mut k = 0;
            let mut piece = |records: Range, link: bool, pieces: &mut Vec<Part>| {
                let mut q = base.clone();
                q.id = format!("{}.{}", base.id, letter(k));
                k += 1;
                q.records = records;
                if link {
                    q.class = LayerClass::Link;
                    q.link = Some(json!({"role": "join"}));
                    q.running = None;
                    q.satin = None;
                }
                pieces.push(q);
            };
            if lead > 0 {
                let last = pen_record(st, base.records, lead - 1);
                piece(Range(first, last), true, &mut pieces);
                first = last + 1;
            }
            let mid_last = if tail > 0 {
                pen_record(st, base.records, n - tail - 1)
            } else {
                base.records.1
            };
            piece(Range(first, mid_last), false, &mut pieces);
            if tail > 0 {
                piece(Range(mid_last + 1, base.records.1), true, &mut pieces);
            }
            let mid = if lead > 0 { i + 1 } else { i };
            parts.splice(i..=i, pieces);
            // The cover indices moved: search again from the middle piece.
            return underlay_again(st, c, parts, mid);
        }
        let of = parts[*ci].id.clone();
        let passes = underlay_passes(st, c, &parts[i], s);
        let n = passes.len();
        let base = parts[i].clone();
        let mut new_parts = Vec::new();
        for (k, (records, kind, count)) in passes.into_iter().enumerate() {
            let mut q = base.clone();
            if n > 1 {
                q.id = format!("{}.{}", base.id, letter(k));
            }
            q.records = records;
            if kind == "travel" {
                q.class = LayerClass::Link;
                q.link = Some(json!({"role": "travel"}));
                q.running = None;
                q.satin = None;
                q.underlay = None;
                q.confidence = base.confidence.max(0.5);
                // A travel belongs to the cover it leads to.
                q.extra_of = Some(of.clone());
                new_parts.push(q);
                continue;
            }
            q.class = LayerClass::Underlay;
            q.underlay = Some(json!({"of": of, "kind": kind, "passes": count}));
            q.running = None;
            q.satin = None;
            q.link = None;
            q.confidence = base.confidence.max(0.5);
            new_parts.push(q);
        }
        let added = new_parts.len();
        parts.splice(i..=i, new_parts);
        // The covers after the part moved by the pieces added.
        for (ci, _) in covers.iter_mut() {
            if *ci > i {
                *ci += added - 1;
            }
        }
        i += added;
    }
}

/// Pieces of a part by the later satin that holds them: the longest
/// stretch inside one cover first, from the start. `None` unless at least
/// two pieces are each inside a cover. (records, inside a cover)
fn split_by_cover(
    st: &Stitches,
    c: &Cfg,
    p: &Part,
    pts: &[Point],
    covers: &[(usize, analyze::SatinInfo)],
    i: usize,
) -> Option<Vec<(Range, bool)>> {
    let later: Vec<&analyze::SatinInfo> = covers
        .iter()
        .filter(|(ci, _)| *ci > i)
        .map(|(_, s)| s)
        .collect();
    if later.len() < 2 || pts.len() < 2 * c.min_layer_stitches {
        return None;
    }
    let inside: Vec<Vec<bool>> = later
        .iter()
        .map(|s| {
            pts.iter()
                .map(|q| s.rails.contains(*q, c.fit_tolerance))
                .collect()
        })
        .collect();
    // (first, last, inside a cover)
    let mut pieces: Vec<(usize, usize, bool)> = Vec::new();
    let mut k = 0;
    while k < pts.len() {
        let best = (0..later.len())
            .map(|ci| inside[ci][k..].iter().take_while(|x| **x).count())
            .max()
            .unwrap_or(0);
        if best >= c.min_layer_stitches {
            pieces.push((k, k + best - 1, true));
            k += best;
        } else {
            match pieces.last_mut() {
                Some(last) if !last.2 => last.1 = k,
                _ => pieces.push((k, k, false)),
            }
            k += 1;
        }
    }
    if pieces.iter().filter(|x| x.2).count() < 2 {
        return None;
    }
    // Penetration indices -> record ranges (a penetration goes with the
    // stitch that arrives at it).
    let mut out = Vec::new();
    let mut first = p.records.0;
    for (n, (_, last, inside)) in pieces.iter().enumerate() {
        let end = if n + 1 == pieces.len() {
            p.records.1
        } else {
            pen_record(st, p.records, *last)
        };
        out.push((Range(first, end), *inside));
        first = end + 1;
    }
    Some(out)
}

/// After a part was cut, the underlay search starts again on the new parts
/// (the cover indices moved). Parts before `from` are already settled.
fn underlay_again(st: &Stitches, c: &Cfg, parts: &mut Vec<Part>, from: usize) {
    let mut rest: Vec<Part> = parts.split_off(from);
    // Settled parts that are not underlay take no part any more: only the
    // rest is searched, with the covers after it.
    underlay(st, c, &mut rest);
    parts.extend(rest);
}

/// Consecutive underlay parts of the same cover and kind are one; the
/// passes of a merged part are measured again.
fn merge_underlay(st: &Stitches, c: &Cfg, parts: &mut Vec<Part>) {
    let key = |q: &Part| {
        q.underlay.as_ref().map(|u| {
            (
                u["of"].as_str().unwrap_or("").to_owned(),
                u["kind"].as_str().unwrap_or("").to_owned(),
            )
        })
    };
    let mut out: Vec<Part> = Vec::new();
    for p in parts.drain(..) {
        if let Some(prev) = out.last_mut() {
            if prev.class == LayerClass::Underlay
                && p.class == LayerClass::Underlay
                && key(prev) == key(&p)
                && prev.records.1 + 1 == p.records.0
            {
                prev.records.1 = p.records.1;
                prev.id = prev.id.clone();
                if let Some(u) = prev.underlay.as_mut() {
                    u["merged"] = Value::Bool(true);
                }
                continue;
            }
        }
        out.push(p);
    }
    for i in 0..out.len() {
        let merged = out[i]
            .underlay
            .as_ref()
            .is_some_and(|u| u.get("merged").is_some());
        if !merged {
            continue;
        }
        let (of, kind) = key(&out[i]).unwrap_or_default();
        let rails = out
            .iter()
            .find(|q| q.id == of)
            .and_then(|q| analyze::satin(&analyze::moving(&points(st, q.records)), c))
            .map(|s| s.rails);
        let pts = analyze::moving(&points(st, out[i].records));
        let passes = rails.map_or(1, |r| passes_along(&pts, &r).max(1));
        out[i].underlay = Some(json!({"of": of, "kind": kind, "passes": passes}));
    }
    *parts = out;
}

fn share_inside(pts: &[Point], rails: &Rails, tol: f64) -> f64 {
    if pts.is_empty() {
        return 0.0;
    }
    pts.iter().filter(|p| rails.contains(**p, tol)).count() as f64 / pts.len() as f64
}

/// The passes of an underlay part: (records, kind, passes). A zig-zag is one
/// pass list; running stitches are cut where they move between the centre
/// band and the edges.
fn underlay_passes(
    st: &Stitches,
    c: &Cfg,
    p: &Part,
    cover: &analyze::SatinInfo,
) -> Vec<(Range, &'static str, u32)> {
    let pens = pens_of(st, p.records);
    let rails = &cover.rails;
    // A zig-zag: most stitches cross the column (from one half to the
    // other), whatever class the part had on its own.
    let pts = analyze::moving(&pens.iter().map(|x| x.1).collect::<Vec<_>>());
    let ts: Vec<f64> = pts.iter().map(|q| rails.across(*q).2).collect();
    let crossing = ts
        .windows(2)
        .filter(|w| (w[0] - 0.5) * (w[1] - 0.5) < 0.0 && (w[0] - w[1]).abs() >= 0.5)
        .count();
    // Or it goes from one edge to the other again and again, each stroke
    // split in shorter stitches (Pulse sews the zig-zag of its satin
    // varieties so, file 510).
    let mut sides: Vec<bool> = Vec::new();
    for t in &ts {
        let side = if *t < 0.5 - c.underlay.center_band {
            Some(false)
        } else if *t > 0.5 + c.underlay.center_band {
            Some(true)
        } else {
            None
        };
        if let Some(b) = side {
            if sides.last() != Some(&b) {
                sides.push(b);
            }
        }
    }
    let switches = sides.len().saturating_sub(1);
    let strokes = switches >= 4 && switches * 8 >= pts.len();
    if pts.len() >= 4 && (crossing * 2 >= pts.len() - 1 || strokes) {
        let passes = passes_along(&pts, rails).max(1);
        return vec![(p.records, "zigzag", passes)];
    }
    // Label each penetration: centre (C) or edge (E).
    let label = |q: Point| {
        let (_, _, t) = rails.across(q);
        if (t - 0.5).abs() <= c.underlay.center_band {
            'C'
        } else {
            'E'
        }
    };
    let labels: Vec<char> = pens.iter().map(|x| label(x.1)).collect();
    // Groups of consecutive equal labels; groups shorter than 3
    // penetrations join the previous group (connectors).
    let mut groups: Vec<(usize, usize, char)> = Vec::new();
    for (k, l) in labels.iter().enumerate() {
        match groups.last_mut() {
            Some(g) if g.2 == *l => g.1 = k,
            _ => groups.push((k, k, *l)),
        }
    }
    let mut merged: Vec<(usize, usize, char)> = Vec::new();
    for g in groups {
        let short = g.1 + 1 - g.0 < 3;
        match merged.last_mut() {
            Some(m) if short || m.2 == g.2 => m.1 = g.1,
            _ => merged.push(g),
        }
    }
    // A short first group joins the next one.
    if merged.len() > 1 && merged[0].1 + 1 - merged[0].0 < 3 {
        let g = merged.remove(0);
        merged[0].0 = g.0;
    }
    let mut out = Vec::new();
    let mut first = p.records.0;
    let total = geom::length(rails.longer()).max(1e-9);
    for (k, g) in merged.iter().enumerate() {
        let last = if k + 1 == merged.len() {
            p.records.1
        } else {
            pens[g.1].0
        };
        let pts: Vec<Point> = pens[g.0..=g.1].iter().map(|x| x.1).collect();
        let passes = passes_along(&analyze::moving(&pts), rails).max(1);
        // A walk over part of the column only is the way to an inner start
        // point (§2.6, «S/E interni»), not an underlay.
        let along: Vec<f64> = pts.iter().map(|q| rails.along(*q)).collect();
        let span = (along.iter().copied().fold(f64::NEG_INFINITY, f64::max)
            - along.iter().copied().fold(f64::INFINITY, f64::min))
            / total;
        let kind = if span < c.underlay.min_span {
            "travel"
        } else if g.2 == 'C' {
            "centerWalk"
        } else {
            "contour"
        };
        out.push((Range(first, last), kind, passes));
        first = last + 1;
    }
    out
}

/// How many times a path runs the length of the column: 1 + the number of
/// times its position along the column turns back (by more than a tenth of
/// the column).
fn passes_along(pts: &[Point], rails: &Rails) -> u32 {
    if pts.len() < 2 {
        return 1;
    }
    let total = geom::length(rails.longer()).max(1e-9);
    let s: Vec<f64> = pts.iter().map(|p| rails.along(*p)).collect();
    let mut passes = 1;
    let mut dir = 0.0f64;
    let mut extreme = s[0];
    for &x in &s[1..] {
        let d = x - extreme;
        if dir == 0.0 {
            if d.abs() > 0.1 * total {
                dir = d.signum();
                extreme = x;
            }
        } else if d * dir > 0.0 {
            extreme = x;
        } else if d.abs() > 0.1 * total {
            passes += 1;
            dir = -dir;
            extreme = x;
        }
    }
    passes
}

/// Links (§2.3, `link`; §3.4 step 5): running parts between two covers of
/// the same run, not longer than `link.maxLength`.
fn links(st: &Stitches, c: &Cfg, parts: &mut [Part]) {
    let covers: Vec<usize> = parts
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            matches!(
                p.class,
                LayerClass::Running | LayerClass::Satin | LayerClass::Fill
            )
        })
        .map(|(i, _)| i)
        .collect();
    for i in 0..parts.len() {
        // A leftover of fewer than `minLayerStitches` penetrations next to a
        // cover is part of the sewing between objects, not an object.
        // A few unknown penetrations between two parts of the run (up to a
        // tie's worth) are part of the sewing from one to the other too.
        let n_pens = points(st, parts[i].records).len();
        let next_to_cover = covers.iter().any(|&k| k + 1 == i || k == i + 1);
        let tiny = (matches!(parts[i].class, LayerClass::Running | LayerClass::Unknown)
            && n_pens < c.min_layer_stitches
            && next_to_cover)
            || (parts[i].class == LayerClass::Unknown
                && n_pens <= c.tie.max_stitches
                && i > 0
                && i + 1 < parts.len());
        if tiny {
            parts[i].class = LayerClass::Link;
            parts[i].link = Some(json!({"role": "join"}));
            parts[i].running = None;
            parts[i].confidence = parts[i].confidence.max(0.5);
            continue;
        }
        if parts[i].class != LayerClass::Running {
            continue;
        }
        let before = covers
            .iter()
            .any(|&k| k < i && parts[k].class != LayerClass::Running);
        let after = covers
            .iter()
            .any(|&k| k > i && parts[k].class != LayerClass::Running);
        if !(before && after) {
            continue;
        }
        let pts = analyze::moving(&points(st, parts[i].records));
        if geom::length(&pts) <= c.link.max_length {
            parts[i].class = LayerClass::Link;
            parts[i].link = Some(json!({"role": "join"}));
            parts[i].running = None;
        }
    }
}

/// A tie inside a run (§2.6, `forceLock`): a short part that is not a
/// cover's stitch pattern but a tie of the cover after it (or before it).
fn mid_ties(st: &Stitches, c: &Cfg, parts: &mut [Part]) {
    let tcfg = c.tie();
    for i in 0..parts.len() {
        let p = &parts[i];
        if !matches!(p.class, LayerClass::Unknown | LayerClass::Link) {
            continue;
        }
        let pts = points(st, p.records);
        if pts.len() > c.tie.max_stitches {
            continue;
        }
        // Tie of the next part: its points, then the next part's.
        if let Some(next) = parts.get(i + 1).filter(|q| q.is_cover()) {
            let mut seq = pts.clone();
            seq.extend(points(st, next.records));
            if let Some(m) =
                ties::recognise(&seq, pts.len(), &tcfg).filter(|m| m.count == pts.len())
            {
                parts[i].class = LayerClass::Tie;
                parts[i].confidence = m.confidence;
                parts[i].tie = Some(tie_info(TieAt::Start, &m, true));
                parts[i].link = None;
                continue;
            }
        }
        if i > 0 && parts[i - 1].is_cover() {
            let mut seq: Vec<Point> = points(st, parts[i - 1].records);
            seq.extend(pts.iter().copied());
            seq.reverse();
            if let Some(m) = ties::recognise(&seq, pts.len() + 1, &tcfg) {
                if m.count == pts.len() + 1 {
                    parts[i].class = LayerClass::Tie;
                    parts[i].confidence = m.confidence;
                    parts[i].tie = Some(tie_info(TieAt::End, &m, true));
                    parts[i].link = None;
                }
            }
        }
    }
}

/// The name of a class as in the schema.
pub fn class_name(c: LayerClass) -> &'static str {
    match c {
        LayerClass::Tie => "tie",
        LayerClass::Running => "running",
        LayerClass::Satin => "satin",
        LayerClass::Fill => "fill",
        LayerClass::Underlay => "underlay",
        LayerClass::Link => "link",
        LayerClass::Unknown => "unknown",
    }
}
