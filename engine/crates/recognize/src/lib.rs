//! The whole recognition chain (spec/recognition/CONTRATTO.md §2.1, §3.8):
//!
//! ```text
//! file.dst, .pes, .jef ─1─▶ stitches ─2─▶ regions ─3─▶ classified ─4─▶ shapes ─5─▶ objects ─6─▶ .nsd
//! ```
//!
//! [`recognize`] runs every step; [`run_from`] starts again from an
//! intermediate file written elsewhere, so a step can be replaced, and can
//! stop after any step. Every input must come from the same machine file
//! (`source.sha256`), otherwise [`Error::SourceMismatch`].

use std::fmt;

use nsd_rec_model::{
    Classified, Config, Mode, Objects, Range, Regions, Segments, Shapes, Stitches, Warning,
    CLASSIFIED_FORMAT, OBJECTS_FORMAT, REGIONS_FORMAT, SEGMENTS_FORMAT, SHAPES_FORMAT,
    STITCHES_FORMAT,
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
    Regions,
    Classify,
    Shape,
    Params,
}

impl Step {
    /// `read`, `regions`, `classify`, `shape`, `params`.
    pub fn name(self) -> &'static str {
        match self {
            Step::Read => "read",
            Step::Regions => "regions",
            Step::Classify => "classify",
            Step::Shape => "shape",
            Step::Params => "params",
        }
    }

    /// The step called `name`.
    pub fn from_name(name: &str) -> Option<Step> {
        [
            Step::Read,
            Step::Regions,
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
            Step::Regions => "regions.json",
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
    Regions(Regions),
    /// Step 2 of the mode `commands`.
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
            Intermediate::Regions(_) | Intermediate::Segments(_) => Step::Regions,
            Intermediate::Classified(_) => Step::Classify,
            Intermediate::Shapes(_) => Step::Shape,
            Intermediate::Objects(_) => Step::Params,
        }
    }

    fn sha256(&self) -> &str {
        match self {
            Intermediate::Stitches(x) => &x.source.sha256,
            Intermediate::Regions(x) => &x.source.sha256,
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
            REGIONS_FORMAT => Intermediate::Regions(typed(value)?),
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
    pub regions: Option<Regions>,
    /// Instead of `regions` in the mode `commands`.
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
            self.regions.as_ref().map(|x| &x.warnings),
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

    /// The name of the intermediate file written by `step`.
    pub fn file_name(&self, step: Step) -> &'static str {
        match step {
            Step::Regions if self.segments.is_some() => "segments.json",
            _ => step.file_name(),
        }
    }

    /// The bytes of the intermediate file written by `step`, if it ran.
    pub fn intermediate_bytes(&self, step: Step) -> Option<Vec<u8>> {
        use nsd_rec_model::to_json_bytes;
        match step {
            Step::Read => Some(to_json_bytes(&self.stitches)),
            Step::Regions => match &self.regions {
                Some(r) => Some(to_json_bytes(r)),
                None => self.segments.as_ref().map(to_json_bytes),
            },
            Step::Classify => self.classified.as_ref().map(to_json_bytes),
            Step::Shape => self.shapes.as_ref().map(to_json_bytes),
            Step::Params => self.objects.as_ref().map(to_json_bytes),
        }
    }
}

/// A machine file format the engine reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Dst,
    /// PES, and PEC alone.
    Pes,
    Jef,
}

impl Format {
    /// The format of a file: from its bytes; from the extension of `name`
    /// when the bytes do not say; DST when nothing does.
    pub fn of(bytes: &[u8], name: &str) -> Format {
        if nsd_rec_read_pes::is_pes(bytes) {
            return Format::Pes;
        }
        if bytes.starts_with(b"LA:") {
            return Format::Dst;
        }
        if nsd_rec_read_jef::is_jef(bytes) {
            return Format::Jef;
        }
        let extension = name.rsplit_once('.').map_or("", |(_, e)| e);
        match extension.to_ascii_lowercase().as_str() {
            "pes" | "pec" => Format::Pes,
            "jef" | "jef+" => Format::Jef,
            _ => Format::Dst,
        }
    }
}

/// Step 1: reads the machine file, whatever its format.
pub fn read(bytes: &[u8], name: &str, cfg: &Config) -> Result<Stitches, Error> {
    match Format::of(bytes, name) {
        Format::Dst => nsd_rec_read_dst::read_dst(bytes, name, &cfg.read),
        Format::Pes => nsd_rec_read_pes::read_pes(bytes, name, &cfg.read),
        Format::Jef => nsd_rec_read_jef::read_jef(bytes, name, &cfg.read),
    }
    .map_err(Error::Read)
}

/// The whole chain: the bytes of a DST, PES or JEF → `.nsd`.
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
        regions: None,
        segments: None,
        classified: None,
        shapes: None,
        objects: None,
        nsd: None,
    };
    let start = match from {
        None => Step::Regions,
        Some(Intermediate::Stitches(s)) => {
            out.stitches = s;
            Step::Regions
        }
        Some(Intermediate::Regions(r)) => {
            out.regions = Some(r);
            Step::Classify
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
    if start <= Step::Regions && stop >= Step::Regions {
        match cfg.mode {
            Mode::Commands => out.segments = Some(nsd_rec_segment::segment(st, &cfg.segment)),
            Mode::Recognized => out.regions = Some(nsd_rec_segment::regions(st, &cfg.coverage)),
        }
    }
    if start <= Step::Classify && stop >= Step::Classify {
        out.classified = Some(match (&out.regions, &out.segments) {
            (Some(r), _) => nsd_rec_classify::layers::layers(st, r, cfg),
            (None, s) => commands(st, s.as_ref().expect("step 2"), cfg),
        });
    }
    if start <= Step::Shape && stop >= Step::Shape {
        let cl = out.classified.as_ref().expect("classified");
        out.shapes = Some(nsd_rec_shape::chain::shapes(st, cl, cfg));
    }
    if stop >= Step::Params {
        let sh = out.shapes.as_ref().expect("shapes");
        // Starting from shapes.json, the layers come from a fresh step 3:
        // shapes point at layer ids, never copy them.
        let fresh;
        let cl = match &out.classified {
            Some(c) => c,
            None => {
                fresh = match cfg.mode {
                    Mode::Commands => {
                        commands(st, &nsd_rec_segment::segment(st, &cfg.segment), cfg)
                    }
                    Mode::Recognized => {
                        let r = nsd_rec_segment::regions(st, &cfg.coverage);
                        nsd_rec_classify::layers::layers(st, &r, cfg)
                    }
                };
                &fresh
            }
        };
        let mut ob = nsd_rec_params::params(st, cl, sh, &cfg.params, &cfg.check);
        ob.split_groups = nsd_rec_params::groups::groups(&mut ob.objects, &cfg.groups);
        out.objects = Some(ob);
    }
    if full {
        write(&mut out, cfg)?;
    }
    Ok(out)
}

/// Step 3 of the mode `commands`: every run as it is.
fn commands(st: &Stitches, sg: &Segments, cfg: &Config) -> Classified {
    let runs: Vec<(String, Range)> = (sg.blocks.iter())
        .flat_map(|b| b.runs.iter().map(|r| (r.id.clone(), r.records)))
        .collect();
    nsd_rec_classify::layers::unrecognised(st, &runs, cfg)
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
