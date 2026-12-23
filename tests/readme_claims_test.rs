// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! The README's tool count must be the tool count, in every place it is stated.
//!
//! It drifted. The file said 110 while the server exposed 111, and it said it in four
//! separate places, which is exactly why nobody noticed: a number repeated by hand has
//! four chances to go stale and no mechanism to notice that it has.
//!
//! The house rule is that a figure next to the thing it measures must be DERIVED, never
//! typed. A README cannot compute, so the next best thing is a test that refuses to let
//! the two disagree. This is that test.
//!
//! It deliberately checks each stated claim BY ITS SURROUNDING PHRASE rather than
//! scanning for every "N tools" in the file, because the README also contains subgroup
//! counts that are correctly smaller than the total. A test that flagged those would be
//! noise, and a noisy gate gets disabled.

use std::path::PathBuf;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The measurement. One `#[tool(name = ...)]` attribute per exposed MCP tool.
fn exposed_tool_count() -> usize {
    let server = std::fs::read_to_string(repo().join("src").join("server.rs"))
        .expect("src/server.rs must be readable");
    server.matches("#[tool(name = ").count()
}

/// Every place the docs state the TOTAL, with the file it lives in and the phrase that
/// identifies it as a total rather than a subgroup. Add a row when a new one is written.
///
/// The architecture diagram left README.md for docs/architecture.md on 14 September 2026,
/// when the README was cut from 1213 lines to 171. On 19 September 2026 the total left the
/// outward prose entirely, under #196, and the one row that remains guards it where it now
/// lives. See the note at the end of this function.
fn total_claims(n: usize) -> Vec<(&'static str, &'static str, String)> {
    vec![(
        "docs/tool-reference.md",
        "the reference page's own count",
        format!("{n} tools."),
    )]
    // THE README NO LONGER STATES A TOTAL, and the architecture diagram no
    // longer labels a subgraph with one. Removed under #196, deliberately.
    //
    // The reasoning is the issue's: surface area reads as insecurity, and a
    // number where a purpose belongs tells a visitor nothing about what this is
    // for. A reader who meets a bare total before meeting a verb cannot tell
    // whether any of them is the one they need. The front page shows one loop
    // instead, and the breadth moved to docs/tool-reference.md, linked once.
    //
    // The count did not stop being checked, it moved with the claim. The
    // reference page is the catalogue, its job is to be exhaustive, and a
    // catalogue that will not say how long it is is being coy. So the row above
    // guards it there, and `tests/tool_reference_test.rs` additionally checks
    // that the page lists EVERY registered tool and invents none, which is a
    // stronger statement than the total ever was: a page can state 120 and list
    // the wrong 120.
    // The MCP server's instructions string used to be checked here as a literal, and
    // that row is gone on purpose. It stated TWO totals, 114 and 112, and neither was
    // the number the router advertised: a hand-typed figure with a second hand-typed
    // figure beside it, which is the disease this file exists to treat and not a case
    // of it being caught. The string is now formatted from `tool_router.list_all()` at
    // call time, so there is no literal left to go stale, and
    // `the_instructions_string_states_the_count_it_advertises` below checks the live
    // server instead of the source text.
}

/// How many registered tools a DEFAULT build does not advertise.
///
/// Derived from the same list `toolfilter::remove_unavailable` removes routes with, so
/// the README's second number cannot drift from the server's behaviour. It is the whole
/// list rather than `unavailable_in_this_build()` on purpose: the README's sentence is
/// about a default build, which has none of the features, and reading it off THIS build
/// would make the claim pass or fail depending on the flags the suite was run with.
fn gated_tool_count() -> usize {
    open_ontologies::toolfilter::FEATURE_GATED_TOOLS.len()
}

#[test]
fn the_readme_states_the_tool_count_it_actually_exposes() {
    let n = exposed_tool_count();
    assert!(n > 0, "no #[tool(name = ...)] attributes found; the measurement itself is broken");

    let mut wrong = Vec::new();
    for (file, where_, claim) in total_claims(n) {
        let text = std::fs::read_to_string(repo().join(file))
            .unwrap_or_else(|_| panic!("{file} must exist: a claim is checked against it"));
        if !text.contains(&claim) {
            wrong.push(format!("{file}, {where_}: expected to find {claim:?}"));
        }
    }

    assert!(
        wrong.is_empty(),
        "src/server.rs exposes {n} tools and the README does not say so everywhere it \
         claims a total.\n{}\n\nFix the README rather than this test: the server is the \
         measurement and the prose is the claim. If a claim was deliberately removed or \
         reworded, update `total_claims` in this file and say why in the commit.",
        wrong.join("\n")
    );
}

