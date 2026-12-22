//! The coverage grid of a run (CONTRATTO.md §2.2, point 3): stitches painted
//! as strips of thread on cells of `coverage.cell`, and the few operations on
//! cells step 2 needs. Everything is integers, or IEEE operations that round
//! the same way everywhere, so native and WebAssembly agree (A.1, K.1).

use nsd_rec_model::Point;

/// A stitch on the grid: from cell `a` to cell `b`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Strand {
    pub a: (i32, i32),
    pub b: (i32, i32),
}

impl Strand {
    pub fn delta(&self) -> (i32, i32) {
        (self.b.0 - self.a.0, self.b.1 - self.a.1)
    }

    /// Length in cells.
    pub fn length(&self) -> f64 {
        let (dx, dy) = self.delta();
        f64::from(dx * dx + dy * dy).sqrt()
    }
}

/// Size and position of a grid. Cell `(0, 0)` is at `origin` (in cells).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Frame {
    pub origin: (i32, i32),
    pub w: usize,
    pub h: usize,
}

impl Frame {
    /// The frame around `points` (cells), with `margin` free cells per side.
    pub fn around(points: &[(i32, i32)], margin: i32) -> Frame {
        let min = |f: fn(&(i32, i32)) -> i32| points.iter().map(f).min().unwrap_or(0);
        let max = |f: fn(&(i32, i32)) -> i32| points.iter().map(f).max().unwrap_or(0);
        let origin = (min(|p| p.0) - margin, min(|p| p.1) - margin);
        Frame {
            origin,
            w: (max(|p| p.0) - origin.0 + margin + 1) as usize,
            h: (max(|p| p.1) - origin.1 + margin + 1) as usize,
        }
    }

    /// Number of cells.
    pub fn cells(&self) -> usize {
        self.w * self.h
    }

    /// Index of a cell given in frame coordinates.
    pub fn at(&self, x: i32, y: i32) -> usize {
        y as usize * self.w + x as usize
    }

    /// Centre of a corner of the cells, in mm: corner `(x, y)` is the top
    /// left corner of cell `(x, y)`.
    pub fn corner(&self, x: i32, y: i32, cell: f64) -> Point {
        let mm = |v: i32, o: i32| (f64::from(v + o) - 0.5) * cell;
        [mm(x, self.origin.0), mm(y, self.origin.1)]
    }
}

/// Calls `f` with the index of every cell whose centre is on the strip of
/// `s`, `width` cells wide, with flat ends half a cell beyond the stitch.
pub fn paint(frame: &Frame, s: &Strand, width: f64, mut f: impl FnMut(usize)) {
    let (dx, dy) = s.delta();
    if dx == 0 && dy == 0 {
        return;
    }
    let r = (width / 2.0).ceil() as i32 + 1;
    let len2 = i64::from(dx) * i64::from(dx) + i64::from(dy) * i64::from(dy);
    let half_len = 0.5 * (len2 as f64).sqrt();
    // |cross| / len <= width / 2, squared.
    let max_cross2 = width * width * len2 as f64 / 4.0;
    let (x0, x1) = (s.a.0.min(s.b.0) - r, s.a.0.max(s.b.0) + r);
    let (y0, y1) = (s.a.1.min(s.b.1) - r, s.a.1.max(s.b.1) + r);
    let reach = max_cross2.sqrt();
    for y in y0.max(0)..=y1.min(frame.h as i32 - 1) {
        // Where the strip meets the row, one cell wider: the test below decides.
        let (mut from, mut to) = (x0, x1);
        if dy != 0 {
            let mid = f64::from(y - s.a.1) * f64::from(dx) / f64::from(dy) + f64::from(s.a.0);
            let half = reach / f64::from(dy.abs()) + 1.0;
            from = from.max((mid - half).floor() as i32);
            to = to.min((mid + half).ceil() as i32);
        }
        for x in from.max(0)..=to.min(frame.w as i32 - 1) {
            let (px, py) = (i64::from(x - s.a.0), i64::from(y - s.a.1));
            let cross = px * i64::from(dy) - py * i64::from(dx);
            if (cross * cross) as f64 > max_cross2 {
                continue;
            }
            let dot = (px * i64::from(dx) + py * i64::from(dy)) as f64;
            if dot >= -half_len && dot <= len2 as f64 + half_len {
                f(frame.at(x, y));
            }
        }
    }
}

