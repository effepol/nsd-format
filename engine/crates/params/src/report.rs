//! What was lost or decided on the way, object by object (CONTRATTO.md
//! §2.7), and the corners of a satin (§2.5, D11).

use std::collections::BTreeMap;

use nsd_rec_model::{
    Approximation, ClassifiedLayer, LayerClass, Point, Shape, ShapeKind, Stitches, SubPath, TieAt,
};
use nsd_rec_shape::geom::{self, dist};
use serde_json::Value;

use crate::sides::sampled;

/// Service stitches that became no parameter.
pub const SERVICE_DROPPED: &str = "service.dropped";
/// How large the tie of the original was: the style is kept, not the size.
pub const TIE_SIZE: &str = "tie.sizeNotKept";
/// How the underlay of the original was sewn: its kind is kept, not that.
pub const UNDERLAY_SIZE: &str = "underlay.sizeNotKept";
/// An underlay under more than one cover or column, given to each.
pub const MULTI_COVER: &str = "underlay.multiCover";
/// A variety that was not recognised: no parameter says it (D9).
pub const VARIETY_GENERIC: &str = "variety.generic";
/// A corner put where it was drawn, beyond the rounding (D11).
pub const CORNER_RECONSTRUCTED: &str = "corner.reconstructed";
/// A corner whose style is not clear: `cornerStyle` is not written.
pub const CORNER_STYLE_UNKNOWN: &str = "corner.styleUnknown";

/// A turn from which a corner is sharp, degrees (as the editor, **[D]**).
pub(crate) const SHARP: f64 = 30.0;

/// The paths as the file keeps them: a restart from `shapes.json` sees the
/// same.
pub fn kept(paths: &[SubPath]) -> Vec<SubPath> {
    let r6 = |p: Point| p.map(|v| (v * 1e6).round() / 1e6);
    let mut out = paths.to_vec();
    for n in out.iter_mut().flat_map(|p| &mut p.nodes) {
        (n.p, n.i, n.o) = (r6(n.p), n.i.map(r6), n.o.map(r6));
    }
    out
}

/// Nodes this near are one vertex, mm: the rungs of a fan end on the inner
/// vertex a step or two of the DST from each other.
const SAME: f64 = 0.3;

/// A vertex of an edge.
pub(crate) struct Vertex {
    /// Its nodes, first and last.
    pub nodes: (usize, usize),
    pub at: Point,
    /// Signed turn, degrees; 0 at the ends of an open edge.
    pub turn: f64,
}

/// The vertices of `path`, nodes in the same place taken as one.
pub(crate) fn vertices(path: &SubPath) -> Vec<Vertex> {
    let p = &path.nodes;
    let mut groups: Vec<(usize, usize)> = Vec::new();
    for i in 0..p.len() {
        match groups.last_mut() {
            Some(g) if dist(p[g.0].p, p[i].p) <= SAME => g.1 = i,
            _ => groups.push((i, i)),
        }
    }
    let n = groups.len();
    // From `from` the first of the points that is far enough to say a way.
    let way = |from: Point, to: [Option<Point>; 3]| {
        let far = to.into_iter().flatten().find(|q| dist(from, *q) > SAME)?;
        let l = dist(from, far);
        Some([(far[0] - from[0]) / l, (far[1] - from[1]) / l])
    };
    (groups.iter().enumerate())
        .map(|(k, &(i, j))| {
            let before = (k > 0 || path.closed).then(|| &p[groups[(k + n - 1) % n].1]);
            let after = (k + 1 < n || path.closed).then(|| &p[groups[(k + 1) % n].0]);
            let a = before.and_then(|q| way(p[i].p, [p[i].i, q.o, Some(q.p)]));
            let b = after.and_then(|q| way(p[j].p, [p[j].o, q.i, Some(q.p)]));
            let turn = a.zip(b).map_or(0.0, |(a, b)| {
                let a = [-a[0], -a[1]];
                libm::atan2(a[0] * b[1] - a[1] * b[0], a[0] * b[0] + a[1] * b[1]).to_degrees()
            });
            Vertex {
                nodes: (i, j),
                at: p[(i + j) / 2].p,
                turn,
            }
        })
        .collect()
}

