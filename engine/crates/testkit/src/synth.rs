//! Synthetic stitch sequences for the cases NOVAstitch Designer does not
//! produce (brief M3, «Da dove vengono i dati di prova», point 2): mixed
//! runs, scattered points, exact boundaries.
//!
//! A [`Seq`] collects absolute positions in **DST units (0.1 mm), y up**, and
//! turns them into a description for [`crate::build`]: one `st dx dy` line
//! per penetration, jumps where asked. Generators append to it.

/// Absolute positions and commands, in DST units, y up.
#[derive(Debug, Clone, Default)]
pub struct Seq {
    items: Vec<(char, i32, i32)>,
    /// Penetrations added so far (to know where a part starts).
    pub stitches: usize,
}

impl Seq {
    pub fn new() -> Seq {
        Seq::default()
    }

    /// The last position (the start point, 0,0, before anything).
    pub fn here(&self) -> (i32, i32) {
        self.items.last().map_or((0, 0), |&(_, x, y)| (x, y))
    }

    /// A penetration at `(x, y)`.
    pub fn st(&mut self, x: i32, y: i32) -> &mut Seq {
        self.items.push(('s', x, y));
        self.stitches += 1;
        self
    }

    /// Jumps to `(x, y)`, split in steps of at most 121 units.
    pub fn jump(&mut self, x: i32, y: i32) -> &mut Seq {
        let (x0, y0) = self.here();
        let n = ((x - x0).abs().max((y - y0).abs()) + 120) / 121;
        for k in 1..=n.max(1) {
            self.items.push((
                'j',
                x0 + (x - x0) * k / n.max(1),
                y0 + (y - y0) * k / n.max(1),
            ));
        }
        self
    }

    /// A trim (three jumps, pyembroidery/NOVAstitch), then a jump to `(x, y)`.
    pub fn trim_to(&mut self, x: i32, y: i32) -> &mut Seq {
        let (x0, y0) = self.here();
        self.items.push(('j', x0 + 2, y0 + 2));
        self.items.push(('j', x0 - 2, y0 - 2));
        self.items.push(('j', x0, y0));
        self.jump(x, y)
    }

    /// Running stitches from here to `(x, y)`, divided in equal stitches of at
    /// most `len` units.
    pub fn run_to(&mut self, x: i32, y: i32, len: i32) -> &mut Seq {
        let (x0, y0) = self.here();
        let d = (((x - x0).pow(2) + (y - y0).pow(2)) as f64).sqrt();
        let n = ((d / len as f64) - 0.05).ceil().max(1.0) as i32;
        for k in 1..=n {
            let px = x0 as f64 + (x - x0) as f64 * k as f64 / n as f64;
            let py = y0 as f64 + (y - y0) as f64 * k as f64 / n as f64;
            self.st(px.round() as i32, py.round() as i32);
        }
        self
    }

    /// Triple stitch (each stitch forward, back, forward) from here to
    /// `(x, y)`.
    pub fn triple_to(&mut self, x: i32, y: i32, len: i32) -> &mut Seq {
        let (x0, y0) = self.here();
        let mut tmp = Seq::new();
        tmp.items.push(('s', x0, y0));
        tmp.run_to(x, y, len);
        let pts: Vec<(i32, i32)> = tmp.items.iter().map(|&(_, a, b)| (a, b)).collect();
        for w in pts.windows(2) {
            self.st(w[1].0, w[1].1);
            self.st(w[0].0, w[0].1);
            self.st(w[1].0, w[1].1);
        }
        self
    }

    /// A satin column along x starting at `(x0, y0)`: `length` long, `width`
    /// wide (towards +y), one penetration on each rail every `spacing` (all
    /// in units). Starts on the lower rail.
    pub fn satin_x(&mut self, x0: i32, y0: i32, length: i32, width: i32, spacing: i32) -> &mut Seq {
        let mut x = 0;
        while x <= length {
            self.st(x0 + x, y0);
            self.st(x0 + x, y0 + width);
            x += spacing;
        }
        self
    }

    /// Half-stitch tie at the current position along `(dx, dy)` (unit
    /// vector in thousandths), length `l` units: 0 · ½ · 1 · ½ · 0.
    pub fn half_tie(&mut self, dir: (i32, i32), l: i32) -> &mut Seq {
        let (x0, y0) = self.here();
        let at = |f: i32| (x0 + (dir.0 * l * f) / 2000, y0 + (dir.1 * l * f) / 2000);
        for f in [1, 2, 1, 0] {
            let (x, y) = at(f);
            self.st(x, y);
        }
        self
    }

    /// `n` points scattered at random (a fixed linear congruential generator,
    /// so the file is always the same) in a square of `side` units whose
    /// lower-left corner is `(x, y)`; stitches stay under 121 units.
    pub fn scatter(&mut self, x: i32, y: i32, side: i32, n: usize, seed: u64) -> &mut Seq {
        let mut s = seed;
        let mut next = || {
            s = s
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((s >> 33) % side as u64) as i32
        };
        for _ in 0..n {
            let (px, py) = (x + next(), y + next());
            self.st(px, py);
        }
        self
    }

    /// The description for [`crate::build`], with `end` at the end. The first
    /// penetration is reached from 0,0 with a stitch, as in the files.
    pub fn desc(&self) -> String {
        let mut out = String::new();
        let (mut x0, mut y0) = (0, 0);
        for &(c, x, y) in &self.items {
            let (dx, dy) = (x - x0, y - y0);
            assert!(
                dx.abs() <= 121 && dy.abs() <= 121,
                "spostamento ({dx}, {dy}) oltre ±121: usare jump"
            );
            out.push_str(if c == 's' { "st " } else { "jump " });
            out.push_str(&format!("{dx} {dy}\n"));
            x0 = x;
            y0 = y;
        }
        out.push_str("end\n");
        out
    }
}

#[cfg(test)]
mod tests {
    use super::Seq;

    #[test]
    fn running_and_satin() {
        let mut s = Seq::new();
        s.st(0, 0).run_to(100, 0, 25);
        assert_eq!(s.stitches, 5);
        s.satin_x(100, 0, 8, 40, 4);
        assert_eq!(s.stitches, 5 + 6);
        let d = s.desc();
        assert!(d.starts_with("st 0 0\nst 25 0\n"));
        assert!(d.ends_with("end\n"));
        crate::build(&d).unwrap();
    }

    #[test]
    fn scatter_is_fixed() {
        let mut a = Seq::new();
        a.scatter(0, 0, 100, 20, 7);
        let mut b = Seq::new();
        b.scatter(0, 0, 100, 20, 7);
        assert_eq!(a.desc(), b.desc());
    }
}
