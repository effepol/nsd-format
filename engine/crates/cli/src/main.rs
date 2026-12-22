//! `dst2nsd`: the command line of the recognition engine
//! (spec/recognition/CONTRATTO.md §3.8).
//!
//! ```text
//! dst2nsd input.dst|.pes|.jef -o output.nsd [--mode commands|recognized]
//!         [--config cfg.json] [--dump cartella]
//!         [--stop-after read|regions|classify|shape|params] [--from file.json]
//!         [--force] [--validate]
//! ```
//!
//! - never overwrites the input; an existing output only with `--force`;
//!   writes a temporary file next to the output, then renames it;
//! - `--mode`: `recognized` (default) is the whole engine, `commands` keeps
//!   every run as it is sewn;
//! - `--dump`: the intermediate files of the steps that ran, in the folder;
//! - `--stop-after`: stops after that step; `-o` receives its intermediate;
//! - `--from`: starts again from an intermediate file of the same file;
//! - `--validate` (cargo feature `validate`): checks the `.nsd` against the
//!   schemas before writing it;
//! - exit codes: 0 done (warnings too), 1 wrong use, 2 unreadable file,
//!   3 defect of the engine.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::Parser;
use nsd_rec_model::{Config, Mode};
use nsd_recognize::{read, run_from, Error, Intermediate, Step};

const USAGE: u8 = 1;
const UNREADABLE: u8 = 2;
const DEFECT: u8 = 3;

/// Translates a machine embroidery file (DST, PES, JEF) into an NSD design.
#[derive(Parser, Debug)]
#[command(name = "dst2nsd", version, about)]
struct Args {
    /// The DST, PES or JEF file.
    input: PathBuf,
    /// The .nsd to write (with --stop-after: the intermediate of that step).
    #[arg(short = 'o', long = "output")]
    output: PathBuf,
    /// commands (every run as it is sewn) or recognized (the whole engine,
    /// the default).
    #[arg(long)]
    mode: Option<String>,
    /// Configuration (JSON) merged over the defaults.
    #[arg(long)]
    config: Option<PathBuf>,
    /// Folder for the intermediate files of the steps that ran.
    #[arg(long)]
    dump: Option<PathBuf>,
    /// Stop after this step: read, regions, classify, shape, params.
    #[arg(long = "stop-after", value_name = "STEP")]
    stop_after: Option<String>,
    /// Start again from this intermediate file (of the same input).
    #[arg(long)]
    from: Option<PathBuf>,
    /// Overwrite the output if it exists.
    #[arg(long)]
    force: bool,
    /// Check the .nsd against the schemas before writing it.
    #[arg(long)]
    validate: bool,
}

/// A failure: exit code and message.
struct Fail(u8, String);

fn main() -> ExitCode {
    let args = match Args::try_parse() {
        Ok(a) => a,
        Err(e) => {
            let code = if e.use_stderr() { USAGE } else { 0 };
            let _ = e.print();
            return ExitCode::from(code);
        }
    };
    match std::panic::catch_unwind(|| run(&args)) {
        Ok(Ok(())) => ExitCode::SUCCESS,
        Ok(Err(Fail(code, message))) => {
            eprintln!("dst2nsd: {message}");
            ExitCode::from(code)
        }
        Err(_) => {
            eprintln!("dst2nsd: difetto interno del motore");
            ExitCode::from(DEFECT)
        }
    }
}

fn usage(m: impl Into<String>) -> Fail {
    Fail(USAGE, m.into())
}

