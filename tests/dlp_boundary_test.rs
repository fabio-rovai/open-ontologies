// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! The DLP boundary report, and the one distinction it exists to keep.
//!
//! `onto_rules_import` refuses a non-Horn SWRL or RIF construct by name and
//! count, so nobody gets a certificate over a rule set they did not write.
//! `onto_dlp_boundary` is the same discipline pointed the other way: it says
//! which of the axioms a user DID write the rule table can see.
//!
//! The tests are grouped:
//!
//!   1. The rule table adds up, and its figures are the engine's own rather
//!      than a second copy that can drift.
//!   2. A disjunctive axiom is reported OUTSIDE the fragment.
//!   3. An axiom INSIDE the fragment whose rule is unimplemented is reported in
//!      the other bucket, and the two are never merged. This is the test the
//!      whole tool is for: `owl:InverseFunctionalProperty` and an unqualified
//!      `owl:maxCardinality` of one are Horn, OWL 2 RL has `prp-ifp` and
//!      `cls-maxc2`, and this engine runs neither. (`owl:hasKey` and
//!      `owl:FunctionalProperty` were the two examples until 21 December 2026:
//!      `prp-key` and `prp-fp` run now, #503 and #505.)
//!   4. The splitting asymmetry: a conjunction splits in a consequent and does
//!      NOT split in an antecedent, because dropping a conjunct from a rule
//!      body makes it fire more often, which is unsound rather than weaker.
//!   5. Nothing is passed over in silence: every triple lands in a bucket.

use open_ontologies::dlp::{DlpBoundary, OWL2_RL_RULES, RuleStatus, rule_status};
use open_ontologies::graph::GraphStore;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn report(ttl: &str) -> serde_json::Value {
    let graph = Arc::new(GraphStore::new());
    graph.load_turtle(ttl, None).expect("turtle parses");
    let json = DlpBoundary::check(&graph).expect("the report is built");
    serde_json::from_str(&json).expect("the report is JSON")
}

const PREFIXES: &str = r#"
@prefix : <http://e/> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
"#;

/// Every axiom of a given type in the report, whatever bucket it is in.
fn kind_row<'a>(v: &'a serde_json::Value, kind: &str) -> &'a serde_json::Value {
    v["by_axiom_type"]
        .as_array()
        .expect("by_axiom_type is a list")
        .iter()
        .find(|r| r["axiom_type"] == kind)
        .unwrap_or_else(|| panic!("no row for {kind} in {}", v["by_axiom_type"]))
}

fn subjects(v: &serde_json::Value, bucket: &str) -> Vec<String> {
    v[bucket]["axioms"]
        .as_array()
        .unwrap_or_else(|| panic!("{bucket} has no axiom list in {v}"))
        .iter()
        .map(|a| a["subject"].as_str().unwrap_or("").to_string())
        .collect()
}

fn outside_axioms(v: &serde_json::Value) -> Vec<String> {
    subjects(v, "outside_the_fragment")
}

fn unimplemented_axioms(v: &serde_json::Value) -> Vec<String> {
    subjects(v, "inside_the_fragment_but_a_rule_is_not_implemented")
}

// ── 1. The rule table ───────────────────────────────────────────────────────

/// **Gate.** The transcription of the OWL 2 RL inference tables adds up.
///
/// Seventy-eight rules, and the four coverage buckets partition them exactly.
/// A mistyped or duplicated row fails here rather than quietly changing a
/// figure six other files in this repository repeat.
#[test]
fn the_rule_table_adds_up() {
    assert_eq!(
        OWL2_RL_RULES.len(),
        78,
        "the OWL 2 RL profile has 78 inference rules across Tables 4 to 9"
    );
    let names: BTreeSet<&str> = OWL2_RL_RULES.iter().map(|r| r.name).collect();
    assert_eq!(names.len(), 78, "a rule name is repeated in the table");

    let evaluated = OWL2_RL_RULES
        .iter()
        .filter(|r| matches!(rule_status(r.name), RuleStatus::Evaluated(_)))
        .count();
    let clash = OWL2_RL_RULES
        .iter()
        .filter(|r| rule_status(r.name) == RuleStatus::ClashDetected)
        .count();
    let undetected = OWL2_RL_RULES
        .iter()
        .filter(|r| matches!(rule_status(r.name), RuleStatus::ClashNotDetected(_)))
        .count();
    let unimplemented = OWL2_RL_RULES
        .iter()
        .filter(|r| rule_status(r.name) == RuleStatus::NotImplemented)
        .count();

    assert_eq!(evaluated, 37, "the figure six other files state as `37 of 78`");
    assert_eq!(clash, 14, "fourteen of the seventeen false-concluding rules are detected");
    assert_eq!(undetected, 3, "and three are not: reason::CLASH_RULES_NOT_DETECTED");
    assert_eq!(unimplemented, 24);
    assert_eq!(evaluated + clash + undetected + unimplemented, 78);
}

/// **Gate.** The seventeen rules this table marks as concluding `false` are the
/// seventeen `src/reason.rs` names, in a list written independently of it.
///
/// This is the cross-check that makes the transcription above evidence rather
/// than an assertion. `src/reason.rs`'s comment says seventeen and names them;
/// that list said SIXTEEN until it was checked against the W3C source. Two
/// independent transcriptions agreeing is the only thing available here, since
/// nobody on this project holds the standard in machine-readable form.
#[test]
fn the_seventeen_false_concluding_rules_agree_with_the_engine() {
    let ours: BTreeSet<&str> = OWL2_RL_RULES
        .iter()
        .filter(|r| r.concludes_false)
        .map(|r| r.name)
        .collect();
    assert_eq!(ours.len(), 17, "got {ours:?}");

    let source = std::fs::read_to_string(repo().join("src").join("reason.rs"))
        .expect("src/reason.rs must be readable");
    let block = source
        .split("Seventeen rules of the OWL 2 RL profile")
        .nth(1)
        .expect("the comment naming the seventeen must still be there")
        .split("(Seventeen is the count")
        .next()
        .expect("the comment ends before the aside about how the count was taken");
    for name in &ours {
        assert!(
            block.contains(&format!("`{name}`")),
            "src/reason.rs's own list of the seventeen does not name {name}"
        );
    }

    // And every rule the clash detector says it does NOT look for is one of the
    // seventeen. A name there that concludes a triple would be a category error.
    for (name, _) in open_ontologies::reason::CLASH_RULES_NOT_DETECTED {
        assert!(
            ours.contains(name),
            "{name} is listed as an undetected CLASH rule and does not conclude false"
        );
    }
}