/// Half widths of the rows of a disc of radius `r` cells, from row `-r` to
/// row `r`.
fn disc(r: i32) -> Vec<i32> {
    (-r..=r)
        .map(|dy| {
            let mut dx = r;
            while dx * dx + dy * dy > r * r {
                dx -= 1;
            }
            dx
        })
        .collect()
}

/// One pass over a disc: `and` = erosion, otherwise dilation. Every bit of a
/// cell is a plane of its own. Cells outside the grid are empty.
fn morph(frame: &Frame, src: &[u16], r: i32, and: bool) -> Vec<u16> {
    let (w, h) = (frame.w, frame.h);
    let rows = disc(r);
    let (size, widest) = (rows.len(), r as usize + 1);
    let mut out = vec![0u16; src.len()];
    // Row y of the source over ±0, ±1 … ±r cells, for the last rows only.
    let mut spans = vec![0u16; size * widest * w];
    let mut blank = vec![true; size];
    let mut ready = 0usize;
    for y in 0..h {
        while ready < h && ready <= y + r as usize {
            let line = &src[ready * w..(ready + 1) * w];
            let slot = ready % size;
            blank[slot] = line.iter().all(|c| *c == 0);
            if !blank[slot] {
                let span = &mut spans[slot * widest * w..(slot + 1) * widest * w];
                widen(line, span, and);
            }
            ready += 1;
        }
        let to = &mut out[y * w..(y + 1) * w];
        if and {
            to.fill(u16::MAX);
        }
        for (i, &half) in rows.iter().enumerate() {
            let sy = y as i32 + i as i32 - r;
            let empty = sy < 0 || sy >= h as i32 || blank[sy as usize % size];
            if empty {
                if and {
                    to.fill(0);
                    break;
                }
                continue;
            }
            let at = (sy as usize % size * widest + half as usize) * w;
            let from = &spans[at..at + w];
            if and {
                to.iter_mut().zip(from).for_each(|(a, b)| *a &= b);
            } else {
                to.iter_mut().zip(from).for_each(|(a, b)| *a |= b);
            }
        }
    }
    out
}

/// Fills `span`, rows of the length of `line`: row k is `line` combined over
/// k cells on each side.
fn widen(line: &[u16], span: &mut [u16], and: bool) {
    let w = line.len();
    span[..w].copy_from_slice(line);
    for k in 1..span.len() / w {
        let (done, rest) = span.split_at_mut(k * w);
        let before = &done[(k - 1) * w..];
        let now = &mut rest[..w];
        if 2 * k >= w {
            // Every cell looks outside on one side: the plain way.
            for (x, c) in now.iter_mut().enumerate() {
                let left = if x >= k { line[x - k] } else { 0 };
                let right = line.get(x + k).copied().unwrap_or(0);
                *c = if and {
                    before[x] & left & right
                } else {
                    before[x] | left | right
                };
            }
            continue;
        }
        if and {
            now[..k].fill(0);
            now[w - k..].fill(0);
        } else {
            for x in 0..k {
                now[x] = before[x] | line[x + k];
                now[w - 1 - x] = before[w - 1 - x] | line[w - 1 - x - k];
            }
        }
        let middle = now[k..w - k].iter_mut().zip(&before[k..w - k]);
        let sides = line[..w - 2 * k].iter().zip(&line[2 * k..]);
        for ((c, b), (l, r)) in middle.zip(sides) {
            *c = if and { b & l & r } else { b | l | r };
        }
    }
}

/// Fills gaps narrower than the disc of radius `r`.
pub fn close(frame: &Frame, m: &[u16], r: i32) -> Vec<u16> {
    morph(frame, &morph(frame, m, r, false), r, true)
}

/// Removes what is narrower than the disc of radius `r`.
pub fn open(frame: &Frame, m: &[u16], r: i32) -> Vec<u16> {
    morph(frame, &morph(frame, m, r, true), r, false)
}

/// Connected components (4 neighbours) of the cells that are not 0: the
/// number of each, from 1 in reading order, 0 outside.
pub fn components(frame: &Frame, m: &[u16]) -> (Vec<u32>, u32) {
    let mut label = vec![0u32; m.len()];
    let mut n = 0;
    let mut stack = Vec::new();
    for start in 0..m.len() {
        if m[start] == 0 || label[start] != 0 {
            continue;
        }
        n += 1;
        label[start] = n;
        stack.push(start);
        while let Some(i) = stack.pop() {
            let x = i % frame.w;
            let mut go = |k: usize| {
                if m[k] != 0 && label[k] == 0 {
                    label[k] = n;
                    stack.push(k);
                }
            };
            if x > 0 {
                go(i - 1);
            }
            if x + 1 < frame.w {
                go(i + 1);
            }
            if i >= frame.w {
                go(i - frame.w);
            }
            if i + frame.w < m.len() {
                go(i + frame.w);
            }
        }
    }
    (label, n)
}

