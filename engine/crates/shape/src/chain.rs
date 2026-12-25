//! Step 4 on the layers of the painted regions (CONTRATTO.md §2.4, M3B): a
//! satin cover gives one shape for every column, a fill its outline, a
//! visible line its path. Every record of a run belongs to one shape.

use std::collections::{BTreeMap, BTreeSet};

use nsd_rec_model::{
    engine, Area, Classified, ClassifiedLayer, ColumnsConfig, Command, Config, Deviation, Geometry,
    LayerClass, Line, Node, OutlineConfig, Point, Range, Region, Shape, ShapeKind, Shapes,
    Stitches, StrokesConfig, SubPath, TeethConfig, TieAt, FORMAT_VERSION, SHAPES_FORMAT,
};
use serde_json::{Map, Value};

use crate::columns::{columns, Column, Pass};
use crate::geom::{
    dist, distances_to_simplified, douglas_peucker, length, orientation, orientation_diff,
    point_segment,
};
use crate::outline::region_outlines;
use crate::strokes::{parts, Part};
use crate::teeth::teeth;
use crate::{
    fit, fit_config, line_config, points, running_curves, running_path, running_polyline, runs,
    simplify_tolerance,
};

/// The shapes of the layers `cl`, in sewing order.
pub fn shapes(st: &Stitches, cl: &Classified, cfg: &Config) -> Shapes {
    let build = Build {
        st,
        columns: cfg.columns,
        outline: cfg.outline,
        strokes: cfg.strokes,
        teeth: cfg.teeth,
        tol: simplify_tolerance(&cfg.shape),
        drawn: line_config(&cfg.shape),
        fc: fit_config(&cfg.shape),
        direction_break: cfg.coverage.direction_break,
    };
    let mut out: Vec<Shape> = Vec::new();
    for run in runs(&cl.layers) {
        let mut found = build.run(run);
        found.sort_by_key(first);
        absorb(st, run, &mut found);
        found.sort_by_key(sewn);
        out.extend(found);
    }
    scraps(st, &mut out);
    for (k, s) in out.iter_mut().enumerate() {
        s.id = format!("s{}", k + 1);
        // The middle of two rails takes the mean of their handles.
        s.line.iter_mut().for_each(|l| short_handles(&mut l.path));
    }
    Shapes {
        format: SHAPES_FORMAT.to_owned(),
        version: FORMAT_VERSION,
        source: cl.source.clone(),
        engine: engine(),
        config: Some(serde_json::to_value(&cfg.shape).expect("ShapeConfig is JSON")),
        warnings: Vec::new(),
        shapes: out,
        extra: Map::new(),
    }
}

/// No handle past the other node of its piece (M5).
fn short_handles(p: &mut SubPath) {
    let n = p.nodes.len();
    let last = if p.closed { n } else { n.saturating_sub(1) };
    let within = |at: Point, h: Point, most: f64| {
        let d = dist(at, h);
        if d > most {
            between(at, h, most / d)
        } else {
            h
        }
    };
    for i in 0..last {
        let j = (i + 1) % n;
        let (a, b) = (p.nodes[i].p, p.nodes[j].p);
        let chord = dist(a, b);
        p.nodes[i].o = p.nodes[i].o.map(|h| within(a, h, chord));
        p.nodes[j].i = p.nodes[j].i.map(|h| within(b, h, chord));
    }
}

/// A scrap: a manual of one or two penetrations. Alone between two cuts, or
/// beside objects of its own run, it lays no thread of its own (the return to
/// the frame's home at the end of 010, a lone penetration among jumps in 018
/// and 604): it goes to the object sewn before it, or after it, of the same
/// thread, as service (`extra.scraps`, reported as `service.dropped`). A run
/// of scraps only is long stitches cut into jumps (023-025), and stays.
/// A wiggle comes back to the needle within this, mm.
const WIGGLE: f64 = 0.2;