/// **Gate.** `reason::RULES_EVALUATED` is the rules `src/reason.rs` emits.
///
/// The list is the source of the figure "37 of 78". A figure next to the thing
/// it measures must be derived and never typed, and a `const` is typed, so this
/// greps the file for its own `emit` calls and refuses to let the two disagree.
/// Add a rule without a line, or a line without a rule, and this fails.
#[test]
fn the_evaluated_rule_list_is_the_rules_this_file_emits() {
    let source = std::fs::read_to_string(repo().join("src").join("reason.rs"))
        .expect("src/reason.rs must be readable");

    // Two sources, because the engine names a rule in two places. Most rows
    // live in the `BUILTIN_RULES` table and fire as `Fired::Bound`; the six
    // that chain their own premises name themselves at the call site as
    // `Fired::Chained`. Reading only one of the two would silently under-count,
    // which is the failure this gate exists to prevent.
    //
    // This used to split on `emit((`, which stopped matching anything when the
    // emit closure was changed to take a `Fired`. The assertion below caught
    // that rather than letting the list quietly become empty.
    let mut emitted: BTreeSet<String> = BTreeSet::new();
    for chunk in source.split("BuiltinRule { name: \"").skip(1) {
        let Some(close) = chunk.find('"') else { continue };
        emitted.insert(chunk[..close].to_string());
    }
    let table_rows = emitted.len();
    for chunk in source.split("Fired::Chained(\"").skip(1) {
        let Some(close) = chunk.find('"') else { continue };
        emitted.insert(chunk[..close].to_string());
    }
    assert!(
        table_rows > 0,
        "the grep itself is broken: no BUILTIN_RULES row found"
    );
    assert!(
        emitted.len() > table_rows,
        "the grep itself is broken: no Fired::Chained call site found, and the \
         engine has six of them"
    );

    let declared: BTreeSet<String> = open_ontologies::reason::RULES_EVALUATED
        .iter()
        .map(|(n, _)| n.to_string())
        .collect();
    assert_eq!(
        declared, emitted,
        "reason::RULES_EVALUATED and the emit calls in src/reason.rs disagree. The emit calls \
         are the measurement and the constant is the claim"
    );
    assert_eq!(declared.len(), 37);

    // The profile column is one of the three the reasoner accepts.
    for (name, profile) in open_ontologies::reason::RULES_EVALUATED {
        assert!(
            ["rdfs", "owl-rl", "owl-rl-ext"].contains(profile),
            "{name} is gated on a profile that does not exist: {profile}"
        );
    }
}

/// Every rule name the classifier attaches to an axiom exists in the table.
///
/// A typo would silently land in `NotImplemented` and report an axiom as
/// invisible when it is not, which is the failure mode this tool is supposed
/// to be the cure for.
#[test]
fn every_rule_the_classifier_names_is_a_real_rule() {
    let ttl = format!(
        "{PREFIXES}
:A a owl:Class ; rdfs:subClassOf :B ; owl:equivalentClass :C ; owl:disjointWith :D .
:B a owl:Class . :C a owl:Class . :D a owl:Class .
:r a owl:ObjectProperty, owl:TransitiveProperty, owl:SymmetricProperty, owl:FunctionalProperty,
     owl:InverseFunctionalProperty, owl:AsymmetricProperty, owl:IrreflexiveProperty ;
   rdfs:domain :A ; rdfs:range :B ; rdfs:subPropertyOf :s ; owl:inverseOf :s ;
   owl:propertyDisjointWith :s ; owl:equivalentProperty :s ; owl:propertyChainAxiom ( :s :s ) .
:s a owl:ObjectProperty .
:A owl:hasKey ( :r ) .
:a owl:sameAs :b ; owl:differentFrom :c .
:E a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:allValuesFrom :B ] .
:F a owl:Class ; owl:equivalentClass [ owl:intersectionOf ( :A :B ) ] .
:G a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:hasValue :a ] .
"
    );
    let v = report(&ttl);
    assert!(v["axioms_classified"].as_u64().unwrap_or(0) > 15, "{v}");

    let known: BTreeSet<&str> = OWL2_RL_RULES.iter().map(|r| r.name).collect();
    let mut checked = 0usize;
    for bucket in [
        &v["inside_the_fragment_but_a_rule_is_not_implemented"]["axioms"],
        &v["outside_the_fragment"]["axioms"],
    ] {
        for a in bucket.as_array().expect("a list") {
            for r in a["rules_that_would_evaluate_it"].as_array().unwrap_or(&Vec::new()) {
                let name = r.as_str().expect("a rule name");
                assert!(known.contains(name), "{name} is not an OWL 2 RL rule");
                checked += 1;
            }
        }
    }
    assert!(checked > 0, "no rule name was checked, so this gate proved nothing");
}

// ── 2. Outside the fragment ─────────────────────────────────────────────────

/// **Gate.** A disjunction in the consequent is reported OUTSIDE the fragment,
/// with the reason, and it is not in the unimplemented bucket.
///
/// `Adult ⊑ Man ⊔ Woman` is the textbook non-Horn axiom: a Horn clause has one
/// atom in its head. No amount of work on `src/reason.rs` makes this visible,
/// and reporting it beside `owl:InverseFunctionalProperty` would tell a reader
/// to file the wrong bug.
#[test]
fn a_disjunctive_consequent_is_reported_outside_the_fragment() {
    let ttl = format!(
        "{PREFIXES}
:Adult a owl:Class ; rdfs:subClassOf [ owl:unionOf ( :Man :Woman ) ] .
:Man a owl:Class . :Woman a owl:Class .
:Safe a owl:Class ; rdfs:subClassOf :Adult .
"
    );
    let v = report(&ttl);

    let row = kind_row(&v, "rdfs:subClassOf");
    assert_eq!(row["total"], 2, "two subsumptions: {row}");
    assert_eq!(row["outside"], 1, "exactly one of them is disjunctive: {row}");
    assert_eq!(row["inside"], 1, "and the other is not: {row}");
    assert_eq!(row["partially_inside"], 0, "a disjunctive HEAD does not split: {row}");

    assert_eq!(v["outside_the_fragment"]["count"], 1);
    assert_eq!(outside_axioms(&v), vec!["<http://e/Adult>"]);

    let entry = &v["outside_the_fragment"]["axioms"][0];
    assert_eq!(entry["standing"], "outside");
    let reason = entry["outside_because"][0]["reason"].as_str().unwrap_or("");
    assert!(
        reason.contains("disjunction in the consequent"),
        "the reason must name the construct a reader acts on, got {reason:?}"
    );
    assert_eq!(entry["outside_because"][0]["construct"], "owl:unionOf");
    assert_eq!(entry["outside_because"][0]["position"], "consequent");

    // And it is NOT in the other bucket. This is the whole distinction.
    assert!(
        !unimplemented_axioms(&v).contains(&"<http://e/Adult>".to_string()),
        "a non-Horn axiom is not an unimplemented rule: {}",
        v["inside_the_fragment_but_a_rule_is_not_implemented"]
    );
}

/// The other three reasons, each on an axiom built for it, each named.
#[test]
fn the_four_reasons_are_each_named_with_a_count() {
    let ttl = format!(
        "{PREFIXES}
:A a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom :B ] .
:B a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:minCardinality 2 ] .
:C a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:maxCardinality 3 ] .
[ owl:complementOf :B ] rdfs:subClassOf :C .
:r a owl:ObjectProperty .
"
    );
    let v = report(&ttl);
    let reasons: Vec<String> = v["reasons"]
        .as_array()
        .expect("a list")
        .iter()
        .map(|r| r["reason"].as_str().unwrap_or("").to_string())
        .collect();
    let joined = reasons.join(" || ");

    for wanted in [
        "existential in the head",
        "cardinality restriction",
        "negation in the antecedent",
    ] {
        assert!(joined.contains(wanted), "no reason mentions {wanted:?}: {joined}");
    }
    // Counted, not merely named.
    let total: u64 = v["reasons"]
        .as_array()
        .expect("a list")
        .iter()
        .map(|r| r["occurrences"].as_u64().unwrap_or(0))
        .sum();
    assert_eq!(total, 4, "four axioms, four reasons: {:?}", reasons);
}