/// A corner whose two vertices do not face each other.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Apart {
    /// How far along the outer edge its vertex is from the row of the inner
    /// one, and how far it may be in a normal corner, mm.
    pub by: f64,
    pub normal: f64,
    /// Turn of the two edges, degrees, and where the outer one turns.
    pub turn: f64,
    pub at: Point,
}

/// The corners of a satin that is one column whose style is not clear. The
/// stitches go around a corner, so it is `normal` (**[D]**): a direction line
/// joins the two vertices, or the outer edge turns after the inner one by no
/// more than the square of the corner, `width · tan(turn / 2)`. The other
/// styles cut the column in two or make its arms overlap: they are in the
/// group. Farther apart than that, within twice the width, the two turns may
/// be a corner or two things: not clear. Where the column goes on straight,
/// as under a serif, there is no corner.
pub fn unclear_corners(paths: &[SubPath]) -> Vec<Apart> {
    let [a, b] = paths else {
        return Vec::new();
    };
    if a.nodes.len() != b.nodes.len() {
        return Vec::new();
    }
    let sharp = |p: &SubPath| -> Vec<Vertex> {
        let all = vertices(p).into_iter();
        all.filter(|v| v.turn.abs() >= SHARP).collect()
    };
    let (va, vb) = (sharp(a), sharp(b));
    let together = |x: &Vertex, y: &Vertex| (x.turn > 0.0) == (y.turn > 0.0);
    let joined =
        |x: &Vertex, y: &Vertex| together(x, y) && x.nodes.0 <= y.nodes.1 && y.nodes.0 <= x.nodes.1;
    // Along an edge between the nearest of two spans of nodes.
    let along = |p: &SubPath, x: (usize, usize), y: (usize, usize)| -> f64 {
        let (s, e) = if x.1 < y.0 { (x.1, y.0) } else { (y.1, x.0) };
        if s >= e {
            return 0.0;
        }
        let one = |w: usize| dist(p.nodes[w].p, p.nodes[w + 1].p);
        (s..e).map(one).sum()
    };
    let width = |x: &Vertex| {
        let rows = (x.nodes.0..=x.nodes.1).map(|i| dist(a.nodes[i].p, b.nodes[i].p));
        rows.fold(f64::INFINITY, f64::min)
    };
    // How much the column itself turns from before node `lo` to after `hi`.
    let n = a.nodes.len();
    let sub = |p: Point, q: Point| [p[0] - q[0], p[1] - q[1]];
    let mid = |i: usize| {
        let (p, q) = (a.nodes[i].p, b.nodes[i].p);
        [0.5 * (p[0] + q[0]), 0.5 * (p[1] + q[1])]
    };
    let bend = |lo: usize, hi: usize| {
        let mut before = (1..n).map(|k| (lo + n - k) % n).map(mid);
        let mut after = (1..n).map(|k| (hi + k) % n).map(mid);
        let p = before.find(|p| dist(*p, mid(lo)) > SAME)?;
        let q = after.find(|q| dist(*q, mid(hi)) > SAME)?;
        let (u, v) = (sub(mid(lo), p), sub(q, mid(hi)));
        let cross = u[0] * v[1] - u[1] * v[0];
        Some(libm::atan2(cross, u[0] * v[0] + u[1] * v[1]).to_degrees())
    };
    // Two by two, the nearest first, whichever edge is the first one.
    let free_a = va.iter().filter(|x| !vb.iter().any(|y| joined(x, y)));
    let free_b: Vec<&Vertex> = (vb.iter())
        .filter(|y| !va.iter().any(|x| joined(x, y)))
        .collect();
    let mut pairs: Vec<(f64, &Vertex, &Vertex)> = free_a
        .flat_map(|x| free_b.iter().map(move |y| (x, *y)))
        .filter(|(x, y)| together(x, y))
        .map(|(x, y)| {
            // The outer edge is the longer one between the two rows.
            let by = along(a, x.nodes, y.nodes).max(along(b, x.nodes, y.nodes));
            (by, x, y)
        })
        .collect();
    pairs.sort_by(|p, q| p.0.total_cmp(&q.0));
    let mut used: Vec<(usize, usize)> = Vec::new();
    let mut out = Vec::new();
    for (by, x, y) in pairs {
        if used.iter().any(|u| u.0 == x.nodes.0 || u.1 == y.nodes.0) {
            continue;
        }
        used.push((x.nodes.0, y.nodes.0));
        let (lo, hi) = (x.nodes.0.min(y.nodes.0), x.nodes.1.max(y.nodes.1));
        if bend(lo, hi).is_some_and(|t| t.abs() < 0.5 * SHARP) {
            continue;
        }
        // A blunt tip splits its turn in two: the sharper vertex says it.
        let (w, turn) = (width(x).min(width(y)), x.turn.abs().max(y.turn.abs()));
        let normal = w * libm::tan(turn.min(150.0).to_radians() / 2.0) + SAME;
        if by > normal && by <= 2.0 * w {
            out.push(Apart {
                by,
                normal,
                turn,
                at: y.at,
            });
        }
    }
    out
}

