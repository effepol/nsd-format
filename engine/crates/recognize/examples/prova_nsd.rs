//! A trial `.nsd` from the new way (regions, covers, columns, rails), before
//! the chain moves to it: `prova_nsd disegno.dst out.nsd [name] [mezzo]`.
//! Satins between two rails with their underlay switched on, fills by their outline,
//! visible running lines. For the boards and the machine tests of M3B only.

use nsd_rec_classify::covers::{covers, Kind, Role, Underlay};
use nsd_rec_model::*;
use nsd_rec_params::params;
use nsd_rec_shape::columns::{columns, Pass};
use nsd_rec_shape::fit::fit_satin;
use nsd_rec_shape::geom::{dist, douglas_peucker};
use nsd_rec_shape::outline::region_outlines;
use nsd_rec_shape::{fit_config, points};
use serde_json::{json, Map, Value};

/// What an object is, besides what `params` finds.
enum What {
    Satin(Vec<Underlay>),
    Fill {
        paths: Vec<SubPath>,
        stitch: Map<String, Value>,
    },
    Line,
}

struct Item {
    first: usize,
    layer: ClassifiedLayer,
    shape: Shape,
    what: What,
    /// Where it can begin and end, the order of the original first.
    ways: Vec<[Point; 2]>,
    /// Stretches of its stitches: what it covers.
    cloth: Vec<(Point, Point)>,
}

fn layer(id: &str, run: &str, records: Range, class: LayerClass) -> ClassifiedLayer {
    serde_json::from_value(json!({
        "id": id, "run": run, "records": records, "class": class,
        "confidence": 1.0, "candidates": [],
    }))
    .expect("a layer")
}

fn shape(id: &str, run: &str, kind: ShapeKind, geometry: Geometry) -> Shape {
    Shape {
        id: format!("s-{id}"),
        run: run.to_owned(),
        kind,
        cover: vec![id.to_owned()],
        absorbed: Vec::new(),
        geometry,
        paths: None,
        tolerance: None,
        deviation: None,
        extra: Map::new(),
    }
}

fn round(x: f64, step: f64) -> f64 {
    ((x / step).round() * step * 1e6).round() / 1e6
}

/// A tatami with the direction, the rows and the stitch length of the region.
fn fill(st: &Stitches, region: &Region, records: &[Range], underlay: bool) -> What {
    let (mut x, mut y) = (0.0, 0.0);
    for f in &region.field {
        let a = 2.0 * f[2].to_radians();
        x += a.cos();
        y += a.sin();
    }
    let angle = (y.atan2(x).to_degrees() / 2.0).rem_euclid(180.0);
    let mut lens: Vec<f64> = Vec::new();
    for r in records {
        let p = points(st, *r);
        lens.extend(p.windows(2).map(|w| dist(w[0], w[1])));
    }
    lens.sort_by(f64::total_cmp);
    let longest = lens.get(lens.len() * 9 / 10).copied().unwrap_or(4.0);
    let rows = round(1.0 / region.density.max(0.5), 0.01).clamp(0.2, 2.0);
    let mut s = Map::new();
    s.insert("type".into(), "fill".into());
    s.insert("method".into(), "tatami".into());
    s.insert("angle".into(), round(angle, 1.0).into());
    s.insert("rowSpacing".into(), rows.into());
    let longest = round(longest, 0.1).clamp(1.0, 7.0);
    s.insert("maxStitchLength".into(), longest.into());
    s.insert("pullComp".into(), 0.into());
    s.insert("underlay".into(), underlay.into());
    let outlines = region_outlines(st, region, true);
    What::Fill {
        paths: outlines.into_iter().map(|o| o.path).collect(),
        stitch: s,
    }
}