fn scraps(st: &Stitches, out: &mut Vec<Shape>) {
    let tiny = |s: &Shape| {
        let records = s.records.as_deref().unwrap_or_default();
        let n: usize = records.iter().map(|r| points(st, *r).len()).sum();
        s.kind == ShapeKind::Manual && n <= SCRAP && cut_around(st, records)
    };
    let thread = |s: &Shape| s.run.split('.').next().unwrap_or_default().to_owned();
    let mut k = 0;
    while k < out.len() {
        if !tiny(&out[k]) {
            k += 1;
            continue;
        }
        let run = |s: &Shape| s.run == out[k].run;
        let same = out.iter().filter(|s| run(s)).count();
        let real = out.iter().any(|s| run(s) && !tiny(s));
        if same > 1 && !real {
            k += 1;
            continue;
        }
        // Of its run if it has one, otherwise of its thread.
        let near = |s: &Shape| {
            !tiny(s)
                && if same > 1 {
                    run(s)
                } else {
                    thread(s) == thread(&out[k])
                }
        };
        let to = (0..k).rev().find(|&j| near(&out[j]));
        let Some(to) = to.or_else(|| (k + 1..out.len()).find(|&j| near(&out[j]))) else {
            k += 1;
            continue;
        };
        let scrap = out.remove(k);
        let ranges = scrap
            .records
            .iter()
            .flatten()
            .map(|r| Value::from(vec![r.0, r.1]));
        let to = if to > k { to - 1 } else { to };
        let entry = out[to]
            .extra
            .entry("scraps")
            .or_insert_with(|| Value::Array(Vec::new()));
        if let Value::Array(all) = entry {
            all.extend(ranges);
        }
        // Every record in one object (W.9); a manual keeps every penetration.
        let target = &mut out[to];
        let records = target.records.get_or_insert_with(Vec::new);
        records.extend(scrap.records.iter().flatten().copied());
        records.sort();
        if let Geometry::Manual { points: all } = &mut target.geometry {
            *all = records.iter().flat_map(|r| points(st, *r)).collect();
        }
    }
}

/// The thread is cut on both sides of `records`: before them and after them,
/// before any penetration, a trim, a change of thread, the start or the end.
/// A trim is `trim` jumps (`read.trimJumps`) that come back to the needle (the
/// wiggle of 010, 015, 018): straight jumps are a long stitch cut into pieces,
/// and lay thread (023-025, 604).
fn cut_around(st: &Stitches, records: &[Range]) -> bool {
    let (Some(first), Some(last)) = (
        records.iter().map(|r| r.0).min(),
        records.iter().map(|r| r.1).max(),
    ) else {
        return false;
    };
    let r = &st.records;
    // A cut right after the penetration at `at`, as the reader found it
    // (`stitches.trims`: three jumps in a DST, one in a PES; M6). A cut of
    // several jumps must come back to the needle with them (the wiggle of a
    // trim): a long stitch split into jumps is also a trim for the reader,
    // and its points are thread (023, 024).
    let cut = |at: usize| {
        st.trims.iter().any(|t| {
            t.0 == at + 1
                && (t.0 == t.1
                    || r[t.0..=t.1]
                        .iter()
                        .any(|x| (x.x - r[at].x).hypot(x.y - r[at].y) <= WIGGLE))
        })
    };
    let before = (0..first).rev().find(|&k| r[k].command != Command::Jump);
    let before = match before {
        None => true,
        Some(k) if r[k].command.is_penetration() => cut(k),
        Some(_) => true,
    };
    let after = r[last + 1..].iter().find(|x| x.command != Command::Jump);
    let after = after.is_none_or(|x| !x.command.is_penetration()) || cut(last);
    before && after
}

/// The most penetrations of a scrap.
const SCRAP: usize = 2;

fn first(s: &Shape) -> usize {
    s.records
        .as_ref()
        .and_then(|r| r.first())
        .map_or(0, |r| r.0)
}

