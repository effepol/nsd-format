//! `dst2nsd` (CONTRATTO.md §3.8, §4.8; brief M2): X.1–X.4, M2.4.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use nsd_rec_testkit::check;

const STEPS: [(&str, &str, &str); 5] = [
    ("read", "stitches.json", "stitches"),
    ("regions", "regions.json", "regions"),
    ("classify", "classified.json", "classified"),
    ("shape", "shapes.json", "shapes"),
    ("params", "objects.json", "objects"),
];

fn dst2nsd(args: &[&dyn AsRef<std::ffi::OsStr>]) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_dst2nsd"));
    for a in args {
        c.arg(a);
    }
    c.output().unwrap()
}

/// A fresh empty folder under the target directory.
fn folder(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn example(dir: &Path) -> PathBuf {
    let path = dir.join("esempio.dst");
    std::fs::copy(
        check::repo_root().join("spec/recognition/examples/esempio.dst"),
        &path,
    )
    .unwrap();
    path
}

fn code(o: &Output) -> i32 {
    o.status.code().unwrap()
}

/// X.1: exit 0 and the .nsd written; no temporary file left.
#[test]
fn x1_convert() {
    let dir = folder("x1");
    let input = example(&dir);
    let out = dir.join("a.nsd");
    let o = dst2nsd(&[&input, &"-o", &out]);
    assert_eq!(code(&o), 0, "{}", String::from_utf8_lossy(&o.stderr));
    let bytes = std::fs::read(&out).unwrap();
    check::assert_valid("nsd", &bytes);
    let left: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(left.iter().all(|n| !n.ends_with(".tmp")), "{left:?}");
}

/// X.2: `--dump` writes the five intermediates, valid. X.3 and M2.4: every
/// one of them restarts with `--from` and gives the same bytes.
#[test]
fn x2_x3_m2_4_dump_and_restart() {
    for f in check::dst_files().into_iter().take(12) {
        let dir = folder(&format!("dump-{}", f.name));
        let input = dir.join(f.file_name());
        std::fs::write(&input, f.bytes()).unwrap();
        let out = dir.join("intero.nsd");
        let dump = dir.join("out");
        let o = dst2nsd(&[&input, &"-o", &out, &"--dump", &dump]);
        assert_eq!(code(&o), 0, "{}", String::from_utf8_lossy(&o.stderr));
        let full = std::fs::read(&out).unwrap();
        for (_, file, kind) in STEPS {
            let bytes = std::fs::read(dump.join(file)).unwrap();
            check::assert_valid(kind, &bytes);
            let again = dir.join(format!("da-{file}.nsd"));
            let o = dst2nsd(&[&input, &"-o", &again, &"--from", &dump.join(file)]);
            assert_eq!(code(&o), 0, "{}", String::from_utf8_lossy(&o.stderr));
            assert_eq!(
                std::fs::read(&again).unwrap(),
                full,
                "{}: --from {file}",
                f.name
            );
        }
    }
}

/// `--stop-after`: `-o` receives the intermediate of that step, the same as
/// in `--dump`.
#[test]
fn stop_after() {
    let dir = folder("stop");
    let input = example(&dir);
    let dump = dir.join("out");
    let o = dst2nsd(&[&input, &"-o", &dir.join("a.nsd"), &"--dump", &dump]);
    assert_eq!(code(&o), 0);
    for (step, file, kind) in STEPS {
        let out = dir.join(format!("solo-{step}.json"));
        let o = dst2nsd(&[&input, &"-o", &out, &"--stop-after", &step]);
        assert_eq!(code(&o), 0, "{}", String::from_utf8_lossy(&o.stderr));
        let bytes = std::fs::read(&out).unwrap();
        check::assert_valid(kind, &bytes);
        assert_eq!(bytes, std::fs::read(dump.join(file)).unwrap(), "{step}");
    }
    // --from a later step than --stop-after: wrong use.
    let o = dst2nsd(&[
        &input,
        &"-o",
        &dir.join("x.json"),
        &"--from",
        &dump.join("shapes.json"),
        &"--stop-after",
        &"regions",
    ]);
    assert_eq!(code(&o), 1);
}

/// X.4: unreadable file → 2; `-o` equal to the input → 1; existing output
/// without `--force` → 1 and nothing written; with `--force` → 0.
#[test]
fn x4_exit_codes() {
    let dir = folder("x4");
    let input = example(&dir);
    let original = std::fs::read(&input).unwrap();

    let empty = dir.join("vuoto.dst");
    std::fs::write(&empty, b"").unwrap();
    assert_eq!(code(&dst2nsd(&[&empty, &"-o", &dir.join("v.nsd")])), 2);
    assert_eq!(
        code(&dst2nsd(&[
            &dir.join("manca.dst"),
            &"-o",
            &dir.join("m.nsd")
        ])),
        2
    );
    assert!(!dir.join("v.nsd").exists());

    let o = dst2nsd(&[&input, &"-o", &input]);
    assert_eq!(code(&o), 1);
    let o = dst2nsd(&[&input, &"-o", &input, &"--force"]);
    assert_eq!(code(&o), 1);
    assert_eq!(std::fs::read(&input).unwrap(), original);

    let out = dir.join("c'è.nsd");
    std::fs::write(&out, b"vecchio").unwrap();
    let o = dst2nsd(&[&input, &"-o", &out]);
    assert_eq!(code(&o), 1);
    assert_eq!(std::fs::read(&out).unwrap(), b"vecchio");
    let o = dst2nsd(&[&input, &"-o", &out, &"--force"]);
    assert_eq!(code(&o), 0);
    check::assert_valid("nsd", &std::fs::read(&out).unwrap());

    // Wrong options, wrong configuration, wrong step: 1.
    assert_eq!(code(&dst2nsd(&[&input])), 1);
    assert_eq!(
        code(&dst2nsd(&[&input, &"-o", &dir.join("z.nsd"), &"--boh"])),
        1
    );
    let bad = dir.join("cfg.json");
    std::fs::write(&bad, "{\"read\":{\"trimJumps\":0}}").unwrap();
    assert_eq!(
        code(&dst2nsd(&[
            &input,
            &"-o",
            &dir.join("z.nsd"),
            &"--config",
            &bad
        ])),
        1
    );
    assert_eq!(
        code(&dst2nsd(&[
            &input,
            &"-o",
            &dir.join("z.nsd"),
            &"--stop-after",
            &"tutto"
        ])),
        1
    );
    // An unreadable intermediate: 2. One of another DST: 1 (source.mismatch).
    std::fs::write(dir.join("rotto.json"), b"{").unwrap();
    assert_eq!(
        code(&dst2nsd(&[
            &input,
            &"-o",
            &dir.join("z.nsd"),
            &"--from",
            &dir.join("rotto.json")
        ])),
        2
    );
    let other = dir.join("altro.dst");
    std::fs::write(&other, nsd_rec_testkit::build("st 10 0\nend").unwrap()).unwrap();
    let st = dir.join("altro-stitches.json");
    assert_eq!(
        code(&dst2nsd(&[&other, &"-o", &st, &"--stop-after", &"read"])),
        0
    );
    let o = dst2nsd(&[&input, &"-o", &dir.join("z.nsd"), &"--from", &st]);
    assert_eq!(code(&o), 1);
    assert!(String::from_utf8_lossy(&o.stderr).contains("source.mismatch"));
    assert!(!dir.join("z.nsd").exists());
}

/// A configuration file changes the result; `--validate` checks the output.
#[test]
fn config_and_validate() {
    let dir = folder("cfg");
    let input = dir.join("p.dst");
    std::fs::write(
        &input,
        nsd_rec_testkit::build("st 25 0\nst 25 0\njump 2 2\njump -4 -4\njump 52 2\nst 25 0\nend")
            .unwrap(),
    )
    .unwrap();
    let cfg = dir.join("cfg.json");
    std::fs::write(&cfg, "{\"read\":{\"trimJumps\":4}}").unwrap();
    let out = dir.join("p.nsd");
    // --validate needs the cargo feature `validate` (CI: --all-features).
    let o = dst2nsd(&[&input, &"-o", &out, &"--config", &cfg, &"--validate"]);
    if cfg!(feature = "validate") {
        assert_eq!(code(&o), 0, "{}", String::from_utf8_lossy(&o.stderr));
    } else {
        assert_eq!(code(&o), 1);
        assert!(!out.exists());
        let o = dst2nsd(&[&input, &"-o", &out, &"--config", &cfg]);
        assert_eq!(code(&o), 0, "{}", String::from_utf8_lossy(&o.stderr));
    }
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap();
    assert_eq!(v["objects"][0]["link"], "jump");
}

/// Warnings go to the standard error, and the exit code stays 0.
#[test]
fn warnings_exit_zero() {
    let dir = folder("avvisi");
    let input = dir.join("w.dst");
    std::fs::write(
        &input,
        nsd_rec_testkit::build("field ST 999\nst 10 0\nst 10 0\nend").unwrap(),
    )
    .unwrap();
    let o = dst2nsd(&[&input, &"-o", &dir.join("w.nsd")]);
    assert_eq!(code(&o), 0);
    assert!(String::from_utf8_lossy(&o.stderr).contains("header.stCount"));
}

/// K.11: `--mode commands` writes segments.json as step 2 and only
/// `manual`; an unknown mode is wrong use.
#[test]
fn k11_mode() {
    let dir = folder("mode");
    let input = example(&dir);
    let (out, dump) = (dir.join("a.nsd"), dir.join("out"));
    let mode =
        |m: &str, out: &Path| dst2nsd(&[&input, &"-o", &out, &"--mode", &m, &"--dump", &dump]);
    assert_eq!(code(&mode("commands", &out)), 0);
    assert!(dump.join("segments.json").exists());
    assert!(!dump.join("regions.json").exists());
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap();
    let objects = v["objects"].as_array().unwrap();
    assert!(objects.iter().all(|o| o["stitch"]["type"] == "manual"));
    assert_eq!(code(&mode("altro", &dir.join("b.nsd"))), 1);
}

/// X.5: PES and JEF, with the same command; from the bytes, not from the name.
#[test]
fn x5_other_formats() {
    let dir = folder("x5");
    let files = check::repo_root().join("engine/tests/formati");
    for (file, name, format) in [
        ("originali/random1-brother-v6.pes", "a.pes", "pes"),
        ("originali/random1-janome.jef", "b.jef", "jef"),
        ("originali/random1-janome.jef", "c.dst", "jef"),
        ("novastitch/501-quadrato-tatami.pes", "d", "pes"),
    ] {
        let input = dir.join(name);
        std::fs::copy(files.join(file), &input).unwrap();
        let out = dir.join(format!("{name}.nsd"));
        let o = dst2nsd(&[&input, &"-o", &out]);
        assert_eq!(code(&o), 0, "{}", String::from_utf8_lossy(&o.stderr));
        let bytes = std::fs::read(&out).unwrap();
        check::assert_valid("nsd", &bytes);
        let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        let source = &v["nova"]["ext"]["io.github.effepol.recognition"]["source"];
        assert_eq!(source["format"], format, "{name}");
        assert_eq!(source["name"], name);
    }
    // X.4 for a PES with nothing inside.
    let input = dir.join("vuoto.pes");
    std::fs::write(&input, b"#PES0001").unwrap();
    let o = dst2nsd(&[&input, &"-o", &dir.join("vuoto.nsd")]);
    assert_eq!(code(&o), 2);
}
