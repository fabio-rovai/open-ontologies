// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! The hand tools under `isabelle/` do not report success for work that did not run.
//!
//! Issue #516, which found three that could.
//!
//! `run_checker.sh` looked for Poly/ML in the macOS app bundle and nowhere else, while
//! `build_native.sh` beside it also asked Isabelle and honoured `POLYDIR`. So the two could
//! disagree about whether the machine had a compiler at all, and on Linux the first one
//! said it had none unless `POLY` was set by hand.
//!
//! `differential_matrix.sh` ran every row through `run_checker.sh || true`, so that a
//! rejected certificate would not stop it, and the same `|| true` swallowed the exit code
//! that means no checker ran. With no Poly/ML it printed nothing and exited 0, and a caller
//! diffing that against the other kernel's output saw an empty file and no error.
//!
//! `OO_Audit.thy` wrote its pass line to a fixed path under `/tmp`, where it outlived a
//! later build that failed.
//!
//! No workflow runs `run_checker.sh` or the matrix, and none builds the session, which is
//! how these lasted. Nothing here needs Isabelle or Poly/ML either: Poly/ML is replaced by a
//! shell script that answers the way `run_checker.sh` expects, and `isabelle` by one that
//! answers the single question the search asks. So this file runs in the plain `cargo test`
//! of every job and has no skip path. What it pins is the scripts' own bookkeeping: which
//! exit codes are verdicts, where the compiler is looked for, and what is said when it is
//! not found. Whether the real checker accepts the right certificates is the business of
//! `cross_kernel_differential_test.rs`.
//!
//! Unix only, because the things under test are `sh` scripts.

#![cfg(unix)]

mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn isabelle_dir() -> PathBuf {
    repo().join("isabelle")
}

fn horn_fixture(name: &str) -> PathBuf {
    repo().join("tests").join("fixtures").join("horn").join(name)
}