/// The report of corners that are not clear: the farthest apart speaks.
pub fn style_unknown(corners: &[Apart]) -> Option<Approximation> {
    let worst = corners.iter().max_by(|p, q| p.by.total_cmp(&q.by))?;
    let mut a = Approximation::new(
        CORNER_STYLE_UNKNOWN,
        &format!(
            "Tipo d'angolo non chiaro, il campo non è scritto: i due bordi girano a {:.2} mm \
             l'uno dall'altro, in un angolo normale sarebbero al massimo {:.2} mm",
            worst.by, worst.normal
        ),
    );
    let r2 = |v: f64| (v * 100.0).round() / 100.0;
    a.extra.insert("corners".into(), corners.len().into());
    a.extra.insert("apart".into(), r2(worst.by).into());
    a.extra.insert("normal".into(), r2(worst.normal).into());
    Some(a)
}

/// The corners of `paths` that lie beyond the stitches: how many are more
/// than `far` from the nearest of `needles`, and the farthest, mm.
pub fn rebuilt(paths: &[SubPath], needles: &[Point], far: f64) -> Option<Approximation> {
    let mut found: Vec<(Point, f64)> = Vec::new();
    for v in paths.iter().flat_map(vertices) {
        if v.turn.abs() < SHARP || found.iter().any(|f| f.0 == v.at) {
            continue;
        }
        let off = needles.iter().map(|q| dist(*q, v.at));
        found.push((v.at, off.fold(f64::INFINITY, f64::min)));
    }
    found.retain(|f| f.1.is_finite() && f.1 > far);
    let most = found.iter().map(|f| f.1).fold(0.0, f64::max);
    (!found.is_empty()).then(|| {
        let mut a = Approximation::new(
            CORNER_RECONSTRUCTED,
            &format!(
                "Spigoli ricostruiti dove si incontrano i bordi: {}, al massimo a {most:.2} mm \
                 dal punto più vicino dell'originale",
                found.len()
            ),
        );
        let most = (most * 100.0).round() / 100.0;
        a.extra.insert("corners".into(), found.len().into());
        a.extra.insert("most".into(), most.into());
        a
    })
}

/// The stitches of the links among `absorbed`: the editor makes its own.
pub fn dropped(absorbed: &[&ClassifiedLayer]) -> Option<Approximation> {
    let links = absorbed.iter().filter(|l| l.class == LayerClass::Link);
    let records: usize = links.map(|l| l.records.1 - l.records.0 + 1).sum();
    (records > 0).then(|| {
        let mut a = Approximation::new(
            SERVICE_DROPPED,
            &format!(
                "Punti di collegamento non tradotti, il programma fa i suoi passaggi: \
                 {records} record"
            ),
        );
        a.extra.insert("records".into(), records.into());
        a
    })
}