/// A closed boundary along the edges of the cells, corners only, and its
/// area in cells: positive for an outline, negative for a hole.
pub type Ring = (Vec<(i32, i32)>, i64);

/// The boundaries of the cells that are not 0, in reading order of their
/// first corner. Cells that touch only at a corner are not joined.
pub fn rings(frame: &Frame, m: &[u16]) -> Vec<Ring> {
    let (w, h) = (frame.w as i32, frame.h as i32);
    let on = |x: i32, y: i32| x >= 0 && y >= 0 && x < w && y < h && m[frame.at(x, y)] != 0;
    // Top edges still to walk: cell on, cell above off. Walked left to right,
    // with the cells on the right hand.
    let mut seen = vec![false; m.len()];
    let mut out = Vec::new();
    for y0 in 0..h {
        for x0 in 0..w {
            if !on(x0, y0) || on(x0, y0 - 1) || seen[frame.at(x0, y0)] {
                continue;
            }
            let mut ring = Vec::new();
            let (mut x, mut y, mut dir) = (x0, y0, 0u8); // 0 →, 1 ↓, 2 ←, 3 ↑
            let mut area = 0i64;
            loop {
                // Walk one edge from corner (x, y).
                match dir {
                    0 => {
                        seen[frame.at(x, y)] = true;
                        area -= i64::from(y);
                        x += 1;
                    }
                    1 => y += 1,
                    2 => {
                        x -= 1;
                        area += i64::from(y);
                    }
                    _ => y -= 1,
                }
                // The two cells ahead: on the right hand and on the left.
                let (right, left) = match dir {
                    0 => (on(x, y), on(x, y - 1)),
                    1 => (on(x - 1, y), on(x, y)),
                    2 => (on(x - 1, y - 1), on(x - 1, y)),
                    _ => (on(x, y - 1), on(x - 1, y - 1)),
                };
                let next = if !right {
                    (dir + 1) % 4
                } else if left {
                    (dir + 3) % 4
                } else {
                    dir
                };
                if next != dir {
                    ring.push((x, y));
                }
                dir = next;
                if (x, y, dir) == (x0, y0, 0) {
                    break;
                }
            }
            out.push((ring, area));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(w: usize, h: usize) -> Frame {
        Frame {
            origin: (0, 0),
            w,
            h,
        }
    }

    fn cells(rows: &[&str]) -> (Frame, Vec<u16>) {
        let m = rows
            .iter()
            .flat_map(|r| r.bytes().map(|c| u16::from(c == b'#')))
            .collect();
        (frame(rows[0].len(), rows.len()), m)
    }

    #[test]
    fn strip_of_a_stitch() {
        let f = frame(30, 12);
        let s = Strand {
            a: (5, 5),
            b: (25, 5),
        };
        let mut n = 0;
        paint(&f, &s, 4.0, |_| n += 1);
        // 21 cells long, 5 wide (centres within 2 cells of the axis).
        assert_eq!(n, 21 * 5);
    }

    #[test]
    fn rings_with_a_hole() {
        let (f, m) = cells(&["......", ".####.", ".#..#.", ".####.", "......"]);
        let r = rings(&f, &m);
        assert_eq!(r.len(), 2);
        assert_eq!(r[0], (vec![(5, 1), (5, 4), (1, 4), (1, 1)], 12));
        assert_eq!(r[1].1, -2);
        assert_eq!(r[1].0.len(), 4);
    }

    #[test]
    fn cells_touching_at_a_corner_are_two() {
        let (f, m) = cells(&["#.", ".#"]);
        assert_eq!(rings(&f, &m).len(), 2);
        assert_eq!(components(&f, &m).1, 2);
    }

    #[test]
    fn opening_removes_a_line_and_keeps_a_band() {
        let f = frame(60, 40);
        let mut m = vec![0u16; f.cells()];
        for x in 5..55 {
            for y in 5..9 {
                m[f.at(x, y)] |= 1;
            }
            for y in 18..33 {
                m[f.at(x, y)] |= 2;
            }
        }
        let o = open(&f, &m, 5);
        assert!(o.iter().all(|c| c & 1 == 0));
        assert_eq!(o[f.at(30, 18)], 2);
        assert_eq!(o[f.at(30, 17)], 0);
    }
}
