//! The scope gate for `lean/AxiomAudit.lean`.
//!
//! `AxiomAudit` can only audit the modules its environment contains, so its
//! contract is "every library module under `lean/` except itself is imported" —
//! a claim that goes stale the moment somebody adds a file and forgets the
//! import, as it did once already (`OOCert.HornParse` was in no imported root).
//! This test makes the claim enforceable: it walks `lean/**/*.lean`, computes
//! the import closure of `AxiomAudit`, and fails if any non-executable module
//! (other than `AxiomAudit` itself) is outside it.
//!
//! Two boundaries are stated rather than enforced here:
//!
//! - The ten executable entry modules are excluded. Each declares a root-level
//!   `main`, and a Lean environment cannot contain two of those, so they cannot
//!   be imported into this single audit environment. They are outside the audit:
//!   their declarations are not axiom-audited by it. Their roots are still
//!   required to stay out of `r4RepoRoots`, so the filter's exclusion is
//!   explicit rather than accidental.
//! - `AxiomAudit.lean` itself is a library module that its own `#eval` walk
//!   cannot reach: a theorem added there, before or after the walk, is outside
//!   the check. That exception is stated, not tested. The audit covers every
//!   library module except the auditor.
//!
//! Finally, the test parses `r4RepoRoots` out of `AxiomAudit.lean` and fails if
//! an audited module's first name component is not listed, because the audit's
//! module filter is root-based and would skip an unlisted module.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Executable entry points: cannot be imported together because each declares a
/// root-level `main`. They are outside the audit; this list only keeps them out
/// of the library-import requirement below.
const EXECUTABLE_MODULES: [&str; 10] = [
    "DlMain",
    "DlRefuteMain",
    "FoMain",
    "FolMain",
    "HMain",
    "LratMain",
    "Main",
    "MatCertMain",
    "RefuteMain",
    "ShaclMain",
];

fn manifest_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

fn lean_root() -> PathBuf {
    manifest_dir().join("lean")
}

fn collect_lean_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries = fs::read_dir(dir).unwrap_or_else(|e| panic!("read_dir {}: {e}", dir.display()));
    for entry in entries {
        let entry = entry.expect("directory entry");
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if path.is_dir() {
            if name.starts_with('.') || name == "lake" {
                continue;
            }
            collect_lean_files(&path, out);
        } else if name.ends_with(".lean") {
            out.push(path);
        }
    }
}

/// `lean/OOCert/HornParse.lean` becomes `OOCert.HornParse`.
fn module_name(root: &Path, path: &Path) -> String {
    let rel = path.strip_prefix(root).expect("path under lean root");
    let mut parts: Vec<String> = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    let file = parts.pop().expect("file name");
    let stem = file.strip_suffix(".lean").expect("lean file");
    parts.push(stem.to_string());
    parts.join(".")
}

fn modules() -> BTreeMap<String, PathBuf> {
    let root = lean_root();
    let mut files = Vec::new();
    collect_lean_files(&root, &mut files);
    files.sort();
    let mut map = BTreeMap::new();
    for path in files {
        let name = module_name(&root, &path);
        let previous = map.insert(name.clone(), path.clone());
        assert!(
            previous.is_none(),
            "two files map to module {name}: {} and {}",
            previous.unwrap().display(),
            path.display()
        );
    }
    map
}

/// Blank Lean block comments (`/- ... -/`, nested) and line comments, preserving
/// newlines. Only the import parser consumes this; it is deliberately not a
/// source lexer for declarations.
///
/// A doc comment is not a comment to Lean's lexer. `/--` and `/-!` at the top
/// level are tokens, so the header ends there: the output stops at the opener,
/// which is kept as text so `parse_imports` sees a non-import and returns.
/// Blanking one as whitespace let `/--/` close at once and read the imports
/// written inside it, which Lean never imports.
fn strip_comments(source: &str) -> String {
    let chars: Vec<char> = source.chars().collect();
    let mut out = String::with_capacity(source.len());
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '/' && chars.get(i + 1) == Some(&'-') {
            if matches!(chars.get(i + 2), Some('-' | '!')) {
                out.push_str("/--");
                break;
            }
            let mut depth = 1usize;
            i += 2;
            while i < chars.len() && depth > 0 {
                match (chars[i], chars.get(i + 1)) {
                    ('/', Some('-')) => {
                        depth += 1;
                        i += 2;
                    }
                    ('-', Some('/')) => {
                        depth -= 1;
                        i += 2;
                    }
                    ('\n', _) => {
                        out.push('\n');
                        i += 1;
                    }
                    _ => i += 1,
                }
            }
            continue;
        }
        if chars[i] == '-' && chars.get(i + 1) == Some(&'-') {
            i += 2;
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// Import lines are read from the module HEADER only. After comments are removed,
/// blank lines and a line that is exactly `prelude` are skipped; `import` and
/// `public import` commands are accepted, including several adjacent commands on
/// one line, until the first non-import command. That command may follow an
/// import on the same line, and it ends the header immediately: no later line is
/// inspected, so a declaration and any string literal it carries are never
/// scanned.
fn parse_imports(source: &str) -> Vec<String> {
    let stripped = strip_comments(source);
    let mut imports = Vec::new();
    for line in stripped.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed == "prelude" {
            continue;
        }
        let mut rest = trimmed;
        loop {
            let Some(after) = rest
                .strip_prefix("public import ")
                .or_else(|| rest.strip_prefix("import "))
            else {
                return imports;
            };
            let after = after.trim_start();
            let (module, tail) = match after.find(char::is_whitespace) {
                Some(index) => (&after[..index], after[index..].trim_start()),
                None => (after, ""),
            };
            if !module.is_empty() {
                imports.push(module.to_string());
            }
            if tail.is_empty() {
                break;
            }
            rest = tail;
        }
    }
    imports
}

fn imports(path: &Path) -> Vec<String> {
    let source =
        fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    parse_imports(&source)
}

fn first_component(name: &str) -> &str {
    name.split('.').next().unwrap_or(name)
}

fn is_executable(module: &str) -> bool {
    EXECUTABLE_MODULES.contains(&module)
}

/// Pull the `[...]` list out of `def r4RepoRoots : List Name := [...]`.
fn repo_roots(audit_source: &str) -> BTreeSet<String> {
    let start = audit_source
        .find("def r4RepoRoots")
        .expect("AxiomAudit.lean declares r4RepoRoots");
    let open = audit_source[start..]
        .find('[')
        .map(|i| start + i)
        .expect("r4RepoRoots has a list literal");
    let close = audit_source[open..]
        .find(']')
        .map(|i| open + i)
        .expect("r4RepoRoots list literal closes");
    audit_source[open + 1..close]
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.trim_matches('"').trim_matches('`').to_string())
        .collect()
}

