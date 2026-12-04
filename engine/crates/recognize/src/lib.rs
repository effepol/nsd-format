//! The whole recognition chain (spec/recognition/CONTRATTO.md §2.1, §3.8):
//!
//! ```text
//! file.dst ─1─▶ stitches ─2─▶ segments ─3─▶ classified ─4─▶ shapes ─5─▶ objects ─6─▶ .nsd
//! ```
//!
//! [`recognize`] runs every step; [`run_from`] starts again from an
//! intermediate file written elsewhere, so a step can be replaced, and can
//! stop after any step. Every input must come from the same machine file
//! (`source.sha256`), otherwise [`Error::SourceMismatch`].

use std::fmt;

use nsd_rec_model::{
    Classified, Config, Objects, Segments, Shapes, Stitches, Warning, CLASSIFIED_FORMAT,
    OBJECTS_FORMAT, SEGMENTS_FORMAT, SHAPES_FORMAT, STITCHES_FORMAT,
};
use serde::de::DeserializeOwned;
use serde_json::Value;

pub use nsd_rec_read_dst::ReadError;
#[cfg(feature = "validate")]
pub use nsd_rec_write_nsd::validate_nsd;
pub use nsd_rec_write_nsd::WriteError;

/// A step of the chain that produces an intermediate file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    Read,
    Segment,
    Classify,
    Shape,
    Params,
}

impl Step {
    /// `read`, `segment`, `classify`, `shape`, `params`.
    pub fn name(self) -> &'static str {
        match self {
            Step::Read => "read",
            Step::Segment => "segment",
            Step::Classify => "classify",
            Step::Shape => "shape",
            Step::Params => "params",
        }
    }

    /// The step called `name`.
    pub fn from_name(name: &str) -> Option<Step> {
        [
            Step::Read,
            Step::Segment,
            Step::Classify,
            Step::Shape,
            Step::Params,
        ]
        .into_iter()
        .find(|s| s.name() == name)
    }

    /// The file it writes: `stitches.json`…
    pub fn file_name(self) -> &'static str {
        match self {
            Step::Read => "stitches.json",
            Step::Segment => "segments.json",
            Step::Classify => "classified.json",
            Step::Shape => "shapes.json",
            Step::Params => "objects.json",
        }
    }
}

/// An intermediate file, read back. One at a time: the size of the
/// variants does not matter.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
pub enum Intermediate {
    Stitches(Stitches),
    Segments(Segments),
    Classified(Classified),
    Shapes(Shapes),
    Objects(Objects),
}

impl Intermediate {
    /// The step that wrote it.
    pub fn step(&self) -> Step {
        match self {
            Intermediate::Stitches(_) => Step::Read,
            Intermediate::Segments(_) => Step::Segment,
            Intermediate::Classified(_) => Step::Classify,
            Intermediate::Shapes(_) => Step::Shape,
            Intermediate::Objects(_) => Step::Params,
        }
    }

    fn sha256(&self) -> &str {
        match self {
            Intermediate::Stitches(x) => &x.source.sha256,
            Intermediate::Segments(x) => &x.source.sha256,
            Intermediate::Classified(x) => &x.source.sha256,
            Intermediate::Shapes(x) => &x.source.sha256,
            Intermediate::Objects(x) => &x.source.sha256,
        }
    }

    /// Reads an intermediate file; its kind comes from `format`.
    pub fn from_json(bytes: &[u8]) -> Result<Intermediate, Error> {
        let value: Value =
            serde_json::from_slice(bytes).map_err(|e| Error::Intermediate(e.to_string()))?;
        let format = value
            .get("format")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        fn typed<T: DeserializeOwned>(v: Value) -> Result<T, Error> {
            serde_json::from_value(v).map_err(|e| Error::Intermediate(e.to_string()))
        }
        Ok(match format.as_str() {
            STITCHES_FORMAT => Intermediate::Stitches(typed(value)?),
            SEGMENTS_FORMAT => Intermediate::Segments(typed(value)?),
            CLASSIFIED_FORMAT => Intermediate::Classified(typed(value)?),
            SHAPES_FORMAT => Intermediate::Shapes(typed(value)?),
            OBJECTS_FORMAT => Intermediate::Objects(typed(value)?),
            other => {
                return Err(Error::Intermediate(format!(
                    "«format» sconosciuto: «{other}»"
                )))
            }
        })
    }
}