/// **Gate.** `owl:ReflexiveProperty` is outside OWL 2 RL and is NOT outside
/// Horn logic, and the report says both.
///
/// `⊤(x) → r(x,x)` is a Horn clause. OWL 2 RL excludes the axiom form anyway,
/// because a rule over the terms in the graph cannot reach the part of the
/// domain nothing names. Saying "outside the fragment" without that
/// qualification would be false, so the qualification is a field.
#[test]
fn a_horn_axiom_that_owl2_rl_excludes_carries_the_qualification() {
    let ttl = format!("{PREFIXES}:r a owl:ObjectProperty, owl:ReflexiveProperty .\n");
    let v = report(&ttl);
    let entry = v["outside_the_fragment"]["axioms"]
        .as_array()
        .expect("a list")
        .iter()
        .find(|a| a["axiom_type"] == "owl:ReflexiveProperty")
        .unwrap_or_else(|| panic!("no ReflexiveProperty row in {}", v["outside_the_fragment"]));
    let note = entry["horn_but_outside_owl2_rl"].as_str().unwrap_or("");
    assert!(
        note.contains("Horn clause"),
        "the qualification must say it IS Horn, got {note:?}"
    );
}

// ── 3. Inside the fragment, and still invisible ─────────────────────────────

/// **Gate.** An axiom INSIDE the fragment whose rule this engine does not
/// implement lands in its own bucket, not with the non-Horn ones.
///
/// This is the test the tool exists for. `owl:InverseFunctionalProperty` says
/// that two subjects with one value are the same individual: Horn through and
/// through, and OWL 2 RL has `prp-ifp` for it. This engine has no `prp-ifp`. So
/// the axiom is inside the fragment AND invisible, and the fix is a patch to
/// `src/reason.rs` rather than a rewrite of the ontology. Merging the two
/// buckets would tell the reader to do the wrong thing.
///
/// `owl:hasKey` and `owl:FunctionalProperty` were the two examples here until
/// 21 December 2026. `prp-key` (#503) and `prp-fp` (#505) run now, so both are
/// seen, and the test says so beside the two that still are not.
#[test]
fn an_unimplemented_rule_is_not_reported_as_outside_the_fragment() {
    let ttl = format!(
        "{PREFIXES}
:Person a owl:Class ; owl:hasKey ( :ssn ) .
:ssn a owl:DatatypeProperty .
:mother a owl:ObjectProperty , owl:FunctionalProperty .
:passport a owl:ObjectProperty , owl:InverseFunctionalProperty .
:Monogamist a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :spouse ;
    owl:maxCardinality \"1\"^^xsd:nonNegativeInteger ] .
:spouse a owl:ObjectProperty .
:ancestor a owl:ObjectProperty ; owl:propertyChainAxiom ( :parent :ancestor ) .
:parent a owl:ObjectProperty .
:A a owl:Class ; rdfs:subClassOf :B .
:B a owl:Class .
"
    );
    let v = report(&ttl);

    // None of them is outside the fragment: all are Horn.
    assert_eq!(
        v["outside_the_fragment"]["count"], 0,
        "a key, a functional and an inverse-functional property, a maximum of one and a \
         property chain are ALL Horn: {}",
        v["outside_the_fragment"]
    );
    assert_eq!(kind_row(&v, "owl:hasKey")["outside"], 0);
    assert_eq!(kind_row(&v, "owl:hasKey")["inside"], 1);
    assert_eq!(kind_row(&v, "owl:FunctionalProperty")["inside"], 1);
    assert_eq!(kind_row(&v, "owl:InverseFunctionalProperty")["inside"], 1);
    assert_eq!(kind_row(&v, "owl:propertyChainAxiom")["inside"], 1);

    // Two ARE invisible, in the other bucket, each naming the rule that would
    // have seen them.
    assert_eq!(v["inside_the_fragment_but_a_rule_is_not_implemented"]["count"], 2);
    let subjects = unimplemented_axioms(&v);
    assert!(subjects.contains(&"<http://e/passport>".to_string()), "{subjects:?}");
    assert!(subjects.contains(&"<http://e/Monogamist>".to_string()), "{subjects:?}");

    let rows = v["inside_the_fragment_but_a_rule_is_not_implemented"]["axioms"]
        .as_array()
        .expect("a list");
    let inverse_functional = rows
        .iter()
        .find(|a| a["axiom_type"] == "owl:InverseFunctionalProperty")
        .expect("the inverse-functional row");
    assert_eq!(
        inverse_functional["standing"], "inside",
        "an inverse-functional property is inside the fragment"
    );
    assert_eq!(inverse_functional["rules_this_engine_does_not"][0]["rule"], "prp-ifp");
    assert_eq!(inverse_functional["rules_this_engine_does_not"][0]["status"], "not_implemented");

    // The unqualified maximum has two rules. `cls-maxc1` is the clash at zero
    // and is detected; `cls-maxc2` is the identity at one and nobody wrote it.
    let maximum = rows
        .iter()
        .find(|a| a["subject"] == "<http://e/Monogamist>")
        .expect("the maximum-of-one row");
    let missing = maximum["rules_this_engine_does_not"].as_array().expect("a list");
    assert_eq!(missing.len(), 1, "{missing:?}");
    assert_eq!(missing[0]["rule"], "cls-maxc2");
    assert_eq!(missing[0]["status"], "not_implemented");

    // The key and the functional property were in that bucket until #503 and
    // #505. `prp-key` and `prp-fp` run now, so both are seen and the bucket
    // does not name them.
    assert!(!subjects.contains(&"<http://e/Person>".to_string()), "{subjects:?}");
    assert!(!subjects.contains(&"<http://e/mother>".to_string()), "{subjects:?}");
    assert_eq!(kind_row(&v, "owl:hasKey")["inside_and_every_rule_implemented"], 1);
    assert_eq!(kind_row(&v, "owl:FunctionalProperty")["inside_and_every_rule_implemented"], 1);

    // The property chain was in that bucket until #504. `prp-spo2` runs now, so
    // the chain is seen and the bucket does not name it.
    assert!(!subjects.contains(&"<http://e/ancestor>".to_string()), "{subjects:?}");
    assert_eq!(kind_row(&v, "owl:propertyChainAxiom")["inside_and_every_rule_implemented"], 1);

    // And the clean subsumption is in neither bucket: `cax-sco` and `scm-sco`
    // are both implemented, so the flag means something.
    assert!(!subjects.contains(&"<http://e/A>".to_string()), "{subjects:?}");
    assert_eq!(kind_row(&v, "rdfs:subClassOf")["inside_and_every_rule_implemented"], 1);

    // The headline: what the rule table does not fully see, however it came to
    // be that way, with the causes still separately available because they are
    // fixed in different places.
    let head = &v["not_fully_seen_by_the_rule_table"];
    assert_eq!(head["axioms"], 2);
    assert_eq!(head["wholly_outside_the_fragment"], 0);
    assert_eq!(head["partially_inside_the_fragment"], 0);
    assert_eq!(head["inside_but_a_rule_is_not_implemented"], 2);
}