#[test]
fn every_library_module_is_imported_by_the_axiom_audit() {
    let modules = modules();
    let audit_path = modules
        .get("AxiomAudit")
        .expect("lean/AxiomAudit.lean exists");
    let audit_source = fs::read_to_string(audit_path).expect("read AxiomAudit.lean");

    let mut reachable: BTreeSet<String> = BTreeSet::new();
    let mut queue: Vec<String> = vec!["AxiomAudit".to_string()];
    while let Some(module) = queue.pop() {
        if !reachable.insert(module.clone()) {
            continue;
        }
        let Some(path) = modules.get(&module) else {
            // An import outside `lean/` (Lean, Std, ...) is not our business.
            continue;
        };
        for imported in imports(path) {
            if modules.contains_key(&imported) && !reachable.contains(&imported) {
                queue.push(imported);
            }
        }
    }

    let missing: Vec<&String> = modules
        .keys()
        .filter(|m| m.as_str() != "AxiomAudit" && !is_executable(m) && !reachable.contains(*m))
        .collect();
    assert!(
        missing.is_empty(),
        "lean/AxiomAudit.lean does not import {} library module(s); a `sorry` there would be outside the audit: {missing:?}",
        missing.len()
    );

    let roots = repo_roots(&audit_source);
    assert!(!roots.is_empty(), "r4RepoRoots parsed empty");
    assert!(
        roots.contains("AxiomAudit"),
        "AxiomAudit must list its own root in r4RepoRoots so the root check below is uniform"
    );
    let unfiltered: Vec<&String> = modules
        .keys()
        .filter(|m| !is_executable(m) && !roots.contains(first_component(m)))
        .collect();
    assert!(
        unfiltered.is_empty(),
        "{} audited module(s) have a root missing from r4RepoRoots, so AxiomAudit's filter skips them: {unfiltered:?}",
        unfiltered.len()
    );
    for module in EXECUTABLE_MODULES {
        assert!(
            !roots.contains(first_component(module)),
            "{module} is an executable entry point and must stay out of r4RepoRoots; the audit does not import it, so it is outside the audit"
        );
    }
}

/// The audit is a gate only while three things hold that no Lean build checks:
/// `lake build` runs it, its allowlist is the three standard axioms, and the
/// CI kernel replay names every module the audit cannot (the executables) as
/// well as every one it can. `leanchecker` without `--fresh` reads each name as
/// a module prefix, so a root covers its modules; with `--fresh` it takes one
/// exact module per run, which is how the first version of the step replayed
/// four roots and missed the refutation layer, Lrat and Fo.
#[test]
fn the_audit_runs_by_default_and_ci_replays_every_module() {
    let lakefile = fs::read_to_string(lean_root().join("lakefile.toml")).expect("read lakefile");
    let defaults = lakefile
        .lines()
        .find(|l| l.trim_start().starts_with("defaultTargets"))
        .expect("lakefile.toml declares defaultTargets");
    assert!(
        defaults.contains("\"AxiomAudit\""),
        "AxiomAudit must stay in defaultTargets, or a bare `lake build` (what CI runs) skips the audit: {defaults}"
    );

    let audit = fs::read_to_string(lean_root().join("AxiomAudit.lean")).expect("read AxiomAudit.lean");
    let allow = audit
        .lines()
        .find(|l| l.starts_with("def r4AllowedAxioms"))
        .expect("AxiomAudit.lean declares r4AllowedAxioms");
    assert_eq!(
        allow.trim(),
        "def r4AllowedAxioms : List Name := [`propext, `Classical.choice, `Quot.sound]",
        "the allowlist is the trust base; widening it is a decision, not an edit"
    );

    let ci = fs::read_to_string(manifest_dir().join(".github/workflows/ci.yml")).expect("read ci.yml");
    let replay: Vec<&str> = ci
        .lines()
        .filter_map(|l| l.split_once("lake env leanchecker").map(|(_, rest)| rest))
        .flat_map(str::split_whitespace)
        .collect();
    assert!(!replay.is_empty(), "ci.yml no longer runs `lake env leanchecker`");
    assert!(
        !replay.contains(&"--fresh"),
        "`--fresh` replays exactly one module per name, so a root name would cover one file: {replay:?}"
    );
    let named: BTreeSet<&str> = replay.into_iter().collect();
    let missing: Vec<String> = repo_roots(&audit)
        .into_iter()
        .chain(EXECUTABLE_MODULES.iter().map(|m| m.to_string()))
        .filter(|m| !named.contains(m.as_str()))
        .collect();
    assert!(
        missing.is_empty(),
        "the CI leanchecker replay does not name {missing:?}; their modules would not be replayed"
    );
}