/// Its place in the order of sewing. A satin begins with scraps of underlay,
/// or with half of it before its serifs and half after (612): the last of its
/// long stretches, at least half as long as the longest, is the one that stays
/// on top. So a fill whose underlay is sewn in scraps on the way to other
/// objects (604: the bar sewn over the cross came before it).
fn sewn(s: &Shape) -> usize {
    let records = s.records.as_deref().unwrap_or_default();
    if !matches!(s.kind, ShapeKind::Satin | ShapeKind::Fill) {
        return first(s);
    }
    let long = |r: &&Range| r.1 - r.0 + 1;
    let longest = records.iter().map(|r| long(&r)).max().unwrap_or(0);
    let last = records.iter().rfind(|r| 2 * long(r) >= longest);
    last.map_or(0, |r| r.0)
}

fn between(a: Point, b: Point, t: f64) -> Point {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

struct Build<'a> {
    st: &'a Stitches,
    columns: ColumnsConfig,
    outline: OutlineConfig,
    strokes: StrokesConfig,
    teeth: TeethConfig,
    tol: f64,
    drawn: crate::line::LineConfig,
    fc: fit::FitConfig,
    direction_break: f64,
}

impl Build<'_> {
    fn run(&self, run: &[ClassifiedLayer]) -> Vec<Shape> {
        // The layers of every cover, in the order of the first one.
        let mut covers: Vec<(&str, Vec<&ClassifiedLayer>)> = Vec::new();
        for l in run.iter().filter(|l| crate::is_cover(l)) {
            let id = l.extra.get("cover").and_then(Value::as_str);
            let id = id.unwrap_or(&l.id);
            match covers.iter_mut().find(|c| c.0 == id) {
                Some(c) => c.1.push(l),
                None => covers.push((id, vec![l])),
            }
        }
        let mut out = Vec::new();
        for (_, layers) in &covers {
            let teeth = layers[0].satin.as_ref().and_then(|s| s.get("method"));
            match layers[0].class {
                LayerClass::Satin if teeth.is_some() => match self.teeth(run, layers[0]) {
                    Some(s) => out.push(s),
                    None => out.push(self.manual(layers)),
                },
                LayerClass::Satin => out.extend(self.satin(layers)),
                LayerClass::Fill => out.push(self.fill(layers)),
                LayerClass::Running => match self.strokes(run, layers[0]) {
                    Some(s) => out.extend(s),
                    None => out.push(self.line(run, layers[0])),
                },
                _ => out.push(self.manual(layers)),
            }
        }
        if out.is_empty() {
            let all: Vec<&ClassifiedLayer> = run.iter().collect();
            out.push(self.manual(&all));
        }
        out
    }

    fn shape(
        &self,
        layers: &[&ClassifiedLayer],
        records: Vec<Range>,
        kind: ShapeKind,
        geometry: Geometry,
    ) -> Shape {
        let own = |l: &&&ClassifiedLayer| {
            (records.iter()).any(|r| r.0 <= l.records.1 && l.records.0 <= r.1)
        };
        Shape {
            id: String::new(),
            run: layers[0].run.clone(),
            kind,
            cover: layers.iter().filter(own).map(|l| l.id.clone()).collect(),
            absorbed: Vec::new(),
            records: Some(records),
            geometry,
            paths: None,
            tolerance: None,
            deviation: None,
            line: None,
            repeats: None,
            ways: None,
            rows: None,
            extra: Map::new(),
        }
    }

    fn manual(&self, layers: &[&ClassifiedLayer]) -> Shape {
        let records: Vec<Range> = layers.iter().map(|l| l.records).collect();
        let points: Vec<Point> = records.iter().flat_map(|r| points(self.st, *r)).collect();
        let geometry = Geometry::Manual { points };
        self.shape(layers, records, ShapeKind::Manual, geometry)
    }

    fn line(&self, run: &[ClassifiedLayer], layer: &ClassifiedLayer) -> Shape {
        let path = running_path(self.st, run, layer);
        if path.len() < 2 {
            return self.manual(&[layer]);
        }
        let (nodes, closed) = running_polyline(&path, self.tol);
        let curved = running_curves(&path, closed, nodes.len(), &self.drawn);
        let mut line = nodes.clone();
        if closed {
            line.push(nodes[0]);
        }
        // Every point from its own stretch of the line: the path may be long.
        let off = distances_to_simplified(&path, &douglas_peucker(&path, self.tol));
        let mean = off.iter().sum::<f64>() / off.len().max(1) as f64;
        let max = off.iter().copied().fold(0.0, f64::max);
        let (a, b) = (nodes[0], line[line.len() - 1]);
        let get = |k: &str| {
            let r = layer.running.as_ref();
            r.and_then(|r| r.get(k)).and_then(Value::as_u64)
        };
        // There and back: it ends where it begins.
        let back = get("repeats").unwrap_or(1) % 2 == 0;
        let ways = if closed {
            vec![[a, a]]
        } else if back {
            vec![[a, a], [b, b]]
        } else {
            vec![[a, b], [b, a]]
        };
        let geometry = Geometry::Running {
            polyline: nodes,
            closed,
        };
        let mut s = self.shape(&[layer], vec![layer.records], ShapeKind::Running, geometry);
        s.paths = curved.map(|p| vec![p]);
        s.tolerance = Some(self.tol);
        s.deviation = Some(deviation(mean, max));
        s.ways = Some(ways);
        s
    }

    /// A line of teeth: its middle line, its width, its motif.
    fn teeth(&self, run: &[ClassifiedLayer], layer: &ClassifiedLayer) -> Option<Shape> {
        let mut pts: Vec<Point> = (crate::entry(self.st, run, layer.records).into_iter()).collect();
        pts.extend(points(self.st, layer.records));
        let t = teeth(&crate::moving(&pts), &self.teeth)?;
        let r4 = |v: f64| (v * 1e4).round() / 1e4;
        let (a, b) = (t.path.nodes.first()?.p, t.path.nodes.last()?.p);
        let ways = if t.path.closed {
            vec![[a, a]]
        } else {
            vec![[a, b], [b, a]]
        };
        let rails = t.edges.to_vec();
        let geometry = Geometry::Satin { rails };
        let mut s = self.shape(&[layer], vec![layer.records], ShapeKind::Satin, geometry);
        s.ways = Some(ways);
        s.line = Some(Line {
            path: t.path,
            width: r4(t.width),
            spread: r4(t.spread),
            method: Some(t.method.name().to_owned()),
            spacing: Some(r4(t.spacing)),
            swapped: t.swapped.then_some(true),
        });
        Some(s)
    }

    /// A running line as what was drawn: what is attached is one path, the
    /// dots are apart.
    fn strokes(&self, run: &[ClassifiedLayer], layer: &ClassifiedLayer) -> Option<Vec<Shape>> {
        let get = |k: &str| {
            let r = layer.running.as_ref();
            r.and_then(|r| r.get(k)).and_then(Value::as_u64)
        };
        if get("repeats").unwrap_or(1) > 1 || get("beanRepeats").unwrap_or(0) > 0 {
            return None;
        }
        // The penetrations with their records, the entry point first.
        let Range(a, b) = layer.records;
        let mut path: Vec<(usize, Point)> = (crate::entry(self.st, run, layer.records).into_iter())
            .map(|p| (a, p))
            .collect();
        for (i, x) in self.st.records.iter().enumerate().take(b + 1).skip(a) {
            let p = [x.x, x.y];
            let moved = path.last().is_none_or(|l| dist(l.1, p) > 1e-9);
            if x.command.is_penetration() && moved {
                path.push((i, p));
            }
        }
        let pts: Vec<Point> = path.iter().map(|p| p.1).collect();
        let found = parts(&pts, &self.strokes)?;
        // Every record goes to the part sewn there; the others with the one
        // before.
        let mut owner: BTreeMap<usize, usize> = BTreeMap::new();
        for (k, p) in found.iter().enumerate() {
            let (Part::Dot(x, y) | Part::Line(x, y) | Part::Route { points: (x, y), .. }) = p;
            for p in &path[x + 1..=*y] {
                owner.entry(p.0).or_insert(k);
            }
        }
        let mut own: Vec<Vec<Range>> = vec![Vec::new(); found.len()];
        let mut last = *owner.values().next()?;
        for i in a..=b {
            last = owner.get(&i).copied().unwrap_or(last);
            match own[last].last_mut() {
                Some(r) if r.1 + 1 == i => r.1 = i,
                _ => own[last].push(Range(i, i)),
            }
        }
        if own.iter().any(Vec::is_empty) {
            return None;
        }
        let r4 = |p: Point| p.map(|v: f64| (v * 1e4).round() / 1e4);
        let shapes = found.into_iter().zip(own).map(|(part, own)| {
            let (nodes, closed, repeats, paths) = match part {
                Part::Dot(x, y) => (pts[x..=y].to_vec(), false, 1, None),
                Part::Line(x, y) => {
                    let (nodes, closed) = running_polyline(&pts[x..=y], self.tol);
                    let n = nodes.len();
                    let curved = running_curves(&pts[x..=y], closed, n, &self.drawn);
                    (nodes, closed, 1, curved.map(|p| vec![p]))
                }
                Part::Route { path, repeats, .. } => {
                    let nodes = path.nodes.iter().map(|n| n.p).collect();
                    (nodes, path.closed, repeats, Some(vec![path]))
                }
            };
            let (a, b) = (r4(nodes[0]), r4(nodes[nodes.len() - 1]));
            let ways = if closed {
                vec![[a, a]]
            } else if repeats % 2 == 0 {
                vec![[a, a], [b, b]]
            } else {
                vec![[a, b], [b, a]]
            };
            let geometry = Geometry::Running {
                polyline: nodes,
                closed,
            };
            let mut shape = self.shape(&[layer], own, ShapeKind::Running, geometry);
            shape.tolerance = Some(self.tol);
            shape.ways = Some(ways);
            shape.repeats = Some(repeats);
            shape.paths = paths;
            shape
        });
        Some(shapes.collect())
    }

    fn fill(&self, layers: &[&ClassifiedLayer]) -> Shape {
        let info = layers.iter().find_map(|l| l.fill.as_ref());
        let ring = |v: &Value| serde_json::from_value::<Vec<Point>>(v.clone()).ok();
        let outline = info.and_then(|f| f.get("outline")).and_then(ring);
        let Some(outline) = outline.filter(|o| o.len() > 2) else {
            return self.manual(layers);
        };
        let holes = info.and_then(|f| f.get("holes")).and_then(Value::as_array);
        let records: Vec<Range> = layers.iter().map(|l| l.records).collect();
        let region = Region {
            id: String::new(),
            records: records.clone(),
            outline,
            holes: holes.into_iter().flatten().filter_map(ring).collect(),
            area: 0.0,
            sparse: false,
            rows: info.and_then(|f| f.get("rows")) == Some(&Value::Bool(true)),
            density: 0.0,
            field: Vec::new(),
            extra: Map::new(),
        };
        let paths: Vec<_> = (region_outlines(self.st, &region, true, &self.outline).into_iter())
            .map(|o| o.path)
            .collect();
        if paths.is_empty() {
            return self.manual(layers);
        }
        let all: Vec<Point> = records.iter().flat_map(|r| points(self.st, *r)).collect();
        let areas = vec![Area {
            outer: region.outline,
            holes: region.holes,
        }];
        let mut s = self.shape(layers, records, ShapeKind::Fill, Geometry::Fill { areas });
        s.paths = Some(paths);
        s.tolerance = Some(self.tol);
        s.ways = Some(vec![[all[0], all[all.len() - 1]]]);
        s
    }

    fn satin(&self, layers: &[&ClassifiedLayer]) -> Vec<Shape> {
        let records: Vec<Range> = layers.iter().map(|l| l.records).collect();
        let all = columns(self.st, &records, self.direction_break, &self.columns);
        let mut cols: Vec<&Column> = (all.iter())
            .filter(|c| !c.underlay && c.passes.len() as f64 >= self.fc.min_passes)
            .collect();
        if cols.is_empty() {
            let best = (all.iter().filter(|c| !c.underlay)).max_by_key(|c| c.passes.len());
            cols.extend(best.filter(|c| c.passes.len() as f64 >= self.fc.min_passes_alone));
        }
        if cols.is_empty() {
            return vec![self.manual(layers)];
        }
        // What no column took would not be sewn again: better every stitch as
        // it is than a hole in the drawing.
        if self.lost(&records, &cols) > self.fc.lost_share {
            return vec![self.manual(layers)];
        }
        let owned = owners(&records, &cols);
        let mut out = Vec::new();
        for (col, own) in cols.iter().zip(owned) {
            if own.is_empty() {
                continue;
            }
            let (a, b) = col.rails();
            let f = fit::fit_satin(&a, &b, &self.fc);
            let rails = vec![
                f.rungs.iter().map(|&r| f.a[r]).collect(),
                f.rungs.iter().map(|&r| f.b[r]).collect(),
            ];
            let mut s = self.shape(layers, own, ShapeKind::Satin, Geometry::Satin { rails });
            s.ways = Some(self.ways(col, &f));
            // Not from a scrap sewn before, as the needle (`params`).
            let own = s.records.as_deref().unwrap_or_default();
            let longest = own.iter().map(|r| r.1 - r.0).max().unwrap_or(0);
            let long = |p: &&Pass| {
                (own.iter().filter(|r| 2 * (r.1 - r.0) >= longest))
                    .any(|r| r.0 <= p.records.1 && p.records.1 <= r.1)
            };
            let first = (col.passes.iter().filter(long)).map(|p| p.records.0).min();
            let last = col.passes.iter().map(|p| p.records.1).max();
            s.rows = first.zip(last).map(|(a, b)| Range(a, b));
            s.line = line(col, &f, cols.len() == 1, &self.fc);
            s.paths = Some(f.paths.to_vec());
            s.tolerance = Some(self.fc.tolerance);
            s.deviation = Some(deviation(f.mean, f.max));
            out.push(s);
        }
        out
    }

    /// Share of the thread of `records` that lies away from the passes of
    /// `cols`.
    fn lost(&self, records: &[Range], cols: &[&Column]) -> f64 {
        let passes: Vec<&Pass> = cols.iter().flat_map(|c| &c.passes).collect();
        let held: BTreeSet<usize> = (passes.iter())
            .flat_map(|p| p.records.0..=p.records.1)
            .collect();
        let (mut all, mut away) = (0.0, 0.0);
        for r in records {
            let mut before: Option<Point> = None;
            let own = self.st.records.iter().enumerate();
            for (i, x) in own.take(r.1 + 1).skip(r.0) {
                if !x.command.is_penetration() {
                    continue;
                }
                let p = [x.x, x.y];
                if let Some(b) = before {
                    let m = between(b, p, 0.5);
                    all += dist(b, p);
                    let near =
                        |q: &&Pass| point_segment(m, q.from, q.to).0 <= self.fc.lost_distance;
                    if !held.contains(&i) && !passes.iter().any(near) {
                        away += dist(b, p);
                    }
                }
                before = Some(p);
            }
        }
        if all > 0.0 {
            away / all
        } else {
            0.0
        }
    }

    /// From one end to the other, both orders; from the middle when it was
    /// sewn in two halves.
    fn ways(&self, col: &Column, f: &fit::SatinFit) -> Vec<[Point; 2]> {
        let cap = |last: bool| {
            let end = |k: usize| {
                let nodes = &f.paths[k].nodes;
                let n = if last { nodes.last() } else { nodes.first() };
                n.map_or([0.0, 0.0], |n| n.p)
            };
            between(end(0), end(1), 0.5)
        };
        // A ring ends where it begins.
        let (p, q) = (cap(false), cap(!f.closed));
        let mut ways = vec![[p, q], [q, p]];
        let record = &self.st.records[col.pieces[0].0];
        let x = [record.x, record.y];
        // The row may be one of the other half: the nearest one counts.
        let off = |p: &Pass| dist(p.from, x).min(dist(p.to, x));
        let near = (col.passes.iter()).min_by(|p, q| off(p).total_cmp(&off(q)));
        if let Some(m) = near.map(|p| between(p.from, p.to, 0.5)) {
            if dist(m, p) > self.fc.start_on_the_way && dist(m, q) > self.fc.start_on_the_way {
                ways.extend([[m, p], [m, q]]);
            }
        }
        // The order of the original first.
        if dist(x, q) < dist(x, p) {
            ways.swap(0, 1);
        }
        // As the file keeps them: a restart from shapes.json is the same.
        let r4 = |v: f64| (v * 1e4).round() / 1e4;
        for p in ways.iter_mut().flatten() {
            *p = p.map(r4);
        }
        ways
    }
}

