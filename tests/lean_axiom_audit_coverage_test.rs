//! The scope gate for `lean/AxiomAudit.lean`.
//!
//! `AxiomAudit` can only audit the modules its environment contains, so its
//! contract is "every library module under `lean/` is imported" — a claim that
//! goes stale the moment somebody adds a file and forgets the import, as it did
//! once already (`OOCert.HornParse` was in no imported root). This test makes
//! the claim enforceable: it walks `lean/**/*.lean`, computes the import
//! closure of `AxiomAudit`, and fails if any non-executable module (other than
//! `AxiomAudit` itself) is outside it.
//!
//! The ten executable modules are the deliberate exception. Each declares a
//! root-level `main`, and a Lean environment cannot contain two of those, so
//! they cannot be imported into this single audit environment. The exclusion is
//! only safe while they hold no proofs: this test scans each one with a small
//! Lean lexer for `theorem`/`lemma` declarations (`private`, attributed and
//! modified declarations included), so a proof added there fails the test
//! rather than silently escaping the audit. Their roots are also required to
//! stay OUT of `r4RepoRoots`, so the filter's exclusion stays explicit.
//!
//! The auditor itself is a library module the auditor cannot audit: a theorem
//! added to `AxiomAudit.lean` before or after its `#eval` would be outside the
//! walk it performs. `audit_module_is_theorem_free` asserts that file declares
//! no `theorem` or `lemma`, so there is no theorem in the auditor to audit.
//!
//! Finally, the test parses `r4RepoRoots` out of `AxiomAudit.lean` and fails if
//! an audited module's first name component is not listed, because the audit's
//! module filter is root-based and would skip an unlisted module.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Executable entry points: cannot be imported together because each declares a
/// root-level `main`. They must stay theorem-free; see
/// `executable_modules_are_theorem_free`.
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

/// Length of the character literal starting at `chars[i]`, or `None` when the
/// quote is an identifier prime (`h'`) rather than a literal.
fn char_literal_len(chars: &[char], i: usize) -> Option<usize> {
    if chars.get(i) != Some(&'\'') {
        return None;
    }
    let next = *chars.get(i + 1)?;
    if next == '\\' {
        // `'a'`-style escapes are one payload char at i+2, closing at i+3.
        // `'\u{1F600}'` is the variable-length escape.
        if chars.get(i + 2) == Some(&'u') && chars.get(i + 3) == Some(&'{') {
            let mut j = i + 4;
            while j < chars.len() && j < i + 16 {
                if chars[j] == '}' {
                    return (chars.get(j + 1) == Some(&'\'')).then_some(j + 2 - i);
                }
                if chars[j] == '\n' {
                    return None;
                }
                j += 1;
            }
            return None;
        }
        return (chars.get(i + 3) == Some(&'\'')).then_some(4);
    }
    (chars.get(i + 2) == Some(&'\'')).then_some(3)
}