fn between(a: Point, b: Point, t: f64) -> Point {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

/// Beginning this far from an end, the editor can end on the way, mm.
const OFF_THE_END: f64 = 1.3;

/// Side of a cell, how far from an edge a thread is hidden, how much of a way
/// may stay uncovered (the two edges it crosses), mm.
const CELL: f64 = 0.25;
const MARGIN: f64 = 0.4;
const SHOWN: f64 = 2.0;

/// For every cell the last object sewn over it: a thread laid before that
/// object is hidden there.
struct Cloth {
    low: Point,
    size: [usize; 2],
    last: Vec<usize>,
}

impl Cloth {
    fn new(items: &[Item]) -> Cloth {
        let all = || items.iter().flat_map(|i| i.cloth.iter());
        let all = all().flat_map(|(a, b)| [*a, *b]);
        let all: Vec<Point> = all
            .chain(items.iter().flat_map(|i| i.ways.iter().copied().flatten()))
            .collect();
        let low = |d: usize| all.iter().map(|p| p[d]).fold(f64::INFINITY, f64::min) - 3.0;
        let high = |d: usize| all.iter().map(|p| p[d]).fold(f64::NEG_INFINITY, f64::max) + 3.0;
        let low_ = [low(0), low(1)];
        let size = [0, 1].map(|d| ((high(d) - low_[d]) / CELL) as usize + 1);
        let mut c = Cloth {
            low: low_,
            size,
            last: vec![0; size[0] * size[1]],
        };
        for (k, i) in items.iter().enumerate() {
            for (a, b) in &i.cloth {
                let l = dist(*a, *b);
                let inner = if matches!(i.what, What::Satin(_)) {
                    MARGIN
                } else {
                    0.0
                };
                if l <= 2.0 * inner {
                    continue;
                }
                let n = (l / (CELL / 2.0)) as usize + 1;
                for t in 0..=n {
                    let d = inner + (l - 2.0 * inner) * t as f64 / n as f64;
                    let p = between(*a, *b, d / l);
                    let (x, y) = c.cell(p);
                    for at in [(x, y), (x + 1, y), (x, y + 1)] {
                        let at = c.at(at);
                        c.last[at] = k + 1;
                    }
                }
            }
        }
        c
    }

    fn cell(&self, p: Point) -> (usize, usize) {
        let d = |d: usize| ((p[d] - self.low[d]) / CELL) as usize;
        (d(0), d(1))
    }

    fn at(&self, (x, y): (usize, usize)) -> usize {
        y * self.size[0] + x
    }

    /// Length of the straight way that would be seen when object `k` (and
    /// what comes after) is sewn.
    fn shown(&self, a: Point, b: Point, k: usize) -> f64 {
        let l = dist(a, b);
        let n = (l / CELL) as usize + 1;
        let seen = (0..=n).filter(|t| {
            let p = between(a, b, *t as f64 / n as f64);
            self.last[self.at(self.cell(p))] <= k
        });
        seen.count() as f64 * l / (n + 1) as f64
    }

    /// The way from `a` to `b` under what is sewn from object `k` on: its two
    /// ends if it can be straight, None if there is none.
    fn way(&self, a: Point, b: Point, k: usize) -> Option<Vec<Point>> {
        if self.shown(a, b, k) <= SHOWN {
            return Some(vec![a, b]);
        }
        let (from, to) = (self.at(self.cell(a)), self.at(self.cell(b)));
        let mut cost: std::collections::HashMap<usize, (u32, usize)> =
            std::collections::HashMap::new();
        let mut open = std::collections::BinaryHeap::new();
        cost.insert(from, (0, from));
        open.push(std::cmp::Reverse((0_u32, from)));
        // Hundredths of a cell; a cell in sight counts ten.
        let most = 100 * ((8.0 * dist(a, b) + 40.0) / CELL) as u32;
        while let Some(std::cmp::Reverse((c, at))) = open.pop() {
            if at == to || c > most {
                break;
            }
            if c > cost[&at].0 {
                continue;
            }
            let (x, y) = (at % self.size[0], at / self.size[0]);
            for (dx, dy) in [
                (-1_i64, 0_i64),
                (1, 0),
                (0, -1),
                (0, 1),
                (-1, -1),
                (1, -1),
                (-1, 1),
                (1, 1),
            ] {
                let (nx, ny) = (x as i64 + dx, y as i64 + dy);
                if nx < 0 || ny < 0 || nx >= self.size[0] as i64 || ny >= self.size[1] as i64 {
                    continue;
                }
                let next = self.at((nx as usize, ny as usize));
                let step = if dx != 0 && dy != 0 { 141 } else { 100 };
                let next_cost = c + if self.last[next] > k { step } else { 10 * step };
                if cost.get(&next).is_none_or(|old| next_cost < old.0) {
                    cost.insert(next, (next_cost, at));
                    open.push(std::cmp::Reverse((next_cost, next)));
                }
            }
        }
        cost.get(&to)?;
        let mut way = vec![b];
        let mut at = to;
        while at != from {
            at = cost[&at].1;
            let (x, y) = (at % self.size[0], at / self.size[0]);
            way.push([
                self.low[0] + (x as f64 + 0.5) * CELL,
                self.low[1] + (y as f64 + 0.5) * CELL,
            ]);
        }
        *way.last_mut().expect("a point") = a;
        way.reverse();
        let way: Vec<Point> = douglas_peucker(&way, 0.3).iter().map(|&i| way[i]).collect();
        let shown: f64 = way.windows(2).map(|w| self.shown(w[0], w[1], k)).sum();
        (shown <= SHOWN).then_some(way)
    }
}

/// Which of its ways every object takes: the fewest cuts, then the shortest
/// travels, then the order of the original.
fn directions(items: &[Item], cloth: &Cloth) -> Vec<usize> {
    let mut out = vec![0; items.len()];
    let mut k = 0;
    while k < items.len() {
        let same = |i: &&Item| i.layer.run == items[k].layer.run;
        let n = items[k..].iter().take_while(same).count();
        // For every way: what it costs up to here, the way of the one before.
        let mut best: Vec<Vec<(f64, usize)>> = Vec::new();
        for i in k..k + n {
            let row = (items[i].ways.iter().enumerate()).map(|(t, way)| {
                let own = [0.0, 0.5, 1.0, 1.5, 2.0, 2.5][t];
                let Some(before) = best.last() else {
                    return (own, 0);
                };
                let costs = before.iter().enumerate().map(|(u, b)| {
                    let a = items[i - 1].ways[u][1];
                    let cost = cloth.way(a, way[0], i).map_or(100.0, |w| {
                        0.1 * w.windows(2).map(|w| dist(w[0], w[1])).sum::<f64>()
                    });
                    (b.0 + own + cost, u)
                });
                costs.fold((f64::INFINITY, 0), |m, c| if c.0 < m.0 { c } else { m })
            });
            let row = row.collect();
            best.push(row);
        }
        let ends = best[n - 1].iter().enumerate();
        let mut t = ends.fold(0, |m, (t, c)| if c.0 < best[n - 1][m].0 { t } else { m });
        for i in (0..n).rev() {
            out[k + i] = t;
            t = best[i][t].1;
        }
        k += n;
    }
    out
}

/// A running line from one object to the next, under what is sewn after it.
fn travel(one: &Object, way: &[Point], n: usize) -> Object {
    let mut o = one.clone();
    o.id = format!("p{n}");
    o.paths = vec![SubPath {
        closed: false,
        nodes: way.iter().map(|p| Node::at(*p)).collect(),
        extra: Map::new(),
    }];
    o.stitch = Map::new();
    o.stitch.insert("type".into(), "running".into());
    o.stitch.insert("length".into(), 2.5.into());
    o.ties = "none".to_owned();
    o.lock = None;
    o.link = Some("join".to_owned());
    o.trim_after = None;
    o.nova = None;
    "link".clone_into(&mut o.recognition.recognized);
    "running".clone_into(&mut o.recognition.equivalent);
    o.recognition.approximations.clear();
    o
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let midway = args.get(3).is_some_and(|a| a == "mezzo");
    let cfg = Config::default();
    let bytes = std::fs::read(&args[0]).expect("DST leggibile");
    let name = args.get(2).map_or("disegno.dst", String::as_str);
    let st = nsd_rec_read_dst::read_dst(&bytes, name, &cfg.read).expect("DST valido");
    let rg = nsd_rec_segment::regions(&st, &cfg.coverage);
    let found = covers(&st, &rg, &cfg);
    let fc = fit_config(&cfg.shape);
    let regions: Vec<&Region> = (rg.blocks.iter())
        .flat_map(|b| b.runs.iter().flat_map(|r| r.regions.iter()))
        .collect();

    let mut items: Vec<Item> = Vec::new();
    for c in &found.covers {
        if c.kind == Kind::Fill {
            let region = regions.iter().find(|r| r.id == c.region).expect("region");
            let points = points(&st, c.records[0]);
            items.push(Item {
                first: c.records[0].0,
                layer: layer(&c.id, &c.run, c.records[0], LayerClass::Fill),
                shape: shape(
                    &c.id,
                    &c.run,
                    ShapeKind::Manual,
                    Geometry::Manual {
                        points: points.clone(),
                    },
                ),
                what: fill(&st, region, &c.records, !c.underlay.is_empty()),
                ways: vec![[points[0], points[points.len() - 1]]],
                cloth: (c.records.iter())
                    .flat_map(|r| {
                        let p = nsd_rec_shape::points(&st, *r);
                        p.windows(2).map(|w| (w[0], w[1])).collect::<Vec<_>>()
                    })
                    .collect(),
            });
            continue;
        }
        let cols = columns(&st, &c.records, cfg.coverage.direction_break);
        for (k, col) in cols.into_iter().enumerate() {
            if col.underlay || col.passes.len() < 6 {
                continue;
            }
            let (a, b) = col.rails();
            let f = fit_satin(&a, &b, &fc);
            let id = format!("{}.c{}", c.id, k + 1);
            // The longest piece says spacing and split.
            let longest = col.pieces.iter().max_by_key(|r| r.1 - r.0);
            let records = *longest.expect("a piece");
            let rails = vec![
                f.rungs.iter().map(|&r| f.a[r]).collect(),
                f.rungs.iter().map(|&r| f.b[r]).collect(),
            ];
            let mut s = shape(&id, &c.run, ShapeKind::Satin, Geometry::Satin { rails });
            s.paths = Some(f.paths.to_vec());
            let cap = |last: bool| {
                let ends = f.paths.iter().filter_map(|p| {
                    let n = if last {
                        p.nodes.last()
                    } else {
                        p.nodes.first()
                    };
                    n.map(|n| n.p)
                });
                let ends: Vec<Point> = ends.collect();
                between(ends[0], ends[ends.len() - 1], 0.5)
            };
            // A ring ends where it begins.
            let (p, q) = (cap(false), cap(!f.closed));
            let mut ways = vec![[p, q], [q, p]];
            // A column sewn in two halves begins on its way: the editor goes
            // to an end under it. The original also ends on its way, over the
            // stem that comes next (serifs of 612): the editor does it only
            // when it begins off the end too (cli-v0.5.0), so this is a trial
            // until it ends there from an end as well.
            // The row may be one of the other half: the nearest one counts.
            let pass = |record: usize| {
                let x = [st.records[record].x, st.records[record].y];
                let off = |p: &Pass| dist(p.from, x).min(dist(p.to, x));
                let near = (col.passes.iter()).min_by(|p, q| off(p).total_cmp(&off(q)));
                near.map(|p| between(p.from, p.to, 0.5))
            };
            let inside = |m: &Point| dist(*m, p) > 1.5 && dist(*m, q) > 1.5;
            if midway {
                let last = col.pieces[col.pieces.len() - 1].1;
                if let Some(m) = pass(last).filter(inside) {
                    let off = |last: bool| {
                        let rows = col.passes.iter().map(|p| between(p.from, p.to, 0.5));
                        let rows: Vec<Point> = rows.collect();
                        let c = if last { q } else { p };
                        let far = |x: &&Point| (dist(**x, c) - OFF_THE_END).abs();
                        let near = rows.iter().min_by(|a, b| far(a).total_cmp(&far(b)));
                        near.copied().unwrap_or(c)
                    };
                    ways.extend([[off(false), m], [off(true), m]]);
                }
            }
            if let Some(m) = pass(col.pieces[0].0).filter(inside) {
                ways.extend([[m, p], [m, q]]);
            }
            let cloth = a.iter().copied().zip(b.iter().copied()).collect();
            items.push(Item {
                first: col.pieces[0].0,
                layer: layer(&id, &c.run, records, LayerClass::Satin),
                shape: s,
                what: What::Satin(c.underlay.clone()),
                ways,
                cloth,
            });
        }
    }
    for (k, s) in found.service.iter().enumerate() {
        let p = points(&st, s.records);
        if s.role != Role::Running || p.len() < 3 {
            continue;
        }
        let polyline = douglas_peucker(&p, 0.1).iter().map(|&i| p[i]).collect();
        let id = format!("{}.l{}", s.run, k + 1);
        let line = Geometry::Running {
            polyline,
            closed: false,
        };
        items.push(Item {
            first: s.records.0,
            layer: layer(&id, &s.run, s.records, LayerClass::Running),
            shape: shape(&id, &s.run, ShapeKind::Running, line),
            what: What::Line,
            ways: vec![[p[0], p[p.len() - 1]], [p[p.len() - 1], p[0]]],
            cloth: Vec::new(),
        });
    }
    items.sort_by_key(|i| i.first);

    let segments = nsd_rec_segment::segment(&st, &cfg.segment);
    let mut cl = nsd_rec_classify::classify(&st, &segments, &cfg.classify);
    let mut sh = nsd_rec_shape::shapes(&st, &cl, &cfg.shape);
    cl.layers = items.iter().map(|i| i.layer.clone()).collect();
    sh.shapes = items.iter().map(|i| i.shape.clone()).collect();
    let mut ob = params(&st, &cl, &sh, &cfg.params);
    assert_eq!(ob.objects.len(), items.len());
    for (o, i) in ob.objects.iter_mut().zip(&items) {
        o.ties = "both".to_owned();
        match &i.what {
            What::Satin(under) => {
                let on = |u: Underlay| Value::from(under.contains(&u));
                let s = &mut o.stitch;
                s.insert("centerWalk".into(), on(Underlay::Center));
                s.insert("contourUnderlay".into(), on(Underlay::Contour));
                s.insert("zigzagUnderlay".into(), on(Underlay::Zigzag));
                // The fans have short stitches, as sewn.
                s.remove("shortStitchInset");
            }
            What::Fill { paths, stitch } => {
                o.paths.clone_from(paths);
                o.stitch.clone_from(stitch);
                "fill".clone_into(&mut o.recognition.equivalent);
                o.recognition.approximations.clear();
            }
            What::Line => {}
        }
    }
    let cloth = Cloth::new(&items);
    let chosen = directions(&items, &cloth);
    let caps = |k: usize| items[k].ways[chosen[k]];
    let mut objects: Vec<Object> = Vec::new();
    let mut ends: Vec<Option<[Point; 2]>> = Vec::new();
    let (mut joins, mut walks, mut trims) = (0, 0, 0);
    for (k, o) in std::mem::take(&mut ob.objects).into_iter().enumerate() {
        if k > 0 && items[k].layer.run == items[k - 1].layer.run {
            let one = objects.last_mut().expect("an object");
            match cloth.way(caps(k - 1)[1], caps(k)[0], k) {
                Some(way) => {
                    // The needle comes out at a corner of the last row: the
                    // straight way must be hidden from there too.
                    let near = |r: &&(Point, Point)| dist(between(r.0, r.1, 0.5), caps(k - 1)[1]);
                    let row = (items[k - 1].cloth.iter())
                        .min_by(|a, b| near(a).total_cmp(&near(b)))
                        .filter(|_| matches!(items[k - 1].what, What::Satin(_)));
                    let straight = way.len() == 2
                        && row.is_none_or(|(p, q)| {
                            [p, q].iter().all(|c| cloth.shown(**c, way[1], k) <= SHOWN)
                        });
                    one.link = Some("join".to_owned());
                    one.trim_after = None;
                    if !straight {
                        let walk = travel(one, &way, walks + 1);
                        objects.push(walk);
                        ends.push(None);
                        walks += 1;
                    }
                    joins += 1;
                }
                None => {
                    one.link = None;
                    one.trim_after = Some(true);
                    trims += 1;
                }
            }
        }
        objects.push(o);
        ends.push(Some(caps(k)));
    }
    ob.objects = objects;
    let out = nsd_rec_write_nsd::write_nsd(&st, &ob, &cfg).expect("NSD scritto");
    // Where every object begins and ends: the editor does not turn it then.
    let mut doc: Value = serde_json::from_slice(&out).expect("JSON");
    let origin: Point = serde_json::from_value(doc["options"]["origin"].clone()).expect("origin");
    let list = doc["objects"].as_array_mut().expect("objects");
    for (o, ends) in list.iter_mut().zip(&ends) {
        for (key, p) in ["start", "end"].iter().zip(ends.iter().flatten()) {
            o[key] = json!([
                round(p[0] + origin[0], 0.0001),
                round(p[1] + origin[1], 0.0001)
            ]);
        }
    }
    std::fs::write(&args[1], to_json_bytes(&doc)).expect("file scritto");
    println!(
        "{} oggetti, {joins} uniti ({walks} con un passaggio sotto), {trims} tagli in più",
        items.len()
    );
}