/// A rule that concludes `false` and that the clash detector does not look for
/// is reported as such, with the engine's own reason, and not as
/// `not_implemented`.
///
/// `cls-maxqc1` is the case: `owl:maxQualifiedCardinality 0` is not looked for,
/// while `owl:maxCardinality 0` is, by `cls-maxc1`. A reader who rewrites the
/// restriction unqualified gets it back, and only the specific reason tells
/// them that. The rule beside it that concludes a triple and that nobody
/// wrote, `cls-maxqc4`, is a different failure and keeps the other word.
/// (`cls-maxqc3` was the example until it was written, #506: it runs at
/// `owl-rl-ext` and is not reported as missing.)
#[test]
fn an_undetected_clash_rule_keeps_its_own_word_and_its_own_reason() {
    let ttl = format!(
        "{PREFIXES}
:C a owl:Class ; rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :p ;
    owl:maxQualifiedCardinality \"0\"^^xsd:nonNegativeInteger ; owl:onClass :D ] .
:D a owl:Class . :p a owl:ObjectProperty .
"
    );
    let v = report(&ttl);
    let rows = v["inside_the_fragment_but_a_rule_is_not_implemented"]["axioms"]
        .as_array()
        .expect("a list");
    let missing: Vec<&serde_json::Value> = rows
        .iter()
        .flat_map(|a| a["rules_this_engine_does_not"].as_array().into_iter().flatten())
        .collect();
    let qc1 = missing
        .iter()
        .find(|r| r["rule"] == "cls-maxqc1")
        .unwrap_or_else(|| panic!("cls-maxqc1 is not reported as missing: {rows:?}"));
    assert_eq!(
        qc1["status"], "clash_not_detected",
        "a rule that concludes `false` and is not looked for is not the same failure as a rule \
         nobody wrote"
    );
    let why = qc1["why"].as_str().unwrap_or("");
    assert!(
        why.contains("owl:maxCardinality 0"),
        "the reason must name the spelling that IS detected, got {why:?}"
    );
    let qc4 = missing.iter().find(|r| r["rule"] == "cls-maxqc4").expect("cls-maxqc4");
    assert_eq!(qc4["status"], "not_implemented");
    assert!(
        !missing.iter().any(|r| r["rule"] == "cls-maxqc3"),
        "cls-maxqc3 runs since #506 and is reported as missing: {missing:?}"
    );
}

/// #454: the list spelling of a disjointness is seen now, as the pairwise one
/// always was. It used to sit in the not-implemented bucket under
/// `clash_not_detected`, because the clash detector read no RDF lists.
#[test]
fn a_list_shaped_clash_axiom_is_seen_as_the_pairwise_one_is() {
    let ttl = format!(
        "{PREFIXES}
[] a owl:AllDisjointClasses ; owl:members ( :A :B :C ) .
[] a owl:AllDisjointProperties ; owl:members ( :p :q ) .
[] a owl:AllDifferent ; owl:members ( :a :b ) .
:A a owl:Class ; owl:disjointWith :B .
:B a owl:Class . :C a owl:Class .
"
    );
    let v = report(&ttl);
    for kind in [
        "owl:disjointWith",
        "owl:AllDisjointClasses",
        "owl:AllDisjointProperties",
        "owl:AllDifferent",
    ] {
        assert_eq!(
            kind_row(&v, kind)["inside_and_every_rule_implemented"], 1,
            "{kind} is detected and the report says otherwise: {}",
            kind_row(&v, kind)
        );
    }
    let rows = v["inside_the_fragment_but_a_rule_is_not_implemented"]["axioms"]
        .as_array()
        .expect("a list");
    assert!(
        !rows.iter().any(|a| a["axiom_type"]
            .as_str()
            .is_some_and(|k| k.starts_with("owl:All"))),
        "a list-shaped axiom is still in the not-implemented bucket: {rows:?}"
    );
}

/// **Regression.** `owl:Thing` is excluded from the top-level `Class`
/// alternative of both OWL 2 RL class grammars and is ADMITTED as a filler, and
/// this classifier refused it as a filler for its first hour.
///
/// Section 4.2.3's `subObjectSomeValuesFrom` has a second alternative that is
/// literally `'ObjectSomeValuesFrom' '(' ObjectPropertyExpression owl:Thing
/// ')'`, and `superObjectMaxCardinality` has the matching one. `cls-svf2`,
/// `cls-maxqc2` and `cls-maxqc4` are the rules for exactly those cases, and
/// `cls-maxqc2` keys on `T(?x, owl:onClass, owl:Thing)` outright. Reporting
/// such an axiom as outside the fragment is a FALSE POSITIVE, and a report
/// whose job is to tell a user what is invisible has to be trusted not to
/// invent losses.
///
/// Found by extracting the two grammars from the recommendation's HTML rather
/// than by reasoning about them, which is the only reason it was found at all.
#[test]
fn owl_thing_as_a_filler_is_inside_the_fragment() {
    let ttl = format!(
        "{PREFIXES}
[ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom owl:Thing ] rdfs:subClassOf :A .
:B rdfs:subClassOf
  [ a owl:Restriction ; owl:onProperty :r ; owl:maxQualifiedCardinality 1 ; owl:onClass owl:Thing ] .
:A a owl:Class . :B a owl:Class . :r a owl:ObjectProperty .
"
    );
    let v = report(&ttl);
    assert_eq!(
        v["outside_the_fragment"]["count"], 0,
        "`exists r . Thing subClassOf A` is cls-svf2 and `B subClassOf max 1 r . Thing` is \
         cls-maxqc4; both are legal OWL 2 RL: {v}"
    );
    assert_eq!(v["partially_inside_the_fragment"]["count"], 0, "{v}");
    assert_eq!(kind_row(&v, "rdfs:subClassOf")["inside"], 2, "{v}");

    // And `owl:Thing` in the ANTECEDENT of a subsumption, which is the position
    // the grammar really does exclude, is still reported. Otherwise this test
    // would pass on a classifier that had stopped looking at owl:Thing at all.
    let universal = format!("{PREFIXES}owl:Thing rdfs:subClassOf :A .\n:A a owl:Class .\n");
    let v = report(&universal);
    assert_eq!(v["outside_the_fragment"]["count"], 1, "{v}");
    let why = v["outside_the_fragment"]["axioms"][0]["outside_because"][0]["reason"]
        .as_str()
        .unwrap_or("");
    assert!(why.contains("every element of the domain"), "got {why:?}");
}

// ── 4. Partial, and the splitting asymmetry ─────────────────────────────────

/// An equivalence with an existential on one side keeps the direction the rule
/// table evaluates, and is reported `partially_inside` rather than as either
/// extreme.
///
/// `A ≡ ∃r.B` is `∃r.B ⊑ A`, which is exactly `cls-svf1`, and `A ⊑ ∃r.B`,
/// which is an existential in the head. Reporting the whole axiom as outside
/// would say the engine sees nothing of it, and reporting it as inside would
/// say it sees all of it. Both are false.
#[test]
fn an_equivalence_with_one_horn_direction_is_partial() {
    let ttl = format!(
        "{PREFIXES}
:Parent a owl:Class ;
  owl:equivalentClass [ a owl:Restriction ; owl:onProperty :hasChild ; owl:someValuesFrom :Person ] .
:Person a owl:Class .
:hasChild a owl:ObjectProperty .
"
    );
    let v = report(&ttl);
    let row = kind_row(&v, "owl:equivalentClass");
    assert_eq!(row["partially_inside"], 1, "{row}");
    assert_eq!(row["inside"], 0, "{row}");
    assert_eq!(row["outside"], 0, "{row}");

    // In the PARTIAL bucket and not the outside one. A bucket called `outside`
    // holding an axiom the rules half evaluate would be false in its own name.
    assert_eq!(v["outside_the_fragment"]["count"], 0, "{v}");
    assert_eq!(v["partially_inside_the_fragment"]["count"], 1, "{v}");
    let entry = &v["partially_inside_the_fragment"]["axioms"][0];
    assert_eq!(entry["standing"], "partially_inside");
    let reason = entry["outside_because"][0]["reason"].as_str().unwrap_or("");
    assert!(reason.contains("existential in the head"), "{reason}");
    assert!(
        v["partially_inside_the_fragment"]["why_not_outside"]
            .as_str()
            .unwrap_or("")
            .contains("does NOT split"),
        "the report states the asymmetry that makes the split sound: {v}"
    );
}