/// Why the chain stopped.
#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    /// The machine file cannot be read.
    Read(ReadError),
    /// An intermediate file cannot be read.
    Intermediate(String),
    /// The inputs come from different machine files (`source.mismatch`).
    SourceMismatch,
    /// A defect of the engine while writing the `.nsd`.
    Write(WriteError),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Read(e) => write!(f, "{e}"),
            Error::Intermediate(m) => write!(f, "file intermedio non leggibile: {m}"),
            Error::SourceMismatch => write!(
                f,
                "source.mismatch: gli ingressi vengono da file diversi (source.sha256)"
            ),
            Error::Write(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for Error {}

/// Everything the chain produced. Steps before the starting point of
/// [`run_from`] and after its stopping point are `None`.
#[derive(Debug, Clone, PartialEq)]
pub struct Recognition {
    pub stitches: Stitches,
    pub segments: Option<Segments>,
    pub classified: Option<Classified>,
    pub shapes: Option<Shapes>,
    pub objects: Option<Objects>,
    /// The `.nsd`, when the chain ran to the end.
    pub nsd: Option<Vec<u8>>,
}

impl Recognition {
    /// The warnings of every step that ran, in order.
    pub fn warnings(&self) -> Vec<Warning> {
        let mut out = self.stitches.warnings.clone();
        let rest = [
            self.segments.as_ref().map(|x| &x.warnings),
            self.classified.as_ref().map(|x| &x.warnings),
            self.shapes.as_ref().map(|x| &x.warnings),
            self.objects.as_ref().map(|x| &x.warnings),
        ];
        for w in rest.into_iter().flatten() {
            out.extend(w.iter().cloned());
        }
        out
    }

    /// The bytes of the intermediate file written by `step`, if it ran.
    pub fn intermediate_bytes(&self, step: Step) -> Option<Vec<u8>> {
        use nsd_rec_model::to_json_bytes;
        match step {
            Step::Read => Some(to_json_bytes(&self.stitches)),
            Step::Segment => self.segments.as_ref().map(to_json_bytes),
            Step::Classify => self.classified.as_ref().map(to_json_bytes),
            Step::Shape => self.shapes.as_ref().map(to_json_bytes),
            Step::Params => self.objects.as_ref().map(to_json_bytes),
        }
    }
}

/// Step 1: reads the DST.
pub fn read(bytes: &[u8], name: &str, cfg: &Config) -> Result<Stitches, Error> {
    nsd_rec_read_dst::read_dst(bytes, name, &cfg.read).map_err(Error::Read)
}

/// The whole chain: DST bytes → `.nsd`.
pub fn recognize(bytes: &[u8], name: &str, cfg: &Config) -> Result<Recognition, Error> {
    let st = read(bytes, name, cfg)?;
    run_from(st, None, None, cfg)
}

/// Runs the chain from `from` (the step after it), or from step 2 when
/// `from` is `None`, up to `stop_after` (step 6 and the `.nsd` when `None`).
/// `st` is the output of step 1 for the same machine file.
pub fn run_from(
    st: Stitches,
    from: Option<Intermediate>,
    stop_after: Option<Step>,
    cfg: &Config,
) -> Result<Recognition, Error> {
    if let Some(f) = &from {
        if f.sha256() != st.source.sha256 {
            return Err(Error::SourceMismatch);
        }
    }
    let stop = stop_after.unwrap_or(Step::Params);
    let full = stop_after.is_none();
    let mut out = Recognition {
        stitches: st,
        segments: None,
        classified: None,
        shapes: None,
        objects: None,
        nsd: None,
    };
    let start = match from {
        None => Step::Segment,
        Some(Intermediate::Stitches(s)) => {
            out.stitches = s;
            Step::Segment
        }
        Some(Intermediate::Segments(s)) => {
            out.segments = Some(s);
            Step::Classify
        }
        Some(Intermediate::Classified(c)) => {
            out.classified = Some(c);
            Step::Shape
        }
        Some(Intermediate::Shapes(s)) => {
            out.shapes = Some(s);
            Step::Params
        }
        Some(Intermediate::Objects(o)) => {
            out.objects = Some(o);
            if full {
                write(&mut out, cfg)?;
            }
            return Ok(out);
        }
    };
    let st = &out.stitches;
    if start <= Step::Segment && stop >= Step::Segment {
        out.segments = Some(nsd_rec_segment::segment(st, &cfg.segment));
    }
    if start <= Step::Classify && stop >= Step::Classify {
        let seg = out.segments.as_ref().expect("segments");
        out.classified = Some(nsd_rec_classify::classify(st, seg, &cfg.classify));
    }
    if start <= Step::Shape && stop >= Step::Shape {
        let cl = out.classified.as_ref().expect("classified");
        out.shapes = Some(nsd_rec_shape::shapes(st, cl, &cfg.shape));
    }
    if stop >= Step::Params {
        let cl = out.classified.as_ref();
        let sh = out.shapes.as_ref().expect("shapes");
        // Starting from shapes.json, the layers come from a fresh step 3:
        // shapes point at layer ids, never copy them.
        let fresh;
        let cl = match cl {
            Some(c) => c,
            None => {
                let seg = nsd_rec_segment::segment(st, &cfg.segment);
                fresh = nsd_rec_classify::classify(st, &seg, &cfg.classify);
                &fresh
            }
        };
        out.objects = Some(nsd_rec_params::params(st, cl, sh, &cfg.params));
    }
    if full {
        write(&mut out, cfg)?;
    }
    Ok(out)
}

fn write(out: &mut Recognition, cfg: &Config) -> Result<(), Error> {
    let ob = out.objects.as_ref().expect("objects");
    let bytes = nsd_rec_write_nsd::write_nsd(&out.stitches, ob, cfg).map_err(|e| match e {
        WriteError::SourceMismatch => Error::SourceMismatch,
        e => Error::Write(e),
    })?;
    out.nsd = Some(bytes);
    Ok(())
}
