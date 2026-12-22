//! PES and PEC files for the tests, also broken on purpose. Displacements in
//! 0.1 mm and in the axes of the file (**y down**).

/// Flag of a jump in a long value.
pub const JUMP: u8 = 0x10;
/// Flag of a trim in a long value.
pub const TRIM: u8 = 0x20;

/// Offset of the first byte after the PEC header, from the PEC block.
pub const PEC_HEADER: usize = 512;

/// A PES file to build.
#[derive(Debug, Clone)]
pub struct Pes {
    /// The four digits after `#PES`; `PEC` writes a bare `#PEC0001` file.
    pub version: String,
    pub label: String,
    /// Palette indices, one per colour block.
    pub colors: Vec<u8>,
    pub width: u16,
    pub height: u16,
    /// The start point field; `None` leaves it out, as pyembroidery does.
    pub start: Option<(i32, i32)>,
    /// The records, already encoded.
    pub body: Vec<u8>,
}

impl Default for Pes {
    fn default() -> Self {
        Pes {
            version: "0001".to_owned(),
            label: "Prova".to_owned(),
            colors: vec![5],
            width: 0,
            height: 0,
            start: Some((0, 0)),
            body: Vec::new(),
        }
    }
}

/// A value in two bytes, with flags.
pub fn long(v: i32, flag: u8) -> [u8; 2] {
    assert!((-2048..=2047).contains(&v), "{v}");
    let v = (v & 0xFFF) as u16;
    [0x80 | flag | (v >> 8) as u8, v as u8]
}

/// A value in one byte when it fits, else in two.
fn value(v: i32) -> Vec<u8> {
    if (-64..=63).contains(&v) {
        vec![(v & 0x7F) as u8]
    } else {
        long(v, 0).to_vec()
    }
}

impl Pes {
    pub fn raw(mut self, bytes: &[u8]) -> Self {
        self.body.extend_from_slice(bytes);
        self
    }

    pub fn st(self, dx: i32, dy: i32) -> Self {
        let b = [value(dx), value(dy)].concat();
        self.raw(&b)
    }

    pub fn jump(self, dx: i32, dy: i32) -> Self {
        self.raw(&[long(dx, JUMP), long(dy, JUMP)].concat())
    }

    pub fn trim(self, dx: i32, dy: i32) -> Self {
        self.raw(&[long(dx, TRIM), long(dy, TRIM)].concat())
    }

    pub fn color(self) -> Self {
        self.raw(&[0xFE, 0xB0, 0x02])
    }

    pub fn end(self) -> Self {
        self.raw(&[0xFF])
    }

    /// The bytes of the file.
    pub fn build(&self) -> Vec<u8> {
        let mut out = Vec::new();
        if self.version == "PEC" {
            out.extend_from_slice(b"#PEC0001");
        } else {
            out.extend_from_slice(b"#PES");
            out.extend_from_slice(self.version.as_bytes());
            // The PEC block after an (empty) design section of 10 bytes.
            out.extend_from_slice(&22u32.to_le_bytes());
            out.extend_from_slice(&[0; 10]);
        }
        let block = out.len();
        out.extend_from_slice(format!("LA:{:<16}\r", self.label).as_bytes());
        out.extend_from_slice(&[b' '; 12]);
        out.extend_from_slice(&[0xFF, 0x00, 6, 38]);
        out.extend_from_slice(&[b' '; 12]);
        out.push((self.colors.len() as u8).wrapping_sub(1));
        out.extend_from_slice(&self.colors);
        out.resize(block + PEC_HEADER, b' ');
        let start = match self.start {
            Some((x, y)) => [long(x, JUMP), long(y, JUMP)].concat(),
            None => Vec::new(),
        };
        let graphics = (16 + start.len() + self.body.len()) as u32;
        out.extend_from_slice(&[0, 0]);
        out.extend_from_slice(&graphics.to_le_bytes()[..3]);
        out.extend_from_slice(&[0x31, 0xFF, 0xF0]);
        for v in [self.width, self.height, 480, 432] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&start);
        out.extend_from_slice(&self.body);
        out
    }
}