/// A border, or a long column on its own, whose width does not change, is a
/// line with that width (D10). Its stitches must lie square to it, as the
/// editor sews a line.
fn line(col: &Column, f: &fit::SatinFit, alone: bool, fc: &fit::FitConfig) -> Option<Line> {
    let mut widths: Vec<f64> = col.passes.iter().map(Pass::width).collect();
    widths.sort_by(f64::total_cmp);
    let n = widths.len();
    let width = widths[n / 2];
    let middle: Vec<Point> = (col.passes.iter())
        .map(|p| between(p.from, p.to, 0.5))
        .collect();
    let long = length(&middle) >= fc.line_length * width;
    if !(alone && long) {
        return None;
    }
    // Nine rows in ten: at the corners a row is longer, in a turn it may be
    // a short stitch.
    let spread = (widths[n - 1 - n / 20] - width).max(width - widths[n / 20]);
    if spread > fc.line_width.max(fc.line_width_share * width) {
        return None;
    }
    let square = |i: &usize| {
        let (a, b) = (middle[i.saturating_sub(4)], middle[(i + 4).min(n - 1)]);
        let p = &col.passes[*i];
        (orientation_diff(orientation(a, b), orientation(p.from, p.to)) - 90.0).abs()
            <= fc.line_square
    };
    let ends = f.closed || [0, n - 1].iter().all(square);
    if !ends || 10 * (0..n).filter(square).count() < 8 * n {
        return None;
    }
    // Halfway between the two rails, curve by curve.
    let [a, b] = &f.paths;
    let k = a.nodes.len();
    let third = |s: &SubPath, i: usize, j: usize, out: bool| -> Point {
        let (p, q) = (&s.nodes[i], &s.nodes[j]);
        let h = if out { p.o } else { q.i };
        h.unwrap_or_else(|| between(p.p, q.p, if out { 1.0 / 3.0 } else { 2.0 / 3.0 }))
    };
    let curve = |i: usize, j: usize| {
        let h = |s: &SubPath| s.nodes[i].o.is_some() || s.nodes[j].i.is_some();
        h(a) || h(b)
    };
    let mut nodes: Vec<Node> = (0..k)
        .map(|i| Node::at(between(a.nodes[i].p, b.nodes[i].p, 0.5)))
        .collect();
    let last = if f.closed { k } else { k - 1 };
    for i in 0..last {
        let j = (i + 1) % k;
        if curve(i, j) {
            nodes[i].o = Some(between(third(a, i, j, true), third(b, i, j, true), 0.5));
            nodes[j].i = Some(between(third(a, i, j, false), third(b, i, j, false), 0.5));
        }
    }
    let path = SubPath {
        closed: f.closed,
        nodes,
        extra: Map::new(),
    };
    Some(Line {
        path,
        width,
        spread,
        method: None,
        spacing: None,
        swapped: None,
    })
}