/// **Gate.** The asymmetry: a conjunction splits in the consequent and does
/// NOT split in the antecedent.
///
/// `A ⊑ B ⊓ Out` keeps `A ⊑ B`, so it is `partially_inside`. `A ⊓ Out ⊑ C`
/// keeps nothing, because dropping a conjunct from a rule BODY makes the rule
/// fire more often, which is unsound rather than weaker, so it is `outside`.
/// A classifier that treated the two alike would be reporting a rule that
/// fires on cases the user never wrote.
#[test]
fn a_conjunctive_body_with_one_bad_conjunct_is_outside_not_partial() {
    let head = format!(
        "{PREFIXES}
:A a owl:Class ; rdfs:subClassOf
  [ owl:intersectionOf ( :B [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom :C ] ) ] .
:B a owl:Class . :C a owl:Class . :r a owl:ObjectProperty .
"
    );
    let v = report(&head);
    let row = kind_row(&v, "rdfs:subClassOf");
    assert_eq!(
        row["partially_inside"], 1,
        "`A subClassOf (B and exists r.C)` keeps its `A subClassOf B` half: {row}"
    );
    assert_eq!(row["outside"], 0, "{row}");

    let body = format!(
        "{PREFIXES}
[ owl:intersectionOf ( :B [ a owl:Restriction ; owl:onProperty :r ; owl:allValuesFrom :C ] ) ]
  rdfs:subClassOf :A .
:A a owl:Class . :B a owl:Class . :C a owl:Class . :r a owl:ObjectProperty .
"
    );
    let v = report(&body);
    let row = kind_row(&v, "rdfs:subClassOf");
    assert_eq!(
        row["outside"], 1,
        "a conjunctive BODY does not split: dropping a conjunct makes the rule fire more \
         often, which is unsound and not merely weaker. {row}"
    );
    assert_eq!(row["partially_inside"], 0, "{row}");
}

/// A disjunction in the ANTECEDENT splits, which is the mirror of the above and
/// the reason the asymmetry is about position and not about the connective.
#[test]
fn a_disjunctive_body_splits_where_a_disjunctive_head_does_not() {
    let ttl = format!(
        "{PREFIXES}
[ owl:unionOf ( :B [ a owl:Restriction ; owl:onProperty :r ; owl:allValuesFrom :C ] ) ]
  rdfs:subClassOf :A .
:A a owl:Class . :B a owl:Class . :C a owl:Class . :r a owl:ObjectProperty .
"
    );
    let v = report(&ttl);
    assert_eq!(
        kind_row(&v, "rdfs:subClassOf")["partially_inside"], 1,
        "`(B or all r.C) subClassOf A` keeps `B subClassOf A`: {v}"
    );
}

// ── 5. Nothing is passed over in silence ────────────────────────────────────

/// **Gate.** Every triple in the store is either classified as an axiom or
/// counted in a named `not_classified` bucket.
///
/// A tool that reports on a fragment and leaves the rest uncounted is the shape
/// this module exists to attack, so it must not be that shape itself.
#[test]
fn every_triple_lands_somewhere() {
    // Built here rather than loaded, and deliberately mixed: schema axioms of
    // every standing, a class expression with its RDF list, an annotation, a
    // declaration, a data assertion and an object assertion. A fixture that
    // happened to contain no schema axiom would pass the partition check while
    // proving nothing, which is how this test first went green on a file that
    // turned out to be pure instance data.
    let ttl = format!(
        "{PREFIXES}
:A a owl:Class ; rdfs:label \"A\" ; rdfs:subClassOf [ owl:unionOf ( :B :C ) ] .
:B a owl:Class ; rdfs:subClassOf :C ; owl:disjointWith :D .
:C a owl:Class ; owl:equivalentClass
  [ a owl:Restriction ; owl:onProperty :r ; owl:someValuesFrom :D ] .
:D a owl:Class ; owl:hasKey ( :r ) .
:r a owl:ObjectProperty, owl:TransitiveProperty ; rdfs:domain :A ; rdfs:range :B ;
   owl:propertyChainAxiom ( :r :r ) ; owl:inverseOf :s .
:s a owl:ObjectProperty .
:p a owl:DatatypeProperty .
:a a :A ; :r :b ; :p \"x\" ; owl:sameAs :b .
:b a :B .
"
    );
    let v = report(&ttl);

    let classified = v["axioms_classified"].as_u64().expect("a count");
    let unclassified: u64 = v["not_classified"]["counts"]
        .as_array()
        .expect("a list")
        .iter()
        .map(|c| c["occurrences"].as_u64().unwrap_or(0))
        .sum();
    assert_eq!(
        classified + unclassified,
        v["triples"].as_u64().expect("a count"),
        "the partition is not total: {classified} + {unclassified} against {}",
        v["triples"]
    );
    assert!(classified >= 11, "the fixture has schema axioms of every standing: {classified}");
    // And each of the three standings is present, so the partition above is
    // over a real mixture rather than over one bucket.
    assert!(v["outside_the_fragment"]["count"].as_u64().unwrap_or(0) > 0, "{v}");
    assert!(
        v["inside_the_fragment_but_a_rule_is_not_implemented"]["count"]
            .as_u64()
            .unwrap_or(0)
            > 0,
        "{v}"
    );
    let partial: u64 = v["by_axiom_type"]
        .as_array()
        .expect("a list")
        .iter()
        .map(|r| r["partially_inside"].as_u64().unwrap_or(0))
        .sum();
    assert!(partial > 0, "the equivalentClass with an existential on one side is partial: {v}");
    // The headline counts each axiom once: every classified axiom that is not
    // fully seen. The causes are NOT disjoint. The equivalence above is half
    // outside the fragment and also waits on cax-eqc1, so it is in two lists,
    // and this test used to assert that the lists add up to the headline,
    // which held only because the headline was their sum.
    let head = &v["not_fully_seen_by_the_rule_table"];
    let fully_seen: u64 = v["by_axiom_type"]
        .as_array()
        .expect("a list")
        .iter()
        .map(|r| r["inside_and_every_rule_implemented"].as_u64().unwrap_or(0))
        .sum();
    assert_eq!(head["axioms"].as_u64().unwrap_or(0), classified - fully_seen, "{head}");
    let causes = head["wholly_outside_the_fragment"].as_u64().unwrap_or(0)
        + head["partially_inside_the_fragment"].as_u64().unwrap_or(0)
        + head["inside_but_a_rule_is_not_implemented"].as_u64().unwrap_or(0)
        + head["inside_but_a_property_is_a_blank_node"].as_u64().unwrap_or(0);
    assert!(
        causes > head["axioms"].as_u64().unwrap_or(0),
        "the fixture holds an axiom with two causes, so the lists overlap: {head}"
    );
    assert_eq!(head["partially_inside_the_fragment"].as_u64().unwrap_or(0), partial);
    let outside: u64 = v["by_axiom_type"]
        .as_array()
        .expect("a list")
        .iter()
        .map(|r| r["outside"].as_u64().unwrap_or(0))
        .sum();
    assert_eq!(head["wholly_outside_the_fragment"].as_u64().unwrap_or(0), outside);
}