fn scratch(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("oo-isabelle-tools-{}-{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Write an executable script. `common::exec_gate` is held across the write for the reason
/// given there: a write that overlaps a fork in another test thread makes Linux refuse to
/// exec the file.
fn write_script(path: &Path, body: &str) {
    let _gate = common::exec_gate();
    std::fs::create_dir_all(path.parent().expect("a script has a directory")).unwrap();
    std::fs::write(path, body).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn run(cmd: &mut Command) -> Output {
    let _gate = common::exec_gate();
    cmd.output().expect("spawn sh")
}

/// `sh isabelle/<script>`, with nothing inherited that decides where Poly/ML is. Each test
/// then sets exactly the variables it is about.
fn tool(script: &str) -> Command {
    let mut cmd = Command::new("sh");
    cmd.arg(isabelle_dir().join(script))
        .current_dir(repo())
        .env_remove("POLY")
        .env_remove("POLYDIR")
        .env_remove("OO_VERBOSE")
        .env_remove("OO_FIXTURES");
    cmd
}

/// A stand-in for Poly/ML, written to `dir/poly`.
///
/// `run_checker.sh` hands the three files over in `OO_RULES`, `OO_ASSERTED` and `OO_CERT`,
/// reads one JSON line back and passes the exit code on. The stand-in picks its answer from
/// the certificate's file name, steered by four variables a test sets, so one script gives
/// every outcome a caller has to tell apart. `marker` goes into the line it prints, so
/// a test can see WHICH stand-in answered.
fn stub_poly(dir: &Path, marker: &str) -> PathBuf {
    let path = dir.join("poly");
    let body = format!(
        r#"#!/bin/sh
name=${{OO_CERT##*/}}
report() {{
  printf '{{"rules":"%s","asserted":"%s","certificate":"%s","strict":"%s","checker":"{marker}"}}\n' \
    "$OO_RULES" "$OO_ASSERTED" "$OO_CERT" "$1"
}}
case "$name" in
  "$STUB_REJECTS")      report "rejected step=0 reason=stub"; exit 1 ;;
  "$STUB_CANNOT_PARSE") report "parse_error"; exit 2 ;;
  "$STUB_SAYS_NOTHING") exit 1 ;;
  "$STUB_DIES_AFTER")   report "ok entailed"; exit 4 ;;
esac
report "ok entailed"
exit 0
"#
    );
    write_script(&path, &body);
    path
}

/// The platform directory name the lookup builds, from the same two `uname` calls.
fn platform() -> String {
    let uname = |flag: &str| {
        let out = Command::new("uname").arg(flag).output().expect("run uname");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    let arch = match uname("-m").as_str() {
        "aarch64" => "arm64".to_string(),
        other => other.to_string(),
    };
    format!("{arch}-{}", uname("-s").to_lowercase())
}

/// An Isabelle installed somewhere the scripts have never heard of: an `isabelle` that
/// answers `getenv -b ISABELLE_HOME`, and under that home a Poly/ML component holding the
/// stand-in. Returns the directory to put first on `PATH` and the platform directory.
fn isabelle_elsewhere(root: &Path, marker: &str) -> (PathBuf, PathBuf) {
    let home = root.join("isabelle-home");
    let polydir = home.join("contrib").join("polyml-0.0.0").join(platform());
    stub_poly(&polydir, marker);
    let bin = root.join("bin");
    write_script(
        &bin.join("isabelle"),
        &format!(
            "#!/bin/sh\n\
             if [ \"$1\" = getenv ] && [ \"$2\" = -b ] && [ \"$3\" = ISABELLE_HOME ]; then\n\
             \x20 printf '%s\\n' '{}'\n\
             \x20 exit 0\n\
             fi\n\
             exit 2\n",
            home.display()
        ),
    );
    (bin, polydir)
}

fn path_with(first: &Path) -> String {
    format!("{}:{}", first.display(), std::env::var("PATH").unwrap_or_default())
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

// ── where Poly/ML is looked for ────────────────────────────────────────────

fn check_good(cmd: &mut Command) -> Output {
    run(cmd
        .arg(horn_fixture("builtin_rules.tsv"))
        .arg(horn_fixture("asserted.tsv"))
        .arg(horn_fixture("good.tsv")))
}

/// Which stand-in answered, or a panic showing what happened instead.
fn answered_by(out: &Output) -> String {
    assert_eq!(
        out.status.code(),
        Some(0),
        "the stand-in accepts, so run_checker.sh exits 0 when it is the one that ran\n\
         stdout:\n{}\nstderr:\n{}",
        stdout(out),
        stderr(out)
    );
    let v: serde_json::Value = serde_json::from_str(stdout(out).trim())
        .unwrap_or_else(|e| panic!("one JSON line expected ({e}):\n{}", stdout(out)));
    v["checker"].as_str().expect("a checker field").to_string()
}

/// Isabelle anywhere but `/Applications`. The app-bundle glob was the whole search, so on
/// Linux this exited 3, and on a Mac it ran the bundle's Poly/ML whatever `isabelle` said.
#[test]
fn run_checker_asks_isabelle_where_poly_ml_is() {
    let root = scratch("getenv");
    let (bin, _) = isabelle_elsewhere(&root, "found-through-isabelle");
    let out = check_good(tool("run_checker.sh").env("PATH", path_with(&bin)));
    assert_eq!(answered_by(&out), "found-through-isabelle");
}

/// The order `build_native.sh` documents, with the one variable that is `run_checker.sh`'s
/// own in front of it: an explicit `POLY`, then `POLYDIR`, then Isabelle.
#[test]
fn an_explicit_poly_wins_then_polydir_then_isabelle() {
    let root = scratch("order");
    let (bin, _) = isabelle_elsewhere(&root, "isabelle");
    let polydir = root.join("polydir");
    stub_poly(&polydir, "polydir");
    let explicit = stub_poly(&root.join("explicit"), "explicit");

    let out = check_good(
        tool("run_checker.sh")
            .env("PATH", path_with(&bin))
            .env("POLYDIR", &polydir)
            .env("POLY", &explicit),
    );
    assert_eq!(answered_by(&out), "explicit");

    let out =
        check_good(tool("run_checker.sh").env("PATH", path_with(&bin)).env("POLYDIR", &polydir));
    assert_eq!(answered_by(&out), "polydir");
}

/// A `POLY` that is set is a decision, and falling back to a search would run a different
/// compiler from the one asked for. It is refused, by name.
#[test]
fn run_checker_refuses_a_poly_that_cannot_be_run_and_names_it() {
    let root = scratch("notexec");
    let (bin, _) = isabelle_elsewhere(&root, "isabelle");

    let plain = root.join("not-executable").join("poly");
    {
        let _gate = common::exec_gate();
        std::fs::create_dir_all(plain.parent().unwrap()).unwrap();
        std::fs::write(&plain, "#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(&plain, std::fs::Permissions::from_mode(0o644)).unwrap();
    }
    let directory = root.join("a-directory");
    std::fs::create_dir_all(&directory).unwrap();
    let missing = root.join("missing").join("poly");

    for poly in [&plain, &directory, &missing] {
        // A usable Poly/ML is one step down the search, and must NOT be used.
        let out = check_good(tool("run_checker.sh").env("PATH", path_with(&bin)).env("POLY", poly));
        assert_eq!(
            out.status.code(),
            Some(3),
            "POLY={}\nstdout:\n{}\nstderr:\n{}",
            poly.display(),
            stdout(&out),
            stderr(&out)
        );
        assert!(stdout(&out).is_empty(), "POLY={}\n{}", poly.display(), stdout(&out));
        assert!(
            stderr(&out).contains(&poly.display().to_string()),
            "POLY={} is not named in:\n{}",
            poly.display(),
            stderr(&out)
        );
    }
}

/// One search, two scripts. From the same environment `build_native.sh` arrives at the
/// directory `run_checker.sh` ran Poly/ML from. It then stops, because the stand-in has no
/// archives to link against, and the message it stops with names the directory.
#[test]
fn build_native_and_run_checker_find_the_same_directory() {
    let root = scratch("shared");
    let (bin, polydir) = isabelle_elsewhere(&root, "shared");

    let out = check_good(tool("run_checker.sh").env("PATH", path_with(&bin)));
    assert_eq!(answered_by(&out), "shared");

    let exe = root.join("out").join("oo-horn-isabelle");
    let out = run(tool("build_native.sh").arg(&exe).env("PATH", path_with(&bin)));
    assert_eq!(
        out.status.code(),
        Some(3),
        "stdout:\n{}\nstderr:\n{}",
        stdout(&out),
        stderr(&out)
    );
    assert!(
        stderr(&out).contains(&format!("{} has poly but no libpolymain.a", polydir.display())),
        "build_native.sh should have reached {} and found nothing to link:\n{}",
        polydir.display(),
        stderr(&out)
    );
    assert!(!exe.exists(), "nothing was linked, so nothing is written");
}

// ── the matrix ─────────────────────────────────────────────────────────────

/// How many rows the matrix has, read from the script so that adding one does not turn
/// this file red and removing all of them does.
fn rows_in_the_matrix() -> usize {
    let text = std::fs::read_to_string(isabelle_dir().join("differential_matrix.sh"))
        .expect("isabelle/differential_matrix.sh must be readable");
    let rows = text.lines().filter(|l| l.starts_with("row ")).count();
    assert!(rows >= 23, "the matrix had 23 rows when this was written and now has {rows}");
    rows
}

/// The certificate each printed line is about, in order.
fn certificates(out: &Output) -> Vec<String> {
    stdout(out)
        .lines()
        .map(|line| {
            let v: serde_json::Value =
                serde_json::from_str(line).unwrap_or_else(|e| panic!("not JSON ({e}): {line}"));
            let cert = v["certificate"].as_str().expect("a certificate field");
            cert.rsplit('/').next().unwrap_or(cert).to_string()
        })
        .collect()
}

/// The command in the issue. It printed nothing and exited 0.
#[test]
fn the_matrix_fails_when_poly_ml_is_missing_and_names_the_path() {
    let out = run(tool("differential_matrix.sh").env("POLY", "/nonexistent/poly"));
    assert_eq!(
        out.status.code(),
        Some(3),
        "no checker ran, so the matrix must not exit 0\nstdout:\n{}\nstderr:\n{}",
        stdout(&out),
        stderr(&out)
    );
    assert!(stdout(&out).is_empty(), "no row was checked, so none is printed:\n{}", stdout(&out));
    assert!(
        stderr(&out).contains("/nonexistent/poly"),
        "the reason must name the path that was tried:\n{}",
        stderr(&out)
    );
}

/// What the `|| true` was for, and it still holds: most rows of the matrix are forgeries,
/// and a rejection or a parse error is a verdict, not a failure to run.
#[test]
fn a_rejected_row_and_a_parse_error_neither_stop_the_matrix_nor_fail_it() {
    let dir = scratch("verdicts");
    let poly = stub_poly(&dir, "stub");
    let out = run(tool("differential_matrix.sh")
        .env("POLY", &poly)
        .env("STUB_REJECTS", "bad_index.tsv")
        .env("STUB_CANNOT_PARSE", "bad_binding.tsv"));
    assert_eq!(
        out.status.code(),
        Some(0),
        "exit 1 and exit 2 from run_checker.sh are verdicts\nstderr:\n{}",
        stderr(&out)
    );
    let certs = certificates(&out);
    assert_eq!(certs.len(), rows_in_the_matrix(), "one line per row:\n{}", stdout(&out));
    let text = stdout(&out);
    let line_for = |cert: &str| {
        text.lines().find(|l| l.contains(&format!("/{cert}\""))).unwrap_or_else(|| {
            panic!("no line for {cert}:\n{text}");
        })
    };
    assert!(line_for("bad_index.tsv").contains("rejected"), "{text}");
    assert!(line_for("bad_binding.tsv").contains("parse_error"), "{text}");
    // The rows after the two refusals ran: the last row of the script is the last line.
    assert_eq!(certs.last().map(String::as_str), Some("bad_maxqc3_ghost.tsv"), "{text}");
}

/// A row whose checker produced no report. `run_checker.sh` turns that into exit 3
/// whatever Poly/ML's own exit code was, and here it was 1, which read alone is "rejected".
#[test]
fn a_row_the_checker_could_not_run_fails_the_matrix_and_is_named() {
    let dir = scratch("unchecked");
    let poly = stub_poly(&dir, "stub");
    let out = run(tool("differential_matrix.sh")
        .env("POLY", &poly)
        .env("STUB_SAYS_NOTHING", "bad_order.tsv"));
    assert_eq!(
        out.status.code(),
        Some(3),
        "one row was not checked, so the matrix is incomplete and must say so by its exit \
         status\nstderr:\n{}",
        stderr(&out)
    );
    assert!(
        stderr(&out).lines().any(|l| l.contains("bad_order.tsv") && l.contains("exit 3")),
        "the row that was not checked must be named, with the code it failed with:\n{}",
        stderr(&out)
    );
    // Every other row is still there, the ones after it included.
    let certs = certificates(&out);
    assert_eq!(certs.len(), rows_in_the_matrix() - 1, "{}", stdout(&out));
    assert!(!certs.iter().any(|c| c == "bad_order.tsv"), "{}", stdout(&out));
    assert_eq!(certs.last().map(String::as_str), Some("bad_maxqc3_ghost.tsv"), "{}", stdout(&out));
}

/// The boundary from the other side: a report WAS printed, and the exit code is one the
/// contract does not have. The line is on stdout and the run still fails.
#[test]
fn an_exit_code_that_is_not_a_verdict_fails_the_matrix() {
    let dir = scratch("exit4");
    let poly = stub_poly(&dir, "stub");
    let out = run(tool("differential_matrix.sh")
        .env("POLY", &poly)
        .env("STUB_DIES_AFTER", "good_chain.tsv"));
    assert_eq!(out.status.code(), Some(3), "stderr:\n{}", stderr(&out));
    assert!(
        stderr(&out).lines().any(|l| l.contains("good_chain.tsv") && l.contains("exit 4")),
        "{}",
        stderr(&out)
    );
    assert_eq!(certificates(&out).len(), rows_in_the_matrix(), "{}", stdout(&out));
}

// ── the audit ──────────────────────────────────────────────────────────────

/// `OO_Audit.thy` wrote its pass line to `/tmp/oo_audit_result.txt`. A build that failed
/// left the last pass standing there, and a build whose SECOND gate failed had already
/// written a fresh one. The build's exit status and its log are the result; no theory
/// writes a file of its own.
#[test]
fn no_theory_writes_a_file_of_its_own() {
    let mut theories = 0;
    let mut wrong = Vec::new();
    for entry in std::fs::read_dir(isabelle_dir()).expect("isabelle/ must be readable") {
        let path = entry.expect("readable dir entry").path();
        if path.extension().and_then(|e| e.to_str()) != Some("thy") {
            continue;
        }
        theories += 1;
        let text = std::fs::read_to_string(&path).expect("theory must be readable");
        for (n, line) in text.lines().enumerate() {
            if ["File.write", "File.append", "\"/tmp/"].iter().any(|bad| line.contains(bad)) {
                wrong.push(format!(
                    "{}:{}: {}",
                    path.file_name().expect("file name").to_string_lossy(),
                    n + 1,
                    line.trim()
                ));
            }
        }
    }
    assert!(theories >= 11, "only {theories} theories found under isabelle/, so the scan is broken");
    assert!(
        wrong.is_empty(),
        "These lines write a file from inside a theory, or name a path under /tmp:\n  {}",
        wrong.join("\n  ")
    );
}