fn deviation(mean: f64, max: f64) -> Deviation {
    let r6 = |x: f64| (x * 1e6).round() / 1e6;
    Deviation {
        mean: r6(mean),
        max: r6(max),
    }
}

/// The records of a cover shared among its columns: those of its passes, and
/// what no column took with the column sewn before (or after) it.
fn owners(records: &[Range], cols: &[&Column]) -> Vec<Vec<Range>> {
    let mut owner: BTreeMap<usize, Option<usize>> = (records.iter())
        .flat_map(|r| r.0..=r.1)
        .map(|i| (i, None))
        .collect();
    for (k, c) in cols.iter().enumerate() {
        for i in c.passes.iter().flat_map(|p| p.records.0..=p.records.1) {
            if let Some(o) = owner.get_mut(&i) {
                o.get_or_insert(k);
            }
        }
    }
    let mut last = owner.values().find_map(|o| *o).unwrap_or(0);
    let mut out: Vec<Vec<Range>> = vec![Vec::new(); cols.len()];
    for (i, o) in owner {
        last = o.unwrap_or(last);
        match out[last].last_mut() {
            Some(r) if r.1 + 1 == i => r.1 = i,
            _ => out[last].push(Range(i, i)),
        }
    }
    out
}

/// Gives the layers that are not covers to the shapes of their run.
fn absorb(st: &Stitches, run: &[ClassifiedLayer], found: &mut [Shape]) {
    let taken: Vec<String> = found.iter().flat_map(|s| s.cover.clone()).collect();
    let end = found.len() - 1;
    for l in run.iter().filter(|l| !taken.contains(&l.id)) {
        let before = found.iter().rposition(|s| first(s) < l.records.0);
        let after = found.iter().position(|s| first(s) > l.records.0);
        let at = match l.class {
            LayerClass::Tie => match l.tie.as_ref().map(|t| t.at) {
                Some(TieAt::End) => end,
                _ => 0,
            },
            LayerClass::Underlay => {
                let of = (l.underlay.as_ref())
                    .and_then(|u| u.get("of"))
                    .and_then(Value::as_str);
                let cover = |id: &str| {
                    let l = run.iter().find(|l| l.id == id)?;
                    l.extra.get("cover").cloned()
                };
                let cover = of.and_then(cover);
                let same = |s: &Shape| {
                    let layer = run.iter().find(|l| l.id == s.cover[0]);
                    cover.is_some() && layer.and_then(|l| l.extra.get("cover")) == cover.as_ref()
                };
                nearest(st, l.records, found, same).or(after).unwrap_or(end)
            }
            _ => before.unwrap_or(0),
        };
        found[at].absorbed.push(l.id.clone());
        if let Geometry::Manual { points: all } = &mut found[at].geometry {
            // A manual keeps every penetration, in order.
            let own = |id: &String| run.iter().find(|l| l.id == *id).map(|l| l.records);
            let s = &found[at].absorbed;
            let mut ranges: Vec<Range> = s.iter().filter_map(own).collect();
            ranges.extend(found[at].records.iter().flatten().copied());
            ranges.sort();
            *all = ranges.iter().flat_map(|r| points(st, *r)).collect();
        }
    }
}

/// The shape, among those `same` accepts, that the stitches of `records` are
/// nearest to.
fn nearest(
    st: &Stitches,
    records: Range,
    found: &[Shape],
    same: impl Fn(&Shape) -> bool,
) -> Option<usize> {
    let under = points(st, records);
    let far = |s: &Shape| -> f64 {
        let Geometry::Satin { rails } = &s.geometry else {
            return 0.0;
        };
        let middle: Vec<Point> = (rails[0].iter().zip(&rails[1]))
            .map(|(a, b)| between(*a, *b, 0.5))
            .collect();
        let to = |p: &Point| {
            (middle.windows(2))
                .map(|w| point_segment(*p, w[0], w[1]).0)
                .fold(f64::INFINITY, f64::min)
        };
        under.iter().map(to).sum()
    };
    (0..found.len())
        .filter(|&k| same(&found[k]))
        .map(|k| (k, far(&found[k])))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|x| x.0)
}