/// Blank Lean comments, raw strings, strings and character literals, preserving
/// newlines so declaration line numbers stay right. Block comments nest;
/// ordinary strings and chars respect backslash escapes; raw strings are
/// `r"..."`, `r#"..."#`, `r##"..."##` (and upper-case `R`) and close only on a
/// quote followed by exactly the opening number of `#`s. A raw string with no
/// valid closer is blanked to the end of the source, so a malformed literal
/// cannot hide a declaration behind a half-lexed decoy.
fn strip_comments_and_literals(source: &str) -> String {
    let chars: Vec<char> = source.chars().collect();
    let mut out = String::with_capacity(source.len());
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c == '/' && chars.get(i + 1) == Some(&'-') {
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
        if c == '-' && chars.get(i + 1) == Some(&'-') {
            i += 2;
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        // Raw string literal: `r`, zero or more `#`, then `"`. The `r` must sit
        // at a token boundary, so `err"..."` is an identifier followed by an
        // ordinary string rather than a raw literal starting at its last letter.
        if (c == 'r' || c == 'R') && (i == 0 || !identifier_char(chars[i - 1])) {
            let mut hashes = 0usize;
            while chars.get(i + 1 + hashes) == Some(&'#') {
                hashes += 1;
            }
            let quote = i + 1 + hashes;
            if chars.get(quote) == Some(&'"') {
                let mut j = quote + 1;
                let mut close: Option<usize> = None;
                while j < chars.len() {
                    if chars[j] == '"' {
                        let hashes_match =
                            (0..hashes).all(|k| chars.get(j + 1 + k) == Some(&'#'));
                        let after = j + 1 + hashes;
                        // Exactly the same number: a further `#` means this
                        // quote is not the closer; keep scanning for one that is.
                        if hashes_match && chars.get(after) != Some(&'#') {
                            close = Some(after);
                            break;
                        }
                    }
                    j += 1;
                }
                let end = close.unwrap_or(chars.len());
                for c in &chars[i..end] {
                    if *c == '\n' {
                        out.push('\n');
                    }
                }
                i = end;
                continue;
            }
        }
        if c == '"' {
            i += 1;
            while i < chars.len() {
                if chars[i] == '\\' {
                    if chars.get(i + 1) == Some(&'\n') {
                        out.push('\n');
                    }
                    i += 2;
                    continue;
                }
                if chars[i] == '"' {
                    i += 1;
                    break;
                }
                if chars[i] == '\n' {
                    out.push('\n');
                }
                i += 1;
            }
            continue;
        }
        if c == '\'' {
            if let Some(len) = char_literal_len(&chars, i) {
                i += len;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

/// True for the characters a Lean identifier can continue with: letters,
/// digits, `_`, and the primes Lean allows in identifiers (`lemma'`, `h₁`).
/// Everything else `--` comments, strings and character literals already out of
/// the way -- separates tokens.
fn identifier_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '\''
}

/// The identifier-like tokens of one line, with punctuation as a separator.
fn line_tokens(line: &str) -> Vec<&str> {
    let mut tokens = Vec::new();
    let mut start: Option<usize> = None;
    for (i, c) in line.char_indices() {
        if identifier_char(c) {
            if start.is_none() {
                start = Some(i);
            }
        } else if let Some(from) = start.take() {
            tokens.push(&line[from..i]);
        }
    }
    if let Some(from) = start {
        tokens.push(&line[from..]);
    }
    tokens
}

/// First 0-based line carrying the whole token `theorem` or `lemma`, after
/// comments, strings and character literals are blanked. A token scan, not a
/// prefix scan: `open Nat in theorem foo`, `@[simp] private theorem foo` and
/// `set_option autoImplicit false in theorem foo` all carry the token, while
/// `theoremFoo`, `lemma'`, comments, strings and doc comments do not.
fn declares_theorem(source: &str) -> Option<usize> {
    strip_comments_and_literals(source)
        .lines()
        .position(|line| line_tokens(line).iter().any(|t| *t == "theorem" || *t == "lemma"))
}

fn parse_imports(source: &str) -> Vec<String> {
    strip_comments_and_literals(source)
        .lines()
        .filter_map(|line| {
            let rest = line.trim_start();
            let rest = rest
                .strip_prefix("public import ")
                .or_else(|| rest.strip_prefix("import "))?;
            rest.split_whitespace().next().map(str::to_string)
        })
        .collect()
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
            "{module} is an executable entry point and must stay out of r4RepoRoots; the audit does not import it"
        );
    }
}

fn assert_proof_free(module: &str, path: &Path) {
    let source = fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    if let Some(line) = declares_theorem(&source) {
        panic!(
            "{}:{}: module {module} declares a theorem/lemma; AxiomAudit does not import it, so its axioms would escape the audit",
            path.display(),
            line + 1
        );
    }
}

#[test]
fn executable_modules_are_theorem_free() {
    let modules = modules();
    for module in EXECUTABLE_MODULES {
        let path = modules
            .get(module)
            .unwrap_or_else(|| panic!("executable module lean/{module}.lean exists"));
        assert_proof_free(module, path);
    }
}

#[test]
fn audit_module_is_theorem_free() {
    let modules = modules();
    let path = modules
        .get("AxiomAudit")
        .expect("lean/AxiomAudit.lean exists");
    // The auditor cannot audit itself: a theorem declared here, before or after
    // the `#eval`, is outside the walk that `#eval` performs.
    assert_proof_free("AxiomAudit", path);
}

#[cfg(test)]
mod scanner_tests {
    use super::*;

    fn declares(source: &str) -> bool {
        declares_theorem(source).is_some()
    }

    #[test]
    fn detects_theorem_and_lemma() {
        assert!(declares("theorem foo : True := trivial\n"));
        assert!(declares("lemma foo : True := trivial\n"));
    }

    #[test]
    fn detects_command_wrappers() {
        assert!(declares("open Nat in theorem foo : True := trivial\n"));
        assert!(declares("set_option autoImplicit false in theorem foo : True := trivial\n"));
        assert!(declares("universe u in theorem foo : True := trivial\n"));
        assert!(declares("variable (x : Nat) in theorem foo : True := trivial\n"));
        assert!(declares("open Nat in\ntheorem foo : True := trivial\n"));
    }

    #[test]
    fn detects_declaration_after_eval() {
        let source = "#eval show CoreM Unit from do\n  pure ()\n\ntheorem afterEval : True := trivial\n";
        assert_eq!(declares_theorem(source), Some(3));
    }

    #[test]
    fn detects_modifiers_and_attributes() {
        assert!(declares("private theorem foo : True := trivial\n"));
        assert!(declares("@[simp] theorem foo : True := trivial\n"));
        assert!(declares("@[simp] private theorem foo : True := trivial\n"));
        assert!(declares("noncomputable theorem foo : True := trivial\n"));
        assert!(declares("protected lemma foo : True := trivial\n"));
        assert!(declares("protected partial lemma foo : True := trivial\n"));
        assert!(declares("@[simp, norm_num] protected partial lemma foo : True := trivial\n"));
    }

    #[test]
    fn detects_multiline_declarations() {
        assert!(declares("theorem foo\n    (x : Nat) : True := by\n  trivial\n"));
        assert!(declares("@[simp]\nprivate theorem foo : True := trivial\n"));
    }

    #[test]
    fn rejects_identifier_lookalikes() {
        assert!(!declares("def theoremFoo := 1\n"));
        assert!(!declares("def lemma' := 1\n"));
        assert!(!declares("def h' := 1\nexample : True := trivial\n"));
        assert!(!declares("example : True := by exact theoremFoo\n"));
        assert!(declares("def theoremFoo := 1\ntheorem lemma' : True := trivial\n"));
    }

    #[test]
    fn handles_raw_strings() {
        // Raw-string contents are not declarations.
        assert!(!declares("def s := r\"theorem\"\nexample : True := trivial\n"));
        assert!(!declares("def s := R\"lemma\"\n"));
        // An embedded quote does not close `r#"..."#`, so the theorem after the
        // decoy is still seen instead of being swallowed to end of file.
        assert_eq!(
            declares_theorem("def raw := r#\"a \" b\"#\ntheorem afterRaw : True := trivial\n"),
            Some(1)
        );
        assert_eq!(
            declares_theorem("def raw := r##\"a \"# b\"##\ntheorem afterRaw : True := trivial\n"),
            Some(1)
        );
        // A newline inside the literal keeps later line numbers right.
        assert_eq!(
            declares_theorem(
                "def raw := r#\"line one\nline two\"#\ntheorem afterMultilineRaw : True := trivial\n"
            ),
            Some(2)
        );
        // Malformed raw strings fail closed: the remainder is blanked, so a
        // declaration hidden behind one is not reported as absent.
        assert_eq!(
            declares_theorem("def raw := r#\"unterminated\ntheorem hidden : True := trivial\n"),
            None
        );
        assert_eq!(
            declares_theorem("def raw := r\"a\"# \ntheorem hidden : True := trivial\n"),
            None
        );
    }

    #[test]
    fn ignores_comments_strings_and_doc_comments() {
        assert!(!declares("/-! A doc comment that says theorem and lemma. -/\n"));
        assert!(!declares("/- /- nested theorem -/ still a comment -/\nexample : True := trivial\n"));
        assert!(!declares("def s := \"theorem foo : True\"\n"));
        assert!(!declares("def c := 't'\n"));
        assert!(!declares("-- theorem foo : True := trivial\n"));
    }

    #[test]
    fn no_false_positive_in_real_executable_files() {
        let modules = modules();
        for module in EXECUTABLE_MODULES {
            let path = modules
                .get(module)
                .unwrap_or_else(|| panic!("executable module lean/{module}.lean exists"));
            let source =
                fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
            assert!(
                declares_theorem(&source).is_none(),
                "scanner false positive in {}",
                path.display()
            );
        }
        let audit = modules.get("AxiomAudit").expect("AxiomAudit exists");
        let source = fs::read_to_string(audit).expect("read AxiomAudit.lean");
        assert!(
            declares_theorem(&source).is_none(),
            "scanner false positive in lean/AxiomAudit.lean"
        );
    }

    #[test]
    fn parses_plain_indented_and_public_imports() {
        let source = "import A\npublic import B\n   import C\n\timport D\n";
        assert_eq!(parse_imports(source), ["A", "B", "C", "D"]);
    }

    #[test]
    fn commented_out_import_is_not_an_import() {
        let source = "/- import OOCert.Hidden -/\n-- import OOCert.AlsoHidden\n/-\nimport OOCert.NestedHidden\n-/\nimport OOCert.Visible\n";
        assert_eq!(parse_imports(source), ["OOCert.Visible"]);
        assert_eq!(parse_imports("/- import OOCert.Hidden -/\n"), Vec::<String>::new());
    }
}
