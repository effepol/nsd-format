//! Reads a DST file and writes its stitches.json on standard output.
//!
//! ```text
//! cargo run -p nsd-rec-read-dst --example dump -- file.dst > stitches.json
//! cargo run -p nsd-rec-read-dst --example dump -- file.dst config.json > stitches.json
//! ```
//!
//! Not the `dst2nsd` command line (milestone M2): only a way to look at real
//! files. A summary goes to standard error.

use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use nsd_rec_model::{to_json_bytes, Command, Config};
use nsd_rec_read_dst::read_dst;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (file, config) = match args.as_slice() {
        [file] => (file, None),
        [file, config] => (file, Some(config)),
        _ => {
            eprintln!("uso: dump FILE.dst [CONFIG.json] > stitches.json");
            return ExitCode::from(2);
        }
    };
    let cfg = match config {
        None => Config::default(),
        Some(path) => match std::fs::read_to_string(path)
            .map_err(|e| e.to_string())
            .and_then(|t| Config::from_json(&t).map_err(|e| e.to_string()))
        {
            Ok(cfg) => cfg,
            Err(e) => {
                eprintln!("{path}: {e}");
                return ExitCode::from(2);
            }
        },
    };
    let bytes = match std::fs::read(file) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("{file}: {e}");
            return ExitCode::from(2);
        }
    };
    let name = Path::new(file)
        .file_name()
        .map_or_else(|| file.clone(), |n| n.to_string_lossy().into_owned());
    let stitches = match read_dst(&bytes, &name, &cfg.read) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{file}: {e}");
            return ExitCode::from(1);
        }
    };
    if std::io::stdout()
        .write_all(&to_json_bytes(&stitches))
        .is_err()
    {
        return ExitCode::from(1);
    }
    let count = |c: Command| stitches.records.iter().filter(|r| r.command == c).count();
    eprintln!(
        "{name}: {} record ({} punti, {} salti, {} cambi colore), {} blocchi, {} rasafili, intestazione {}",
        stitches.records.len(),
        count(Command::Stitch),
        count(Command::Jump),
        count(Command::Color),
        stitches.blocks.len(),
        stitches.trims.len(),
        if stitches.header.present { "sì" } else { "no" },
    );
    for w in &stitches.warnings {
        let at = w.record.map_or(String::new(), |r| format!(" (record {r})"));
        eprintln!("  avviso {}{at}: {}", w.code, w.message);
    }
    ExitCode::SUCCESS
}