/// The other half, and the one that catches a HALF-DONE correction: if someone updates
/// three of the four places, a stale number is still in the file and the test above
/// would pass on the three it found. This fails on the leftover.
#[test]
fn no_stale_tool_count_survives_anywhere() {
    let n = exposed_tool_count();
    let readme = ["README.md", "docs/architecture.md", "src/server.rs"]
        .iter()
        .filter_map(|f| std::fs::read_to_string(repo().join(f)).ok())
        .collect::<Vec<_>>()
        .join("\n");

    // The shapes a total is written in here, each with the number it must state. Two
    // different totals are correct now: how many tools are REGISTERED, and how many a
    // build with this feature set ADVERTISES. Conflating them is what produced a
    // sentence claiming a default build advertised all 114 while eight of them could
    // only return "Compiled without X feature".
    let advertised = n - gated_tool_count();
    let shapes: [(&str, &str, usize); 4] = [
        ("**", " tools**", n),
        ("advertises ", " tools.", advertised),
        ("", " tools organized by function", n),
        ("ToolGroups[\"", " Tools\"]", n),
    ];

    // The sentence that was wrong, named so a revert cannot pass quietly. There is no
    // number a build can put in it that is true: the eight gated tools are registered
    // and not advertised, so "all N" is false for every N.
    assert!(
        !readme.contains("advertises all "),
        "\"advertises all N tools\" is back. It cannot be true: {} of the {n} registered \
         tools are behind a Cargo feature and are not advertised by a build that lacks it. \
         Say how many are advertised, not that all of them are.",
        gated_tool_count().max(1)
    );

    let mut stale = Vec::new();
    for (prefix, suffix, n) in shapes {
        let mut rest = readme.as_str();
        while let Some(i) = rest.find(suffix) {
            let head = &rest[..i];
            let digits: String =
                head.chars().rev().take_while(|c| c.is_ascii_digit()).collect::<Vec<_>>().into_iter().rev().collect();
            let matches_shape =
                !digits.is_empty() && (prefix.is_empty() || head.ends_with(&format!("{prefix}{digits}")));
            if let Some(found) =
                digits.parse::<usize>().ok().filter(|f| matches_shape && *f != n)
            {
                stale.push(format!("{prefix}{found}{suffix} (server exposes {n})"));
            }
            rest = &rest[i + suffix.len()..];
        }
    }

    assert!(
        stale.is_empty(),
        "a tool-count claim in the README disagrees with src/server.rs:\n  {}\n\nThis is what \
         a half-finished correction looks like: some copies updated, one left behind.",
        stale.join("\n  ")
    );
}

/// The README cites theorems by name. A name that does not exist is a false claim, and it
/// is the easiest false claim to make: a theorem written on one branch is quoted from
/// another, or renamed, and the prose keeps asserting it.
///
/// This caught one. The README claimed `Fol.satisfiable_of_check` while that module lived
/// on an unmerged branch, so the table promised a guarantee this tree could not give.
#[test]
fn every_theorem_the_readme_cites_exists() {
    let readme = std::fs::read_to_string(repo().join("README.md")).expect("README.md must exist");

    // Backticked `Namespace.name` with an upper-case namespace: how this repo spells a
    // theorem reference, and specific enough not to catch file paths or CLI flags.
    let mut cited: Vec<String> = Vec::new();
    for chunk in readme.split('`').skip(1).step_by(2) {
        let Some((ns, name)) = chunk.split_once('.') else { continue };
        // All-caps means a filename, not a namespace: CITATION.cff, not OOCert.foo.
        // Every namespace in this repository is mixed case.
        let ns_ok = ns.chars().next().is_some_and(|c| c.is_ascii_uppercase())
            && ns.chars().all(|c| c.is_ascii_alphanumeric())
            && ns.chars().any(|c| c.is_ascii_lowercase());
        let name_ok = !name.is_empty()
            && name.chars().next().is_some_and(|c| c.is_ascii_lowercase())
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if ns_ok && name_ok {
            cited.push(chunk.to_string());
        }
    }
    assert!(!cited.is_empty(), "no theorem references found; the extraction itself is broken");

    let lean = repo().join("lean");
    let mut sources = Vec::new();
    let mut stack = vec![lean];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                if p.file_name().is_some_and(|n| n == ".lake") {
                    continue;
                }
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "lean")
                && let Ok(t) = std::fs::read_to_string(&p)
            {
                sources.push((p, t));
            }
        }
    }

    let mut missing = Vec::new();
    for c in &cited {
        let (ns, name) = c.split_once('.').unwrap();
        let found = sources.iter().any(|(_, t)| {
            t.contains(&format!("namespace {ns}"))
                && (t.contains(&format!("theorem {name}")) || t.contains(&format!("def {name}")))
        });
        if !found {
            missing.push(c.clone());
        }
    }

    assert!(
        missing.is_empty(),
        "the README cites {} theorem(s) that do not exist under lean/ on this tree:\n  {}\n\n\
         Either the name is wrong, or it lives on a branch that has not merged. Both are false \
         claims in a file people read to decide whether to trust this.",
        missing.len(),
        missing.join("\n  ")
    );
}

/// Every `<N> tools` in `text`, as (line of the number, N).
///
/// Reads word by word rather than line by line, so a total split across a line
/// break is found, and accepts `N-tool` and up to three words between the
/// number and the noun, as in `N MCP tools`. Punctuation after a word ends the
/// phrase, so a number and a later mention of tools are not joined.
fn tool_counts(text: &str) -> Vec<(usize, usize)> {
    // `tools/` is a directory and `toolset` another word: neither is the noun.
    let is_noun = |word: &str, noun: &str| {
        word.strip_prefix(noun)
            .is_some_and(|rest| !rest.starts_with(|c: char| c.is_alphanumeric() || c == '_' || c == '/'))
    };
    let opening = |c: char| !c.is_alphanumeric() && c != '_';
    let words: Vec<(usize, &str)> = text
        .lines()
        .enumerate()
        .flat_map(|(i, line)| line.split_whitespace().map(move |word| (i + 1, word)))
        .filter(|(_, word)| !matches!(*word, "//" | "///" | "//!" | ">"))
        .collect();

    let mut counts = Vec::new();
    for (i, (line, word)) in words.iter().enumerate() {
        let word = word.trim_start_matches(opening);
        let rest = word.trim_start_matches(|c: char| c.is_ascii_digit());
        let Ok(count) = word[..word.len() - rest.len()].parse() else { continue };
        let counted = if let Some(noun) = rest.strip_prefix('-') {
            is_noun(noun, "tool") || is_noun(noun, "tools")
        } else {
            let after = &words[i + 1..words.len().min(i + 5)];
            let qualifiers = after
                .iter()
                .take_while(|(_, w)| {
                    !is_noun(w.trim_start_matches(opening), "tools")
                        && w.ends_with(|c: char| c.is_alphanumeric() || c == '`' || c == '*')
                })
                .count();
            rest.is_empty()
                && (after.get(qualifiers).is_some_and(|(_, w)| is_noun(w.trim_start_matches(opening), "tools"))
                    || after.first().is_some_and(|(_, w)| is_noun(w, "tool")))
        };
        if counted {
            counts.push((*line, count));
        }
    }
    counts
}