/// The size of the ties of the original, which the file does not keep: only
/// their style (Signor Poletti, 23/12). `start` and `end`: the farthest
/// penetration from the anchor, where the path goes on, mm.
pub fn tie_size(st: &Stitches, absorbed: &[&ClassifiedLayer]) -> Option<Approximation> {
    let mut sizes: Vec<(&str, &str, f64)> = Vec::new();
    for l in absorbed {
        let Some(t) = &l.tie else { continue };
        let (from, to) = (l.records.0, l.records.1);
        let (key, name, anchor) = match t.at {
            TieAt::Start => ("start", "inizio", to),
            TieAt::End => ("end", "fine", from.saturating_sub(1)),
        };
        let at = |i: usize| [st.records[i].x, st.records[i].y];
        let far = (from..=to).map(|i| dist(at(i), at(anchor)));
        let size = (far.fold(0.0, f64::max) * 10.0).round() / 10.0;
        sizes.push((key, name, size));
    }
    if sizes.is_empty() {
        return None;
    }
    let said: Vec<String> = (sizes.iter())
        .map(|(_, name, size)| format!("{name} {size:.1} mm"))
        .collect();
    let mut a = Approximation::new(
        TIE_SIZE,
        &format!(
            "Grandezza della fermatura originale non conservata ({}): il file ne dice lo stile, \
             grandezza e posto li decide il programma",
            said.join(", ")
        ),
    );
    for (key, _, size) in sizes {
        a.extra.insert(key.into(), size.into());
    }
    Some(a)
}

/// How the underlay was sewn, which the file does not keep: only that it is
/// there and its kind (Signor Poletti, 23/12).
pub fn underlay_size(absorbed: &[&ClassifiedLayer]) -> Option<Approximation> {
    (absorbed.iter().any(|l| l.class == LayerClass::Underlay)).then(|| {
        Approximation::new(
            UNDERLAY_SIZE,
            "Misure del sottopunto originale non conservate (rientro, passo, lunghezza, angolo, \
             passate): il file ne dice il tipo, il programma lo rifà con le sue regole",
        )
    })
}

/// The scraps given to an object (shape chain): one or two penetrations that
/// lay no thread of their own.
pub fn scraps(shape: &Shape) -> Option<Approximation> {
    let all = shape.extra.get("scraps")?.as_array()?;
    let ranges: Vec<(u64, u64)> = (all.iter())
        .filter_map(|r| Some((r.get(0)?.as_u64()?, r.get(1)?.as_u64()?)))
        .collect();
    let records: u64 = ranges.iter().map(|r| r.1 - r.0 + 1).sum();
    let mut a = Approximation::new(
        SERVICE_DROPPED,
        &format!(
            "Penetrazioni isolate senza filo proprio (fra due tagli o fra salti), non \
             tradotte: {records} record"
        ),
    );
    a.extra.insert("records".into(), records.into());
    a.extra.insert("scraps".into(), Value::Array(all.clone()));
    Some(a)
}

/// The satin of a split column: its rows are cut in equal pieces. Where the
/// original cuts them elsewhere, by more than `beside`, its variety is lost.
pub fn split_variety(pts: &[Point], beside: f64) -> Option<Approximation> {
    let mut off: Vec<f64> = Vec::new();
    for c in geom::crossings(pts).iter().filter(|c| c.last > c.first + 1) {
        let (a, b) = (pts[c.first], pts[c.last]);
        let n = (c.last - c.first) as f64;
        for k in 1..c.last - c.first {
            let t = k as f64 / n;
            let even = [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])];
            off.push(dist(pts[c.first + k], even));
        }
    }
    off.sort_by(f64::total_cmp);
    let far = *off.get(off.len() * 4 / 5)?;
    (far > beside).then(|| {
        Approximation::new(
            VARIETY_GENERIC,
            &format!(
                "Varietà del satin spezzato non riconosciuta: righe divise in parti uguali, \
                 l'originale se ne scosta fino a {far:.1} mm"
            ),
        )
    })
}