/// An ontology entirely inside the fragment, with every rule implemented,
/// reports nothing invisible. Without this the flag could be true always and
/// still pass every test above.
#[test]
fn an_ontology_the_rule_table_fully_sees_reports_nothing_invisible() {
    let ttl = format!(
        "{PREFIXES}
:A a owl:Class ; rdfs:subClassOf :B ; owl:disjointWith :D .
:B a owl:Class ; rdfs:subClassOf :Top .
:D a owl:Class . :Top a owl:Class .
:r a owl:ObjectProperty, owl:TransitiveProperty ; rdfs:domain :A ; rdfs:range :B .
:a a :A . :a :r :b . :b a :B .
"
    );
    let v = report(&ttl);
    assert_eq!(v["outside_the_fragment"]["count"], 0, "{v}");
    assert_eq!(
        v["inside_the_fragment_but_a_rule_is_not_implemented"]["count"], 0,
        "{}",
        v["inside_the_fragment_but_a_rule_is_not_implemented"]
    );
    assert_eq!(v["not_fully_seen_by_the_rule_table"]["axioms"], 0);
    assert_eq!(v["axioms_classified"], 6, "{v}");
}

/// A long listing is capped and the cap is reported, so it hides the listing
/// and never the scale. The same discipline `onto_defects` uses.
#[test]
fn a_long_listing_is_capped_and_says_so() {
    let mut ttl = String::from(PREFIXES);
    for i in 0..60 {
        ttl.push_str(&format!(
            ":C{i} a owl:Class ; rdfs:subClassOf [ owl:unionOf ( :X :Y ) ] .\n"
        ));
    }
    ttl.push_str(":X a owl:Class . :Y a owl:Class .\n");
    let v = report(&ttl);
    assert_eq!(v["outside_the_fragment"]["count"], 60);
    assert_eq!(v["outside_the_fragment"]["listed"], 50, "capped at MAX_LISTED");
    assert_eq!(v["outside_the_fragment"]["truncated"], true);
}

/// The report's rule-table figures are the derived ones, in the output, so a
/// reader does not have to take the prose for it.
#[test]
fn the_report_carries_the_derived_rule_counts() {
    let v = report(&format!("{PREFIXES}:A a owl:Class .\n"));
    assert_eq!(v["rule_table"]["owl2_rl_rules"], 78);
    assert_eq!(v["rule_table"]["evaluated_in_the_fixpoint"], 37);
    assert_eq!(v["rule_table"]["detected_as_a_clash"], 14);
    assert_eq!(v["rule_table"]["concludes_false_and_not_detected"], 3);
    assert_eq!(v["rule_table"]["not_implemented"], 24);
    let names = v["rule_table"]["not_implemented_names"].as_array().expect("a list");
    assert_eq!(names.len(), 24);
    // The per-profile counts are derived from reason::RULES_EVALUATED and nest.
    // A report quoting all 37 to an `rdfs` run would describe a table that run
    // never used.
    let by_profile = &v["rule_table"]["evaluated_by_profile"];
    assert_eq!(by_profile["rdfs"], 6);
    assert_eq!(by_profile["owl-rl"], 24);
    assert_eq!(by_profile["owl-rl-ext"], 37);
    assert!(names.iter().any(|n| n == "prp-ifp"));
    for runs_now in ["prp-key", "prp-fp", "cls-maxqc3"] {
        assert!(
            !names.iter().any(|n| n == runs_now),
            "{runs_now} runs since #503, #505 and #506"
        );
    }
    for sibling in ["cls-maxc2", "cls-maxqc4"] {
        assert!(names.iter().any(|n| n == sibling), "{sibling} is not evaluated");
    }
    assert!(!names.iter().any(|n| n == "prp-spo2"), "prp-spo2 runs since #504");
    assert!(names.iter().any(|n| n == "eq-ref"), "eq-ref stays out");
    assert!(!names.iter().any(|n| n == "eq-trans"), "eq-trans runs since #454");
    // And the two dimensions are described in the output, not only in a doc.
    assert!(v["two_dimensions_never_merged"]["fragment"].is_string());
    assert!(v["two_dimensions_never_merged"]["engine"].is_string());
}

// ── 6. A property that is a blank node ──────────────────────────────────────

const BLANK_PROPERTY: &str = "inside_the_fragment_but_a_property_is_a_blank_node";

fn all_triples(ttl: &str) -> (Arc<GraphStore>, Vec<(String, String, String)>) {
    let graph = Arc::new(GraphStore::new());
    graph.load_turtle(ttl, None).expect("turtle parses");
    let triples = graph.all_triples().expect("the store reads back");
    (graph, triples)
}

/// The bucket of axioms over an anonymous inverse the run names (#528).
const NAMED_INVERSE: &str = "inside_the_fragment_through_an_anonymous_inverse";

/// The rows of `bucket` with the given axiom type.
fn rows_in<'a>(v: &'a serde_json::Value, bucket: &str, kind: &str) -> Vec<&'a serde_json::Value> {
    v[bucket]["axioms"]
        .as_array()
        .unwrap_or_else(|| panic!("{bucket} has no axiom list in {v}"))
        .iter()
        .filter(|a| a["axiom_type"] == kind)
        .collect()
}

/// The rows of the blank-property bucket with the given axiom type.
fn blank_property_rows<'a>(v: &'a serde_json::Value, kind: &str) -> Vec<&'a serde_json::Value> {
    rows_in(v, BLANK_PROPERTY, kind)
}

/// #512. A blank node where a property goes, and nothing says what it is the
/// inverse of: `:q rdfs:subPropertyOf _:p` has no OWL 2 reading, and `prp-spo1`
/// would conclude `:A _:p :A`, which no RDF triple can be. The engine refuses
/// it and says so, and the report does not count the axiom as fully seen on
/// the strength of the rule being implemented.
#[test]
fn an_axiom_over_a_bare_blank_property_is_not_reported_as_fully_seen() {
    let ttl = format!("{PREFIXES}\n:q rdfs:subPropertyOf _:p .\n:A :q :A .\n");
    let v = report(&ttl);

    assert_eq!(v[BLANK_PROPERTY]["count"], 1, "{v}");
    let rows = blank_property_rows(&v, "rdfs:subPropertyOf");
    assert_eq!(rows.len(), 1, "{}", v[BLANK_PROPERTY]);
    let props = rows[0]["anonymous_properties"].as_array().expect("a list");
    assert_eq!(props.len(), 1, "{}", rows[0]);
    assert!(props[0]["node"].as_str().unwrap().starts_with("_:"), "{}", props[0]);
    assert_eq!(props[0]["position"], "object");
    assert!(props[0]["inverse_of"].is_null(), "{}", props[0]);
    // The key is there and says no, so a reader can tell "not named" from a
    // report that never asked.
    assert_eq!(
        props[0].get("named_for_the_run_as"),
        Some(&serde_json::Value::Null),
        "{}",
        props[0]
    );
    let row = kind_row(&v, "rdfs:subPropertyOf");
    assert_eq!(row["inside_and_every_rule_implemented"], 0, "{row}");
    assert_eq!(row["inside_but_a_property_is_a_blank_node"], 1, "{row}");
    assert_eq!(v["not_fully_seen_by_the_rule_table"]["inside_but_a_property_is_a_blank_node"], 1);
    assert_eq!(v[NAMED_INVERSE]["count"], 0, "{}", v[NAMED_INVERSE]);

    // The engine and the report agree: the run refuses the triple the axiom
    // needed and writes nothing with a blank predicate.
    let (graph, _) = all_triples(&ttl);
    let run: serde_json::Value = serde_json::from_str(
        &open_ontologies::reason::Reasoner::run(&graph, "owl-rl", true).expect("the run completes"),
    )
    .expect("the result is JSON");
    assert_eq!(run["skipped_unserialisable"], 1, "{run}");
    assert!(run.get("anonymous_inverse_properties").is_none(), "{run}");
}