#[cfg(test)]
mod import_tests {
    use super::*;

    #[test]
    fn parses_plain_indented_and_public_imports() {
        let source = "import A\npublic import B\n   import C\n\timport D\n";
        assert_eq!(parse_imports(source), ["A", "B", "C", "D"]);
    }

    #[test]
    fn commented_out_import_is_not_an_import() {
        let source = "/- import OOCert.Hidden -/\n-- import OOCert.AlsoHidden\n/-\nimport OOCert.NestedHidden\n-/\nimport OOCert.Visible\n";
        assert_eq!(parse_imports(source), ["OOCert.Visible"]);
        assert_eq!(
            parse_imports("/- import OOCert.Hidden -/\n"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn raw_string_decoy_after_a_def_is_not_an_import() {
        // The reviewer's repro: the real HornParse import is removed, and a raw
        // string elsewhere in the file contains the text of that import. The
        // `def` ends the header before the literal is ever read.
        let source = "import OOCert.Visible\n\ndef importDecoy : String := r#\"\nimport OOCert.HornParse\n\"#\n";
        assert_eq!(parse_imports(source), ["OOCert.Visible"]);
    }

    #[test]
    fn ordinary_string_decoy_after_a_def_is_not_an_import() {
        let source = "import OOCert.Visible\n\ndef s : String := \"import OOCert.Hidden\"\n";
        assert_eq!(parse_imports(source), ["OOCert.Visible"]);
    }

    #[test]
    fn same_line_non_import_command_ends_the_header() {
        // Same line as an import: Lean ends the header at `def`, so the raw
        // string that follows (and the fake import inside it) is never read.
        let raw = "import Fol def importDecoy : String := r#\"\nimport OOCert.HornParse\n\"#\nimport Dl\n";
        assert_eq!(parse_imports(raw), ["Fol"]);
        let ordinary = "import Fol def s : String := \"import OOCert.Hidden\"\n";
        assert_eq!(parse_imports(ordinary), ["Fol"]);
    }

    #[test]
    fn adjacent_same_line_imports_are_both_read() {
        assert_eq!(
            parse_imports("import Fol import OOCert.HornParse\n"),
            ["Fol", "OOCert.HornParse"]
        );
    }

    #[test]
    fn trailing_comment_after_an_import_does_not_end_the_header() {
        let source = "import Fol -- a trailing comment\nimport Dl\n";
        assert_eq!(parse_imports(source), ["Fol", "Dl"]);
    }

    #[test]
    fn a_doc_comment_ends_the_header() {
        // Lean lexes `/--` and `/-!` as doc-comment TOKENS, not whitespace, so
        // the header ends at them. The review's repro: `/--/` was blanked as a
        // complete comment, the import inside the doc comment was read as
        // real, and a module Lean never imported counted as audited.
        let decoy = "import OOCert.Visible\n/--/\nimport Shacl.Orphan\n-/\ndef dummy : Nat := 1\n";
        assert_eq!(parse_imports(decoy), ["OOCert.Visible"]);
        let module_doc = "import OOCert.Visible\n/-! notes -/\nimport Shacl.Orphan\n";
        assert_eq!(parse_imports(module_doc), ["OOCert.Visible"]);
        let same_line = "import OOCert.Visible /-- doc -/ def x : Nat := 1\n";
        assert_eq!(parse_imports(same_line), ["OOCert.Visible"]);
        // Nested inside a plain comment, `/--/` is an opener and a closer, as
        // in Lean's lexer, so the plain comment still ends where it says.
        assert_eq!(parse_imports("/- /--/ -/\nimport Dl\n"), ["Dl"]);
    }

    #[test]
    fn prelude_with_trailing_content_ends_the_header() {
        assert_eq!(
            parse_imports("prelude def x : Nat := 1\nimport Dl\n"),
            Vec::<String>::new()
        );
    }
}
