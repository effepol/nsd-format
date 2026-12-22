//! JEF files for the tests, also broken on purpose. Displacements in 0.1 mm
//! and in the axes of the file (**y up**).

/// A JEF file to build.
#[derive(Debug, Clone)]
pub struct Jef {
    /// Palette indices, one per colour block.
    pub colors: Vec<i32>,
    pub hoop: u32,
    /// Left, top, right, bottom; computed from the records when `None`.
    pub extents: Option<[i32; 4]>,
    /// Stitch data in 2-byte words; computed when `None`.
    pub points: Option<u32>,
    pub body: Vec<u8>,
}

impl Default for Jef {
    fn default() -> Self {
        Jef {
            colors: vec![2],
            hoop: 3,
            extents: None,
            points: None,
            body: Vec::new(),
        }
    }
}

fn byte(v: i32) -> u8 {
    assert!((-127..=127).contains(&v), "{v}");
    v as i8 as u8
}

impl Jef {
    pub fn raw(mut self, bytes: &[u8]) -> Self {
        self.body.extend_from_slice(bytes);
        self
    }

    pub fn st(self, dx: i32, dy: i32) -> Self {
        self.raw(&[byte(dx), byte(dy)])
    }

    pub fn jump(self, dx: i32, dy: i32) -> Self {
        self.raw(&[0x80, 0x02, byte(dx), byte(dy)])
    }

    pub fn color(self) -> Self {
        self.raw(&[0x80, 0x01, 0, 0])
    }

    pub fn end(self) -> Self {
        self.raw(&[0x80, 0x10])
    }

    /// Left, top, right, bottom of the stitches.
    fn measured(&self) -> [i32; 4] {
        let (mut x, mut y, mut i) = (0, 0, 0);
        let mut e = [i32::MIN; 4];
        while i + 1 < self.body.len() {
            let command = self.body[i] == 0x80;
            if command {
                i += 2;
            }
            let [Some(dx), Some(dy)] = [self.body.get(i), self.body.get(i + 1)] else {
                break;
            };
            x += i32::from(*dx as i8);
            y += i32::from(*dy as i8);
            i += 2;
            if !command {
                for (e, v) in e.iter_mut().zip([-x, y, x, -y]) {
                    *e = (*e).max(v);
                }
            }
        }
        e.map(|v| if v == i32::MIN { 0 } else { v })
    }

    /// The bytes of the file.
    pub fn build(&self) -> Vec<u8> {
        let n = self.colors.len() as u32;
        let mut out = Vec::new();
        for v in [0x74 + 8 * n, 0x14] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(b"20261222000000\0\0");
        let points = self.points.unwrap_or(self.body.len() as u32 / 2);
        for v in [n, points, self.hoop] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for v in self.extents.unwrap_or_else(|| self.measured()) {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.resize(0x74, 0xFF);
        for c in &self.colors {
            out.extend_from_slice(&c.to_le_bytes());
        }
        for _ in &self.colors {
            out.extend_from_slice(&13u32.to_le_bytes());
        }
        out.extend_from_slice(&self.body);
        out
    }
}