/// #512 and #528. `SubObjectPropertyOf(ObjectInverseOf(:r) :t)` reaches RDF as
/// a blank node carrying `owl:inverseOf`, and every rule that would carry
/// `:b :r :a` to `:a :t :b` needs that blank node as the predicate of a
/// triple. Since decision 0022 the run names the node with a reserved IRI, so
/// both axioms are seen, and the report lists them apart with the IRI rather
/// than in the blank-node bucket.
#[test]
fn an_axiom_over_an_anonymous_inverse_is_seen_because_the_run_names_it() {
    let ttl = format!("{PREFIXES}\n[ owl:inverseOf :r ] rdfs:subPropertyOf :t .\n:b :r :a .\n");
    let v = report(&ttl);

    assert_eq!(v[BLANK_PROPERTY]["count"], 0, "{}", v[BLANK_PROPERTY]);
    assert_eq!(v[NAMED_INVERSE]["count"], 2, "{v}");
    for kind in ["owl:inverseOf", "rdfs:subPropertyOf"] {
        let rows = rows_in(&v, NAMED_INVERSE, kind);
        assert_eq!(rows.len(), 1, "one {kind} axiom in {}", v[NAMED_INVERSE]);
        let props = rows[0]["anonymous_properties"].as_array().expect("a list");
        assert_eq!(props.len(), 1, "{}", rows[0]);
        let node = props[0]["node"].as_str().unwrap();
        assert!(node.starts_with("_:"), "{}", props[0]);
        assert_eq!(props[0]["position"], "subject");
        assert_eq!(props[0]["inverse_of"], "<http://e/r>");
        assert_eq!(
            props[0]["named_for_the_run_as"],
            format!(
                "<https://open-ontologies.org/.well-known/genid/inverse/{}>",
                &node[2..]
            ),
            "{}",
            props[0]
        );
        let row = kind_row(&v, kind);
        assert_eq!(row["inside_and_every_rule_implemented"], 1, "{row}");
        assert_eq!(row["inside_but_a_property_is_a_blank_node"], 0, "{row}");
        assert_eq!(row["inside_through_an_anonymous_inverse"], 1, "{row}");
    }
    let headline = &v["not_fully_seen_by_the_rule_table"];
    assert_eq!(headline["axioms"], 0, "{headline}");
    assert_eq!(headline["inside_but_a_property_is_a_blank_node"], 0, "{headline}");

    // The engine and the report agree: the run concludes `:a :t :b`.
    let (graph, _) = all_triples(&ttl);
    let run: serde_json::Value = serde_json::from_str(
        &open_ontologies::reason::Reasoner::run(&graph, "owl-rl", true).expect("the run completes"),
    )
    .expect("the result is JSON");
    assert!(run.get("skipped_unserialisable").is_none(), "{run}");
    assert_eq!(run["anonymous_inverse_properties"]["named"], 1, "{run}");
    let after = graph.all_triples().expect("the store reads back");
    assert!(
        after
            .iter()
            .any(|(s, p, o)| s == "<http://e/a>" && p == "<http://e/t>" && o == "<http://e/b>"),
        "the run did not conclude :a :t :b: {run}"
    );
}

/// An inverse whose reserved IRI the store already uses is left blank by the
/// run, so the report keeps it in the blank-node bucket. N-Triples, so the
/// label is the one written here.
#[test]
fn an_inverse_whose_name_is_in_use_stays_in_the_blank_node_bucket() {
    let nt = "_:inv <http://www.w3.org/2002/07/owl#inverseOf> <http://e/r> .\n\
              _:inv <http://www.w3.org/2000/01/rdf-schema#subPropertyOf> <http://e/t> .\n\
              <https://open-ontologies.org/.well-known/genid/inverse/inv> <http://e/p> <http://e/o> .\n";
    let graph = Arc::new(GraphStore::new());
    graph.load_ntriples(nt).expect("N-Triples parses");
    let v: serde_json::Value =
        serde_json::from_str(&DlpBoundary::check(&graph).expect("the report is built")).unwrap();
    assert_eq!(v[BLANK_PROPERTY]["count"], 2, "{}", v[BLANK_PROPERTY]);
    assert_eq!(v[NAMED_INVERSE]["count"], 0, "{}", v[NAMED_INVERSE]);
    let props = &blank_property_rows(&v, "rdfs:subPropertyOf")[0]["anonymous_properties"];
    assert_eq!(props[0]["node"], "_:inv");
    assert_eq!(
        props[0].get("named_for_the_run_as"),
        Some(&serde_json::Value::Null),
        "{props}"
    );
}

/// Every rule the blank-property bucket can name is an OWL 2 RL rule. A typo
/// in the list would drop a rule from every row without a word.
#[test]
fn every_rule_that_needs_a_property_as_a_predicate_is_a_real_rule() {
    let known: BTreeSet<&str> = OWL2_RL_RULES.iter().map(|r| r.name).collect();
    let listed = open_ontologies::dlp::RULES_THAT_NEED_THE_PROPERTY_AS_A_PREDICATE;
    assert!(listed.len() >= 30, "the list lost rules: {}", listed.len());
    for name in listed {
        assert!(known.contains(name), "{name} is not an OWL 2 RL rule");
        assert!(!name.starts_with("scm-"), "{name} joins schema triples only");
    }
    // The row for #512's axiom names the two rules that need the node as a
    // predicate and not scm-spo, which reads `_:x rdfs:subPropertyOf :t` as a
    // schema triple. Since #528 the run names the node and the row is in the
    // bucket of axioms seen through a named inverse.
    let v = report(&format!("{PREFIXES}\n[ owl:inverseOf :r ] rdfs:subPropertyOf :t .\n"));
    let sub = rows_in(&v, NAMED_INVERSE, "rdfs:subPropertyOf");
    assert_eq!(sub[0]["anonymous_properties"][0]["rules_that_need_it_as_a_predicate"], serde_json::json!(["prp-spo1"]));
    let inv = rows_in(&v, NAMED_INVERSE, "owl:inverseOf");
    assert_eq!(
        inv[0]["anonymous_properties"][0]["rules_that_need_it_as_a_predicate"],
        serde_json::json!(["prp-inv1", "prp-inv2"])
    );
}

/// The control, and the advice the report gives. With the inverse NAMED the
/// same two axioms are fully seen, and the engine concludes `:a :t :b`.
/// Without this the bucket could hold every `owl:inverseOf` axiom and the test
/// above would still pass.
#[test]
fn a_named_inverse_is_fully_seen_and_the_engine_concludes_through_it() {
    let ttl = format!(
        "{PREFIXES}\n:rInv owl:inverseOf :r .\n:rInv rdfs:subPropertyOf :t .\n:b :r :a .\n"
    );
    let v = report(&ttl);
    assert_eq!(v[BLANK_PROPERTY]["count"], 0, "{}", v[BLANK_PROPERTY]);
    assert_eq!(v["not_fully_seen_by_the_rule_table"]["axioms"], 0);
    for kind in ["owl:inverseOf", "rdfs:subPropertyOf"] {
        assert_eq!(kind_row(&v, kind)["inside_and_every_rule_implemented"], 1);
    }

    let (graph, _) = all_triples(&ttl);
    open_ontologies::reason::Reasoner::run(&graph, "owl-rl", true).expect("the run completes");
    let after = graph.all_triples().expect("the store reads back");
    assert!(
        after.iter().any(|(s, p, o)| {
            s == "<http://e/a>" && p == "<http://e/t>" && o == "<http://e/b>"
        }),
        "the named inverse carries :b :r :a to :a :t :b"
    );
}