/// The forms #541 found unread, each planted here. The numbers are filled in at
/// run time because the scan below reads this file too.
#[test]
fn a_tool_count_is_read_in_every_form_it_is_written() {
    let n = 113;
    for text in [
        format!("has {n} tools here."),
        format!("has {n} MCP tools here."),
        format!("the full {n}-tool engine here."),
        format!("has {n} registered tools here."),
        format!("has {n} registered MCP `onto_*` tools here."),
        format!("has {n} MCP\ntools here."),
        format!("/// has {n} MCP\n/// tools here."),
    ] {
        assert_eq!(tool_counts(&text), [(1, n)], "{text:?}");
    }
    for text in [
        format!("python{n} tools/run.py"),
        format!("run {n} tools/run.py"),
        format!("{n} files, and the tools"),
        format!("{n} toolsets"),
    ] {
        assert_eq!(tool_counts(&text), [], "{text:?}");
    }
}

/// **#165.** Every tool count in the tree, not the four phrasings someone
/// remembered to list.
///
/// `no_stale_tool_count_survives_anywhere` matches four fixed shapes in three
/// files. That is a list of the places a total was written when the list was
/// made, and a total written any other way, or anywhere else, is invisible to
/// it. Three were: `skills/ontology-engineer.md`,
/// `skills/ontology-engineering/SKILL.md` and `python/README.md` all said 116
/// while the server registered 119, and both existing tests passed over them.
///
/// So this asks the opposite question. It finds every `<N> tools` in the tracked
/// tree and requires N to be a number this repository can justify: the
/// registered total, what a default build advertises, or how many are feature
/// gated. A new sentence in a new file is covered the day it is written, with
/// no row to add.
///
/// **Historical files are exempt, and that is the point rather than a hole.**
/// A changelog entry, a decision record and a dated design plan are records of
/// what was true when they were written. Rewriting them to satisfy a current
/// figure would destroy the history to make a test pass, which is the opposite
/// of the discipline here. They are listed explicitly, with the reason, so the
/// exemption is a decision and not an oversight.
#[test]
fn no_file_states_a_tool_count_this_build_cannot_justify() {
    let n = exposed_tool_count();
    let gated = gated_tool_count();
    let justifiable = [n, n - gated, gated];

    // Records of what was true at the time. Never rewritten to match today.
    const HISTORICAL: [&str; 8] = [
        "CHANGELOG.md",       // releases state what shipped in them
        "docs/decisions/",    // decision records, including the counts they diagnose
        "docs/plans/",        // dated design documents
        "docs/superpowers/plans/", // the same, for the studio port and the plugin
        "docs/superpowers/specs/", // dated design specs, counting tools they propose
        "studio/docs/plans/", // the same, for the studio
        "case-studies/",      // delivered work, quoted as delivered
        "benchmark/",         // recorded measurements, and "tool calls" is not a total
    ];

    let files = std::process::Command::new("git")
        .args(["ls-files", "*.md", "*.rs"])
        .current_dir(repo())
        .output()
        .expect("git ls-files must run: without it this test would check nothing");
    assert!(files.status.success(), "git ls-files failed, so this gate proved nothing");
    let listing = String::from_utf8(files.stdout).expect("file list is UTF-8");
    let paths: Vec<&str> = listing.lines().filter(|l| !l.trim().is_empty()).collect();
    assert!(paths.len() > 50, "only {} tracked files found; the scan is not running", paths.len());

    let mut wrong = Vec::new();
    let mut checked = 0usize;
    for rel in paths {
        if HISTORICAL.iter().any(|h| rel.starts_with(h)) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(repo().join(rel)) else { continue };
        for (line, found) in tool_counts(&text) {
            checked += 1;
            if !justifiable.contains(&found) {
                let quoted = text.lines().nth(line - 1).unwrap_or_default().trim();
                wrong.push(format!("{rel}:{line}: \"{found} tool\" ({quoted})"));
            }
        }
    }

    assert!(checked > 0, "no tool count was examined anywhere, so this test cannot fail");
    assert!(
        wrong.is_empty(),
        "{} tool count(s) state a number this build cannot justify. The server registers \
         {n}, a default build advertises {}, and {gated} are feature gated:\n  {}\n\nIf the \
         number is a historical record, the file belongs in HISTORICAL with a reason, not \
         edited to match.",
        wrong.len(),
        n - gated,
        wrong.join("\n  ")
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// Line citations of `src/reason.rs`, and rule counts, in prose (#519)
// ─────────────────────────────────────────────────────────────────────────────
//
// Two more figures were typed next to the thing they measure and then left. A
// line number in `src/reason.rs` goes stale whenever that file grows above it,
// and two documents cited lines that had come to hold unrelated code. The number
// of built-in rules goes stale whenever a rule is added, and four files still
// gave the count from when the checker was first written.
//
// The citations under `python/` keep their line numbers, and
// `python/tests/test_horn_three_way_differential.py` resolves each one: the
// line must hold the token the citation names. Prose outside `python/` cites a
// function by NAME instead, because a name survives the file growing, and the
// two tests below hold that: no line number, and the named function still does
// what the sentence says. The counts are read off the engine's own tables.

/// A file with CRLF folded to LF. Git checks text out with CRLF on Windows, and
/// the searches below look for `"\n...\n"`, which a CRLF file never contains.
fn read(rel: &str) -> String {
    std::fs::read_to_string(repo().join(rel))
        .unwrap_or_else(|e| panic!("{rel} must be readable, a claim is checked against it: {e}"))
        .replace("\r\n", "\n")
}

/// Text with every run of whitespace made one space, so a claim that wraps
/// across lines is still found.
fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Tracked prose under `trees`. A Lean, Isabelle or Rocq source counts: most of
/// the stale statements of #519 were in comments.
fn tracked_prose(trees: &[&str]) -> Vec<String> {
    let out = std::process::Command::new("git")
        .arg("ls-files")
        .args(trees)
        .current_dir(repo())
        .output()
        .expect("git ls-files must run: without it this test would check nothing");
    assert!(out.status.success(), "git ls-files failed, so this gate proved nothing");
    let files: Vec<String> = String::from_utf8(out.stdout)
        .expect("file list is UTF-8")
        .lines()
        .filter(|l| [".md", ".lean", ".thy", ".v"].iter().any(|ext| l.ends_with(ext)))
        .map(str::to_string)
        .collect();
    assert!(files.len() > 50, "only {} prose files found; the scan is not running", files.len());
    files
}

/// The paragraphs of a file, each with the line it starts on. A paragraph ends
/// at a blank line, in Markdown and in a comment alike.
fn paragraphs(text: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut current = String::new();
    for (n, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            if !current.is_empty() {
                out.push((start, std::mem::take(&mut current)));
            }
        } else {
            if current.is_empty() {
                start = n + 1;
            }
            current.push_str(line);
            current.push('\n');
        }
    }
    if !current.is_empty() {
        out.push((start, current));
    }
    out
}

/// Every citation of `src/reason.rs` by line number in one paragraph.
///
/// Two shapes, and #519 reported both: `src/reason.rs:3633`, and a bare
/// "line 3661" in a paragraph that names the file. A paragraph that does not
/// name the file is not read, so a line number cited into another file is not
/// this function's business.
fn reason_rs_line_citations(paragraph: &str) -> Vec<String> {
    let text = flat(paragraph);
    let named: Vec<usize> = text
        .match_indices("reason.rs")
        .filter(|&(i, _)| !text[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_'))
        .map(|(i, _)| i)
        .collect();
    if named.is_empty() {
        return Vec::new();
    }
    let mut found = Vec::new();
    for i in named {
        if let Some(rest) = text[i + "reason.rs".len()..].strip_prefix(':') {
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if !digits.is_empty() {
                found.push(format!("reason.rs:{digits}"));
            }
        }
    }
    // "line 3661" and "(lines 97, 98": the word, then the number. Punctuation
    // between the two means the number belongs to something else, as in a size
    // given as "8,590 lines, 9,914 with its own tests".
    let words: Vec<&str> = text.split(' ').collect();
    for pair in words.windows(2) {
        let word = pair[0].trim_start_matches(|c: char| !c.is_alphanumeric()).to_ascii_lowercase();
        if (word == "line" || word == "lines") && pair[1].starts_with(|c: char| c.is_ascii_digit()) {
            found.push(format!("{} {}", pair[0], pair[1]));
        }
    }
    found
}

#[test]
fn no_prose_cites_src_reason_rs_by_line() {
    // The detector first, on the two sentences #519 reported, so a detector
    // that stopped seeing them fails here instead of passing below.
    assert_eq!(
        reason_rs_line_citations(
            "`Reasoner::run_horn` takes `&Arc<GraphStore>` (`src/reason.rs:3633`) and reads the \
             store at\nline 3661."
        )
        .len(),
        2
    );
    assert_eq!(
        reason_rs_line_citations("- `src/reason.rs:3385`, inside `parse_rules` itself.").len(),
        1
    );
    for fine in [
        "`Reasoner::run_horn` in `src/reason.rs` takes `&Arc<GraphStore>`.",
        "`src/cache.rs:65` computes the prefix, and the comment at line 35 says so.",
        "`src/reason_incremental.rs:12` and `src/dl_reason.rs:12` are other files.",
        "`src/reason.rs` is beside a runtime of 8,590 lines, 9,914 with its own tests.",
    ] {
        assert!(reason_rs_line_citations(fine).is_empty(), "{fine}");
    }

    let mut cited = Vec::new();
    let mut paragraphs_naming_it = 0usize;
    for rel in tracked_prose(&["docs", "lean", "isabelle", "rocq"]) {
        let Ok(text) = std::fs::read_to_string(repo().join(&rel)) else { continue };
        for (line, paragraph) in paragraphs(&text) {
            if !paragraph.contains("reason.rs") {
                continue;
            }
            paragraphs_naming_it += 1;
            for hit in reason_rs_line_citations(&paragraph) {
                cited.push(format!("{rel}:{line}: {hit}"));
            }
        }
    }
    assert!(
        paragraphs_naming_it > 0,
        "no paragraph names src/reason.rs anywhere, so the scan read nothing"
    );
    assert!(
        cited.is_empty(),
        "{} citation(s) of src/reason.rs by line number:\n  {}\n\nThe file grows above the line \
         and nothing moves the number, so the citation comes to point at unrelated code. Cite the \
         function by name, and add a row to CITED_BY_NAME if the sentence says what the function \
         does.",
        cited.len(),
        cited.join("\n  ")
    );
}

/// The body of the one function in `source` whose signature starts with
/// `signature`: from the signature to the brace that closes it, found by the
/// indentation the signature has.
fn body_of<'a>(source: &'a str, signature: &str, file: &str) -> &'a str {
    assert_eq!(
        source.matches(signature).count(),
        1,
        "{file} must hold exactly one `{signature}`, or a citation of it by name is ambiguous"
    );
    let at = source.find(signature).expect("counted above");
    let indent = &source[source[..at].rfind('\n').map_or(0, |i| i + 1)..at];
    assert!(indent.chars().all(|c| c == ' '), "`{signature}` does not start its line in {file}");
    let end = source[at..]
        .find(&format!("\n{indent}}}\n"))
        .unwrap_or_else(|| panic!("`{signature}` in {file} is never closed at its own indentation"));
    &source[at..at + end]
}

/// Each citation by name that replaced a line number: the document, the words
/// that cite, the source file, the signature of the function named, and what
/// its body must hold for the sentence to stay true.
const CITED_BY_NAME: &[(&str, &str, &str, &str, &[&str])] = &[
    (
        "docs/concurrency-inventory.md",
        "`Reasoner::run_horn` in `src/reason.rs` takes `&Arc<GraphStore>`",
        "src/reason.rs",
        "pub fn run_horn(",
        &["graph: &Arc<GraphStore>", "Self::run_horn_scoped("],
    ),
    (
        "docs/concurrency-inventory.md",
        "reads the store through `run_horn_scoped`, at the call to `triples_in_scope`",
        "src/reason.rs",
        "pub fn run_horn_scoped(",
        &["graph.triples_in_scope("],
    ),
    (
        "docs/decisions/0014-a-verifier-that-cannot-read-the-code-verifies-a-rewrite.md",
        "`src/reason.rs`, inside `parse_rules` itself",
        "src/reason.rs",
        "pub fn parse_rules(",
        &["RulePattern {"],
    ),
    (
        "docs/decisions/0014-a-verifier-that-cannot-read-the-code-verifies-a-rewrite.md",
        "`src/rulesyntax.rs`, in `Import::accept`",
        "src/rulesyntax.rs",
        "fn accept(",
        &["RulePattern {", "parse_rules("],
    ),
];

#[test]
fn a_function_cited_by_name_still_does_what_the_sentence_says() {
    let mut wrong = Vec::new();
    for &(doc, words, file, signature, needles) in CITED_BY_NAME {
        if !flat(&read(doc)).contains(words) {
            wrong.push(format!("{doc}: expected to find {words:?}"));
        }
        let source = read(file);
        let body = body_of(&source, signature, file);
        for needle in needles {
            if !body.contains(needle) {
                wrong.push(format!(
                    "{file}: `{signature}` no longer holds `{needle}`, which {doc} says of it"
                ));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "a document cites a function by name and the two no longer agree:\n  {}\n\nFix the \
         sentence if the code moved on, and this table with it.",
        wrong.join("\n  ")
    );
}

/// A whole number below one hundred in words, as the prose here spells one.
fn spell(n: usize) -> String {
    const ONES: [&str; 20] = [
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
        "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen",
        "nineteen",
    ];
    const TENS: [&str; 10] =
        ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
    assert!(n < 100, "{n} is past what this spells");
    match (n / 10, n % 10) {
        (0 | 1, _) => ONES[n].to_string(),
        (tens, 0) => TENS[tens].to_string(),
        (tens, ones) => format!("{}-{}", TENS[tens], ONES[ones]),
    }
}

/// The number a word states, in digits or spelled out.
fn number(word: &str) -> Option<usize> {
    if !word.is_empty() && word.chars().all(|c| c.is_ascii_digit()) {
        return word.parse().ok();
    }
    (1..100).find(|&n| spell(n) == word)
}

/// The measurement: the engine's own rule tables.
struct RuleCounts {
    /// Rules the fixpoint evaluates.
    rules: usize,
    /// Of those, the ones the `rdfs` profile switches on.
    rdfs: usize,
    /// Rules of Horn shape, which is the built-in table with a rule that has
    /// two rows counted once.
    horn: usize,
    /// Rows of the built-in table.
    entries: usize,
    /// Rules that read an RDF list and so are not in that table.
    list: usize,
}

fn rule_counts() -> RuleCounts {
    use open_ontologies::reason::{BUILTIN_RULES, CHAINED_RULES, RULES_EVALUATED};
    let horn: std::collections::BTreeSet<&str> = BUILTIN_RULES.iter().map(|r| r.name).collect();
    let c = RuleCounts {
        rules: RULES_EVALUATED.len(),
        rdfs: RULES_EVALUATED.iter().filter(|(_, profile)| *profile == "rdfs").count(),
        horn: horn.len(),
        entries: BUILTIN_RULES.len(),
        list: CHAINED_RULES.len(),
    };
    assert_eq!(
        c.horn + c.list,
        c.rules,
        "the Horn rules and the list rules together must be the rule table, or these counts \
         measure nothing"
    );

    // The Lean prose counts the Lean tables, so they must be the same size.
    let rules_lean = read("lean/OOCert/Rules.lean");
    let at = rules_lean.find("\ninductive Rule\n").expect("`inductive Rule` is in Rules.lean");
    let end = rules_lean[at..].find("\nderiving").expect("`Rule` derives its instances") + at;
    assert_eq!(
        rules_lean[at..end].matches('|').count(),
        c.rules,
        "`OOCert.Rule` and `reason::RULES_EVALUATED` differ in length"
    );
    let builtin_lean = read("lean/OOCert/HornBuiltin.lean");
    let at = builtin_lean.find("def asHorn : List RulePattern :=").expect("`asHorn` is defined");
    let open = builtin_lean[at..].find('[').expect("`asHorn` is a list literal") + at;
    let close = builtin_lean[open..].find(']').expect("the list literal closes") + open;
    assert_eq!(
        builtin_lean[open + 1..close].split(',').filter(|e| !e.trim().is_empty()).count(),
        c.entries,
        "`OOCert.Builtin.asHorn` and `reason::BUILTIN_RULES` differ in length"
    );
    c
}

/// Every place the prose states one of those counts, with the phrase that
/// identifies it. Add a row when a new one is written. 78 is the profile's rule
/// count from the W3C tables: a constant of the specification, not a
/// measurement of this code.
fn rule_count_claims(c: &RuleCounts) -> Vec<(&'static str, String)> {
    let (rules, horn, entries, list) =
        (spell(c.rules), spell(c.horn), spell(c.entries), spell(c.list));
    vec![
        ("lean/OOCert/Horn.lean", format!("`Rules.lean` hardcodes {rules} rules")),
        ("lean/OOCert/Horn.lean", format!("{horn} of the {rules} built-in rules")),
        ("lean/OOCert/HornWitness.lean", format!("{horn} of the {rules} hardcoded rules")),
        ("lean/OOCert/HornBuiltin.lean", format!("{horn} of the engine's {rules} rules are Horn rules")),
        ("lean/OOCert/HornBuiltin.lean", format!("{horn} of the {rules} rule ids the engine emits qualify")),
        ("lean/OOCert/HornBuiltin.lean", format!("the table has {entries} entries")),
        ("lean/OOCert/Mixed.lean", format!("the {rules} arms are reused unchanged")),
        ("lean/OOCert/Mixed.lean", format!("applied to the {horn} built-in rules")),
        ("lean/OOCert/Mixed.lean", format!("mix the {horn} built-in rules")),
        ("lean/OOCert/Mixed.lean", format!("the {list} hardcoded arms")),
        ("lean/OOCert/Conforming.lean", format!("the {rules} rules of this checker")),
        ("lean/OOCert/W3C.lean", format!("that the {rules} rules consume")),
        ("docs/lean-certificates.md", format!("the {rules} built-in rules were {rules} arms in the checker")),
        ("docs/lean-certificates.md", format!("{horn} of the engine's {rules} rules are Horn rules")),
        ("docs/lean-certificates.md", format!("which has {entries} entries")),
        ("docs/lean-certificates.md", format!("reading of the {rules} rules' vocabulary")),
        ("docs/lean-certificates.md", format!("covering {} of the profile's 78 rules", c.rules)),
        ("docs/explanation.md", format!("this engine's {} of the profile's 78 rules", c.rules)),
        ("docs/projection-entailment.md", format!("{} of OWL 2 RL's 78 rules", c.rules)),
        ("docs/reasoning.md", format!("{} of the {} rules", c.rdfs, c.rules)),
        ("rocq/README.md", format!("each of the {entries} arms")),
        ("isabelle/README.md", format!("the {} arms", c.entries)),
    ]
}

#[test]
fn the_prose_states_the_rule_counts_the_engine_has() {
    let c = rule_counts();
    let mut wrong = Vec::new();
    for (file, claim) in rule_count_claims(&c) {
        if !flat(&read(file)).to_lowercase().contains(&claim.to_lowercase()) {
            wrong.push(format!("{file}: expected to find {claim:?}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "the engine evaluates {} rules, {} of them of Horn shape in a built-in table of {} rows, \
         and {} that read an RDF list. The prose does not say so everywhere it states a count:\n  \
         {}\n\nFix the prose rather than this test: the tables in src/reason.rs are the \
         measurement. If a claim was deliberately removed or reworded, update `rule_count_claims` \
         and say why in the commit.",
        c.rules,
        c.horn,
        c.entries,
        c.list,
        wrong.join("\n  ")
    );
}

/// Each number a paragraph states as a count of built-in rules, in the shapes
/// such a count is written in here: "N built-in rules", "N hardcoded arms",
/// "K of the N built-in rules", and "hardcodes N rules".
///
/// A bare "N rules" or "N arms" is deliberately not one of them. The tree
/// counts other things in those words, the arms derived in `W3C.lean` and the
/// rules that conclude `false` among them, and a scan that flagged those would
/// be noise.
fn built_in_rule_counts(paragraph: &str) -> Vec<(usize, String)> {
    let text = flat(paragraph).to_lowercase();
    let words: Vec<&str> = text
        .split(' ')
        .map(|w| w.trim_matches(|c: char| !(c.is_alphanumeric() || c == '-')))
        .collect();
    let mut found = Vec::new();
    for (i, w) in words.windows(3).enumerate() {
        if matches!(w[1], "built-in" | "builtin" | "hardcoded" | "hard-coded")
            && matches!(w[2], "rules" | "arms")
            && let Some(n) = number(w[0])
        {
            found.push((n, w.join(" ")));
            if i >= 3
                && words[i - 2] == "of"
                && words[i - 1] == "the"
                && let Some(k) = number(words[i - 3])
            {
                found.push((k, words[i - 3..i + 3].join(" ")));
            }
        }
        if w[0] == "hardcodes" && w[2] == "rules" && let Some(n) = number(w[1]) {
            found.push((n, w.join(" ")));
        }
    }
    found
}

/// The other half, as `no_stale_tool_count_survives_anywhere` is to the tool
/// count: a count nobody listed above is still read, and must be one of the
/// counts the engine has.
#[test]
fn no_stale_count_of_built_in_rules_survives_in_prose() {
    // The detector first, on the sentences #519 reported.
    let numbers = |text: &str| -> Vec<usize> {
        built_in_rule_counts(text).into_iter().map(|(n, _)| n).collect()
    };
    assert_eq!(numbers("`Rules.lean` hardcodes twenty rules and"), [20]);
    assert_eq!(numbers("Eighteen of the twenty built-in rules,\n`rdfs7`"), [20, 18]);
    assert_eq!(numbers("that eighteen of the twenty hardcoded\nrules are instances"), [20, 18]);
    assert_eq!(numbers("The twenty built-in rules were twenty arms in the checker"), [20]);
    assert_eq!(numbers("the 2 hardcoded arms `cls-int1` and `cls-uni`"), [2]);
    assert!(numbers("the built-in rules, fourteen arms and seventeen rules").is_empty());

    let c = rule_counts();
    let justifiable = [c.rules, c.horn, c.entries, c.list];
    // Records of what was true when they were written, as in the tool count.
    const DATED: [&str; 3] = ["docs/decisions/", "docs/plans/", "docs/superpowers/"];

    let mut wrong = Vec::new();
    for rel in tracked_prose(&["docs", "lean"]) {
        if DATED.iter().any(|d| rel.starts_with(d)) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(repo().join(&rel)) else { continue };
        for (line, paragraph) in paragraphs(&text) {
            for (n, phrase) in built_in_rule_counts(&paragraph) {
                if !justifiable.contains(&n) {
                    wrong.push(format!("{rel}:{line}: \"{phrase}\""));
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} count(s) of built-in rules state a number the engine does not have. It evaluates {} \
         rules, {} of them of Horn shape in a built-in table of {} rows, and {} that read an RDF \
         list:\n  {}",
        wrong.len(),
        c.rules,
        c.horn,
        c.entries,
        c.list,
        wrong.join("\n  ")
    );
}

/// `Model` reads some properties off an RDF list in the asserted graph, and
/// its docstring said "the two list constructors" after it had come to read
/// more. A count of them is not stated any more. The names are, and they are
/// read off the fields.
#[test]
fn the_model_docstring_names_every_list_property_model_reads() {
    let source = read("lean/OOCert/Semantics.lean");
    let at = source.find("\nstructure Model ").expect("`structure Model` is in Semantics.lean") + 1;
    let doc = &source[source[..at].rfind("/--").expect("`Model` has a docstring")..at];

    // The fields: every indented line after the `structure` line.
    let mut properties = std::collections::BTreeSet::new();
    for line in source[at..].lines().skip(1) {
        if !line.is_empty() && !line.starts_with(' ') {
            break;
        }
        // `(⟨c, V.intersectionOf, l⟩ : Triple) ∈ G → Chain G l ms`
        if let Some(chain) = line.find("⟩ : Triple) ∈ G → Chain G ")
            && let Some(v) = line[..chain].rfind("V.")
            && let Some(name) = line[v + 2..chain].split(',').next()
        {
            properties.insert(name.trim().to_string());
        }
    }
    assert!(
        properties.contains("intersectionOf") && properties.contains("unionOf"),
        "the fields of `Model` were not read: {properties:?}"
    );

    let missing: Vec<String> = properties
        .iter()
        .map(|p| format!("owl:{p}"))
        .filter(|term| !doc.contains(&format!("`{term}`")))
        .collect();
    assert!(
        missing.is_empty(),
        "`Model` reads a list for {properties:?} and its docstring does not name {missing:?}:\n{doc}"
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// The axiom pin count on the trust page (#542)
// ─────────────────────────────────────────────────────────────────────────────
//
// `docs/trusted-computing-base.md` said `lean/` carries 302 axiom pins across
// 42 files when it carried 406, and three more figures beside it counted from
// the same 302. A pin is a `#print axioms` line, so the count is a line count
// and costs nothing to take. The page dates its figures with "measured at
// `<commit>`". A figure dated at a commit other than the one the headline cites
// is a record of that commit and is left alone; every other pin count on the
// page must be the tree's.

/// The measurement: lines that start `#print axioms` in the tracked `.lean`
/// files under `lean/`, and the number of files that hold one. The same figure
/// as `git grep -c '^#print axioms' -- lean`, summed.
fn axiom_pins() -> (usize, usize) {
    let out = std::process::Command::new("git")
        .args(["ls-files", "lean"])
        .current_dir(repo())
        .output()
        .expect("git ls-files must run: without it this test would check nothing");
    assert!(
        out.status.success(),
        "git ls-files failed, so this gate proved nothing"
    );
    let (mut pins, mut files) = (0, 0);
    for rel in String::from_utf8(out.stdout)
        .expect("file list is UTF-8")
        .lines()
    {
        if !rel.ends_with(".lean") {
            continue;
        }
        let n = read(rel)
            .lines()
            .filter(|l| l.starts_with("#print axioms"))
            .count();
        pins += n;
        files += usize::from(n > 0);
    }
    assert!(
        pins > 0,
        "no `#print axioms` line under lean/; the measurement itself is broken"
    );
    (pins, files)
}

/// What a figure about the pins counts.
#[derive(Debug, PartialEq)]
enum PinFigure {
    Pins(usize),
    Files(usize),
}

/// A count written in digits, with or without a thousands comma.
fn digits(word: &str) -> Option<usize> {
    let bare = word.replace(',', "");
    if bare.is_empty() || !bare.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    bare.parse().ok()
}

/// Each pin count and pin-file count one sentence states, in the shapes the
/// trust page writes them: "N axiom pins", "N pins", "miss K of the N" and
/// "pins across F files".
fn pin_figures(sentence: &str) -> Vec<(PinFigure, String)> {
    let text = flat(sentence).to_lowercase();
    let words: Vec<&str> = text
        .split(' ')
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
        .collect();
    let at = |i: usize| words.get(i).copied().unwrap_or("");
    let mut found = Vec::new();
    for i in 0..words.len() {
        if let Some(n) = digits(at(i)) {
            if at(i + 1) == "pins" || (at(i + 1) == "axiom" && at(i + 2) == "pins") {
                found.push((
                    PinFigure::Pins(n),
                    words[i..(i + 3).min(words.len())].join(" "),
                ));
            } else if i >= 4
                && at(i - 4) == "miss"
                && digits(at(i - 3)).is_some()
                && at(i - 2) == "of"
                && at(i - 1) == "the"
            {
                found.push((PinFigure::Pins(n), words[i - 4..=i].join(" ")));
            }
        }
        if at(i) == "pins"
            && at(i + 1) == "across"
            && at(i + 3) == "files"
            && let Some(n) = digits(at(i + 2))
        {
            found.push((PinFigure::Files(n), words[i..i + 4].join(" ")));
        }
    }
    found
}

/// The commit a sentence says its figures were measured at.
fn measured_at(sentence: &str) -> Option<String> {
    let text = flat(sentence);
    let start = text.find("measured at `")? + "measured at `".len();
    let len = text[start..].find('`')?;
    Some(text[start..start + len].to_string())
}

#[test]
fn the_trust_page_states_the_axiom_pin_count_lean_has() {
    // The detector first, on the sentences #542 reported.
    let figures =
        |text: &str| -> Vec<PinFigure> { pin_figures(text).into_iter().map(|(f, _)| f).collect() };
    assert_eq!(
        figures("`lean/` carries 302\n   axiom pins across 42 files"),
        [PinFigure::Pins(302), PinFigure::Files(42)]
    );
    assert_eq!(
        figures("The 302 pins' transitive closure covers 1,185"),
        [PinFigure::Pins(302)]
    );
    assert_eq!(
        figures("the nine miss 34 of the 302 pins, the eight miss 66 of the 302, and"),
        [PinFigure::Pins(302), PinFigure::Pins(302)]
    );
    assert!(figures("the 135 listed theorems are pinned; R4 found 88 unpinned").is_empty());
    assert_eq!(
        measured_at("leaves 1,475 (measured at `6f9f5a91`) and"),
        Some("6f9f5a91".into())
    );

    let (pins, files) = axiom_pins();
    let page = "docs/trusted-computing-base.md";
    let text = read(page);
    let headline = format!("carries {pins} axiom pins across {files} files (measured at `");
    let flat_page = flat(&text);
    let Some(start) = flat_page.find(&headline) else {
        panic!(
            "lean/ carries {pins} axiom pins across {files} files and {page} does not say so: \
             expected to find \"{headline}<commit>`)\". Fix the page rather than this test: the \
             `#print axioms` lines are the measurement and the prose is the claim."
        );
    };
    let current = measured_at(&flat_page[start..]).expect("the headline names its commit");

    let mut wrong = Vec::new();
    let mut checked = 0;
    for (line, paragraph) in paragraphs(&text) {
        for sentence in flat(&paragraph).split(". ") {
            if measured_at(sentence).is_some_and(|c| c != current) {
                continue;
            }
            for (figure, phrase) in pin_figures(sentence) {
                checked += 1;
                let right = match figure {
                    PinFigure::Pins(n) => n == pins,
                    PinFigure::Files(n) => n == files,
                };
                if !right {
                    wrong.push(format!("{page}, paragraph at line {line}: \"{phrase}\""));
                }
            }
        }
    }
    assert!(
        checked >= 2,
        "only {checked} pin figure(s) read on {page}; the scan is not running"
    );
    assert!(
        wrong.is_empty(),
        "lean/ carries {pins} axiom pins across {files} files, and {page} states another count \
         in a sentence that is not dated at a commit other than `{current}`:\n  {}\n\nRestate the \
         figure, or date it with \"measured at `<commit>`\" if it is a record of an older tree.",
        wrong.join("\n  ")
    );
}