fn run(args: &Args) -> Result<(), Fail> {
    // Wrong use first: nothing is read or written before these checks.
    if same_file(&args.input, &args.output) {
        return Err(usage("l'uscita non può essere il file d'ingresso"));
    }
    if args.output.exists() && !args.force {
        return Err(usage(format!(
            "{} esiste già: usare --force per sovrascriverlo",
            args.output.display()
        )));
    }
    if args.validate && !cfg!(feature = "validate") {
        return Err(usage(
            "--validate: dst2nsd è compilato senza la funzione «validate»",
        ));
    }
    let stop = match &args.stop_after {
        None => None,
        Some(name) => Some(Step::from_name(name).ok_or_else(|| {
            usage(format!(
                "--stop-after: passo sconosciuto «{name}» (read, regions, classify, shape, params)"
            ))
        })?),
    };
    let mode = match &args.mode {
        None => None,
        Some(name) => Some(Mode::from_name(name).ok_or_else(|| {
            usage(format!(
                "--mode: livello sconosciuto «{name}» (commands, recognized)"
            ))
        })?),
    };
    let mut cfg = match &args.config {
        None => Config::default(),
        Some(path) => {
            let text =
                fs::read_to_string(path).map_err(|e| usage(format!("{}: {e}", path.display())))?;
            Config::from_json(&text).map_err(|e| usage(format!("{}: {e}", path.display())))?
        }
    };

    if let Some(mode) = mode {
        cfg.mode = mode;
    }
    let bytes = fs::read(&args.input)
        .map_err(|e| Fail(UNREADABLE, format!("{}: {e}", args.input.display())))?;
    let name = args
        .input
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let st = read(&bytes, &name, &cfg).map_err(|e| failure(e, &args.input))?;
    let from = match &args.from {
        None => None,
        Some(path) => {
            let text =
                fs::read(path).map_err(|e| Fail(UNREADABLE, format!("{}: {e}", path.display())))?;
            let from = Intermediate::from_json(&text).map_err(|e| failure(e, path))?;
            if let Some(stop) = stop {
                if from.step() >= stop {
                    return Err(usage(format!(
                        "--from {} viene dopo --stop-after {}",
                        from.step().name(),
                        stop.name()
                    )));
                }
            }
            Some(from)
        }
    };
    let result = run_from(st, from, stop, &cfg).map_err(|e| failure(e, &args.input))?;

    for w in result.warnings() {
        match w.record {
            Some(r) => eprintln!("avviso {} (record {r}): {}", w.code, w.message),
            None => eprintln!("avviso {}: {}", w.code, w.message),
        }
    }
    if let Some(dir) = &args.dump {
        fs::create_dir_all(dir).map_err(|e| usage(format!("{}: {e}", dir.display())))?;
        for step in [
            Step::Read,
            Step::Regions,
            Step::Classify,
            Step::Shape,
            Step::Params,
        ] {
            if let Some(b) = result.intermediate_bytes(step) {
                write_atomic(&dir.join(result.file_name(step)), &b)?;
            }
        }
    }
    let out = match stop {
        Some(step) => result.intermediate_bytes(step).ok_or_else(|| {
            Fail(
                DEFECT,
                format!("il passo {} non ha scritto nulla", step.name()),
            )
        })?,
        None => result
            .nsd
            .clone()
            .ok_or_else(|| Fail(DEFECT, "nessun .nsd".to_owned()))?,
    };
    if args.validate && stop.is_none() {
        validate(&out)?;
    }
    write_atomic(&args.output, &out)?;
    if let Some(ob) = &result.objects {
        let manual = ob
            .objects
            .iter()
            .filter(|o| o.stitch.get("type").and_then(|t| t.as_str()) == Some("manual"))
            .count();
        eprintln!(
            "{}: {} record, {} oggetti ({} manual) → {}",
            name,
            result.stitches.records.len(),
            ob.objects.len(),
            manual,
            args.output.display()
        );
    }
    Ok(())
}

#[cfg(feature = "validate")]
fn validate(bytes: &[u8]) -> Result<(), Fail> {
    nsd_recognize::validate_nsd(bytes).map_err(|errors| {
        Fail(
            DEFECT,
            format!(
                "il .nsd non rispetta gli schemi (difetto del motore):\n  {}",
                errors.join("\n  ")
            ),
        )
    })
}

#[cfg(not(feature = "validate"))]
fn validate(_: &[u8]) -> Result<(), Fail> {
    Ok(())
}

fn failure(e: Error, path: &Path) -> Fail {
    match e {
        Error::Read(_) | Error::Intermediate(_) => {
            Fail(UNREADABLE, format!("{}: {e}", path.display()))
        }
        Error::SourceMismatch => Fail(USAGE, e.to_string()),
        Error::Write(_) => Fail(DEFECT, e.to_string()),
    }
}

/// Whether two paths name the same file (also when `b` does not exist yet).
fn same_file(a: &Path, b: &Path) -> bool {
    let canon = |p: &Path| -> Option<PathBuf> {
        if let Ok(c) = p.canonicalize() {
            return Some(c);
        }
        let parent = match p.parent() {
            Some(x) if !x.as_os_str().is_empty() => x.to_path_buf(),
            _ => PathBuf::from("."),
        };
        Some(parent.canonicalize().ok()?.join(p.file_name()?))
    };
    match (canon(a), canon(b)) {
        (Some(x), Some(y)) => x == y,
        _ => a == b,
    }
}

/// Writes a temporary file next to `path`, then renames it.
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), Fail> {
    let dir = match path.parent() {
        Some(d) if !d.as_os_str().is_empty() => d.to_path_buf(),
        _ => PathBuf::from("."),
    };
    let name = path
        .file_name()
        .map_or_else(|| "uscita".into(), |n| n.to_string_lossy().into_owned());
    let tmp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    let io = |e: std::io::Error| usage(format!("{}: {e}", path.display()));
    let result = fs::File::create(&tmp)
        .and_then(|mut f| f.write_all(bytes).and_then(|()| f.sync_all()))
        .and_then(|()| fs::rename(&tmp, path));
    if let Err(e) = result {
        let _ = fs::remove_file(&tmp);
        return Err(io(e));
    }
    Ok(())
}