/// Every place a property stands in an axiom this report classifies, for both
/// kinds of blank property. One position left unread is one axiom shape still
/// reported as fully seen, or one inverse the run names reported as blocked.
#[test]
fn a_blank_node_is_found_in_every_property_position() {
    // A blank node that is the inverse of nothing is blocked; an inverse the
    // run names is not (#528).
    for (inverse, bucket, inverse_of) in [
        ("_:p", BLANK_PROPERTY, serde_json::Value::Null),
        ("[ owl:inverseOf :q ]", NAMED_INVERSE, serde_json::json!("<http://e/q>")),
    ] {
        every_property_position(inverse, bucket, &inverse_of);
    }
}

fn every_property_position(inverse: &str, bucket: &str, inverse_of: &serde_json::Value) {
    let named = bucket == NAMED_INVERSE;
    let cases: [(&str, String, &str, &str); 15] = [
        ("a sub-property", format!("{inverse} rdfs:subPropertyOf :t ."), "rdfs:subPropertyOf", "subject"),
        ("a super-property", format!(":p rdfs:subPropertyOf {inverse} ."), "rdfs:subPropertyOf", "object"),
        ("an equivalent property", format!(":p owl:equivalentProperty {inverse} ."), "owl:equivalentProperty", "object"),
        ("a disjoint property", format!(":p owl:propertyDisjointWith {inverse} ."), "owl:propertyDisjointWith", "object"),
        ("a domain", format!("{inverse} rdfs:domain :A ."), "rdfs:domain", "subject"),
        ("a range", format!("{inverse} rdfs:range :A ."), "rdfs:range", "subject"),
        ("a chain member", format!(":t owl:propertyChainAxiom ( :p {inverse} ) ."), "owl:propertyChainAxiom", "a member of the chain"),
        ("a key member", format!(":A owl:hasKey ( :p {inverse} ) ."), "owl:hasKey", "a member of the key"),
        ("a characteristic", format!("{inverse} a owl:TransitiveProperty ."), "owl:TransitiveProperty", "subject"),
        (
            "a negative assertion",
            format!(
                "[ a owl:NegativePropertyAssertion ; owl:sourceIndividual :a ; \
                 owl:assertionProperty {inverse} ; owl:targetIndividual :b ] ."
            ),
            "owl:NegativePropertyAssertion",
            "owl:assertionProperty",
        ),
        (
            "a member of AllDisjointProperties",
            format!("[ a owl:AllDisjointProperties ; owl:members ( :p {inverse} ) ] ."),
            "owl:AllDisjointProperties",
            "a member of owl:members",
        ),
        (
            "a restriction that is the superclass",
            format!(
                ":A rdfs:subClassOf [ a owl:Restriction ; owl:onProperty {inverse} ; \
                 owl:allValuesFrom :B ] ."
            ),
            "rdfs:subClassOf",
            "owl:onProperty",
        ),
        (
            "a restriction inside an intersection that is the subclass",
            format!(
                "[ owl:intersectionOf ( :B [ a owl:Restriction ; owl:onProperty {inverse} ; \
                 owl:someValuesFrom :C ] ) ] rdfs:subClassOf :A ."
            ),
            "rdfs:subClassOf",
            "owl:onProperty",
        ),
        (
            "a restriction on one side of an equivalence",
            format!(
                ":A owl:equivalentClass [ a owl:Restriction ; owl:onProperty {inverse} ; \
                 owl:hasValue :v ] ."
            ),
            "owl:equivalentClass",
            "owl:onProperty",
        ),
        (
            "a restriction that is a domain",
            format!(
                ":p rdfs:domain [ a owl:Restriction ; owl:onProperty {inverse} ; \
                 owl:allValuesFrom :B ] ."
            ),
            "rdfs:domain",
            "owl:onProperty",
        ),
    ];
    for (what, axiom, kind, position) in cases {
        let v = report(&format!("{PREFIXES}\n{axiom}\n"));
        let rows = rows_in(&v, bucket, kind);
        assert_eq!(rows.len(), 1, "{what} ({inverse}): no {kind} row in {}", v[bucket]);
        let props = rows[0]["anonymous_properties"].as_array().expect("a list");
        assert!(
            props.iter().any(|p| {
                p["position"] == position
                    && &p["inverse_of"] == inverse_of
                    && p["named_for_the_run_as"].is_string() == named
            }),
            "{what} ({inverse}): {position} not found in {}",
            rows[0]
        );
        let row = kind_row(&v, kind);
        if named {
            assert_eq!(
                row["inside_but_a_property_is_a_blank_node"], 0,
                "{what}: a named inverse is still reported as blocked"
            );
        } else {
            assert_eq!(
                row["inside_and_every_rule_implemented"], 0,
                "{what}: still counted as fully seen"
            );
        }
    }
}

/// A blank node that is a CLASS expression is not a property, and an axiom
/// between two of them is as visible as it ever was. The bucket is for a
/// blank node where a property goes and for nothing else.
#[test]
fn a_blank_class_expression_is_not_taken_for_a_blank_property() {
    let ttl = format!(
        "{PREFIXES}
:A rdfs:subClassOf [ a owl:Restriction ; owl:onProperty :r ; owl:allValuesFrom :B ] .
[ owl:intersectionOf ( :B :C ) ] rdfs:subClassOf :D .
"
    );
    let v = report(&ttl);
    assert_eq!(v[BLANK_PROPERTY]["count"], 0, "{}", v[BLANK_PROPERTY]);
    let headline = &v["not_fully_seen_by_the_rule_table"];
    assert_eq!(headline["inside_but_a_property_is_a_blank_node"], 0, "{headline}");
    assert_eq!(
        kind_row(&v, "rdfs:subClassOf")["inside_but_a_property_is_a_blank_node"], 0,
        "{v}"
    );
}

/// The headline counts AXIOMS. One equivalence can be half outside the
/// fragment and also wait on a rule this engine does not run, and it is then
/// in two lists, each of which is right to hold it. Adding the lists counted
/// it twice, so the headline said two axioms were not fully seen in an
/// ontology that states one.
#[test]
fn an_axiom_with_two_causes_is_counted_once_in_the_headline() {
    let ttl = format!(
        "{PREFIXES}
:A owl:equivalentClass [ a owl:Restriction ; owl:onProperty :r ; owl:maxCardinality 1 ] .
"
    );
    let v = report(&ttl);
    assert_eq!(v["axioms_classified"], 1, "{v}");
    assert_eq!(v["partially_inside_the_fragment"]["count"], 1, "{v}");
    assert_eq!(v["inside_the_fragment_but_a_rule_is_not_implemented"]["count"], 1, "{v}");
    let headline = &v["not_fully_seen_by_the_rule_table"];
    assert_eq!(headline["axioms"], 1, "{headline}");
    assert_eq!(headline["of_classified"], 1, "{headline}");
}