/// For every shape, under how many covers or columns the most shared of its
/// underlays runs, itself counted.
pub fn shared_underlay(
    layers: &BTreeMap<&str, &ClassifiedLayer>,
    shapes: &[Shape],
    needles: impl Fn(&ClassifiedLayer) -> Vec<Point>,
) -> Vec<usize> {
    const ENOUGH: usize = 3;
    const PER_PIECE: usize = 8;
    let cover = |s: &Shape| {
        let l = s.cover.first().and_then(|id| layers.get(id.as_str()))?;
        l.extra.get("cover").cloned()
    };
    let covers: Vec<Option<Value>> = shapes.iter().map(cover).collect();
    let rings: Vec<Vec<Vec<Point>>> = (shapes.iter())
        .map(|s| {
            let paths = kept(s.paths.as_deref().unwrap_or_default());
            let all = paths.iter().filter(|p| p.nodes.len() > 1);
            let mut r: Vec<Vec<Point>> = all.map(|p| sampled(p, PER_PIECE)).collect();
            if let (ShapeKind::Satin, [a, b], Some([p, _])) =
                (s.kind, &mut r[..], s.paths.as_deref())
            {
                if !p.closed {
                    b.reverse();
                    let mut ring = std::mem::take(a);
                    ring.append(b);
                    r = vec![ring];
                }
            }
            r
        })
        .collect();
    let mut out = vec![1; shapes.len()];
    for l in layers.values().filter(|l| l.class == LayerClass::Underlay) {
        let Some(u) = l.underlay.as_ref() else {
            continue;
        };
        let also = u.get("alsoOf").and_then(Value::as_array);
        let named = (u.get("of").into_iter().chain(also.into_iter().flatten()))
            .filter_map(Value::as_str)
            .filter_map(|id| layers.get(id)?.extra.get("cover").cloned());
        let named: Vec<Value> = named.collect();
        let pts = needles(l);
        let held = |k: &usize| {
            let inside = |p: &&Point| rings[*k].iter().filter(|r| geom::inside(**p, r)).count() % 2;
            covers[*k].as_ref().is_some_and(|c| named.contains(c))
                && pts.iter().filter(|p| inside(p) == 1).count() >= ENOUGH
        };
        let over: Vec<usize> = (0..shapes.len()).filter(held).collect();
        for &k in &over {
            out[k] = out[k].max(over.len());
        }
    }
    out
}

/// The report of an underlay under `n` covers or columns.
pub fn multi_cover(n: usize) -> Approximation {
    Approximation::new(
        MULTI_COVER,
        &format!("Un sottopunto corre sotto {n} forme: è acceso in ognuna"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use nsd_rec_model::Node;

    fn path(p: &[Point]) -> SubPath {
        SubPath {
            closed: false,
            nodes: p.iter().map(|p| Node::at(*p)).collect(),
            extra: serde_json::Map::new(),
        }
    }

    /// An L 4 mm wide. Its corner is normal with a line from vertex to
    /// vertex, with the inner one repeated a step of the DST apart, and with
    /// square rungs only, where the outer edge turns 4 mm after the inner one.
    /// With the outer vertex 6 mm after it is not clear.
    #[test]
    fn corners_of_an_l() {
        let (o, i) = ([0.0, 0.0], [4.0, 4.0]);
        let none = |a: &[Point], b: &[Point]| unclear_corners(&[path(a), path(b)]).is_empty();
        let outer = [[0.0, 40.0], o, [40.0, 0.0]];
        assert!(none(&outer, &[[4.0, 40.0], i, [40.0, 4.0]]));
        let five = [[0.0, 40.0], [0.0, 4.0], o, [4.0, 0.0], [40.0, 0.0]];
        let inside = [[4.0, 40.0], [4.0, 4.1], i, [3.9, 4.0], [40.0, 4.0]];
        assert!(none(&five, &inside));
        let square = [[0.0, 40.0], o, [4.0, 0.0], [40.0, 0.0]];
        let apart = [[4.0, 40.0], [4.0, 8.0], i, [40.0, 4.0]];
        assert!(none(&square, &apart));
        let late = [[0.0, 40.0], o, [6.0, 0.0], [40.0, 0.0]];
        let found = unclear_corners(&[path(&late), path(&apart)]);
        assert_eq!(found.len(), 1);
        // The row of the late vertex is 4.47 long.
        let normal = 20.0_f64.sqrt() + SAME;
        assert!((found[0].by - 6.0).abs() < 1e-9 && (found[0].normal - normal).abs() < 1e-9);
    }

    #[test]
    fn a_corner_beyond_the_stitches() {
        let l = path(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]]);
        let near = [[0.0, 0.0], [9.5, 0.0], [10.0, 0.5], [10.0, 10.0]];
        let a = rebuilt(std::slice::from_ref(&l), &near, 0.2).unwrap();
        assert_eq!(
            (&a.extra["corners"], &a.extra["most"]),
            (&1.into(), &0.5.into())
        );
        assert_eq!(rebuilt(&[l], &[[10.0, 0.1]], 0.2), None);
    }
}
