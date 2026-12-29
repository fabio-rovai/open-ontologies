// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

use schemars::JsonSchema;
use serde::Deserialize;

// ─── MCP tool input structs ─────────────────────────────────────────────────

#[derive(Deserialize, JsonSchema)]
pub struct OntoValidateInput {
    /// Path to an ontology file (any format onto_load reads, OWL functional
    /// syntax included) OR inline Turtle or OWL functional-syntax content
    pub input: String,
    /// If true, treat input as inline content rather than a file path
    pub inline: Option<bool>,
}

#[derive(Deserialize, JsonSchema, Default)]
pub struct OntoDefectsInput {
    /// The most rows of any one kind to list. Default 50. `0` lists every row.
    /// The full count of a kind cut short is reported under `truncated`
    /// whatever the limit, so the limit hides the listing and never the scale.
    #[serde(default)]
    pub limit: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoConvertInput {
    /// Path to the source file: any format onto_load reads, OWL functional
    /// syntax included
    pub path: String,
    /// Target format: turtle, ntriples, rdfxml, nquads, trig, jsonld, or ofn
    /// (OWL 2 functional syntax, returned as JSON with what it could not export)
    pub to: String,
    /// Optional output file path (if omitted, returns content)
    pub output: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoLoadInput {
    /// Path to an ontology file: Turtle, N-Triples, RDF/XML, N-Quads, TriG,
    /// JSON-LD or OWL 2 functional syntax
    pub path: Option<String>,
    /// Inline Turtle content to load (alternative to path)
    pub turtle: Option<String>,
    /// Optional name for this ontology in the registry. Defaults to the file
    /// stem of `path`. When omitted for inline turtle, defaults to "default".
    pub name: Option<String>,
    /// When true, every subsequent read tool checks the source file's mtime
    /// and recompiles if it changed. Defaults to the server's cache setting.
    /// Has no effect for inline turtle.
    pub auto_refresh: Option<bool>,
    /// When true, ignore the on-disk compile cache and re-parse from source.
    pub force_recompile: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoUnloadInput {
    /// When true, also delete the on-disk compile cache file.
    pub delete_cache: Option<bool>,
    /// Optional ontology name. When omitted, operates on the currently active
    /// ontology. When provided, targets that named cache entry — if it is the
    /// active slot the in-memory store is cleared; otherwise only the on-disk
    /// cache is touched (and only when `delete_cache` is true).
    pub name: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoRecompileInput {
    /// Optional ontology name. When omitted, recompiles the active ontology.
    /// When provided, recompiles that cached entry from its recorded source
    /// path; if the entry is not active, the active in-memory store is left
    /// untouched.
    pub name: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoRepoListInput {
    /// Optional subdirectory to scan instead of every configured ontology
    /// repo. Must resolve under one of the configured `ontology_dirs`
    /// entries; arbitrary host paths are rejected (path-traversal guard).
    pub dir: Option<String>,
    /// Walk subdirectories recursively. Defaults to false (top-level only).
    pub recursive: Option<bool>,
    /// Optional filename glob filter (e.g. `*.ttl`, `foo*`). Matches the
    /// filename only, not the full path.
    pub glob: Option<String>,
    /// Maximum number of entries to return. Default 1000.
    pub limit: Option<usize>,
    /// Skip the first `offset` entries (for pagination). Default 0.
    pub offset: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoRepoLoadInput {
    /// Identifier of the ontology to load. Accepts:
    ///   - a bare name (e.g. `pizza`) matching a file stem under any
    ///     configured `ontology_dirs`,
    ///   - a relative path (e.g. `subdir/pizza.ttl`) resolved against the
    ///     configured directories,
    ///   - an absolute path inside one of the configured directories.
    ///
    /// Paths outside the configured `ontology_dirs` are rejected.
    pub name: String,
    /// Optional registry name override (defaults to the file stem).
    pub registry_name: Option<String>,
    /// When true, every subsequent read tool checks the source file's mtime
    /// and recompiles if it changed. Defaults to the server's cache setting.
    pub auto_refresh: Option<bool>,
    /// When true, ignore the on-disk compile cache and re-parse from source.
    pub force_recompile: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoCacheStatusInput {}

#[derive(Deserialize, JsonSchema)]
pub struct OntoCacheListInput {}

#[derive(Deserialize, JsonSchema)]
pub struct OntoCacheRemoveInput {
    /// Name of the cached ontology to remove.
    pub name: String,
    /// When true (default), also delete the on-disk N-Quads cache file.
    /// When false, only the metadata row is removed.
    pub delete_file: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoQueryInput {
    /// SPARQL query string
    pub query: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoSaveInput {
    /// Output file path
    pub path: String,
    /// Format: turtle, ntriples, rdfxml, nquads, trig, jsonld
    pub format: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoDiffInput {
    /// Path to the old/original ontology file
    pub old_path: String,
    /// Path to the new/modified ontology file
    pub new_path: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoLintInput {
    /// Path to RDF file to lint, OR inline Turtle content
    pub input: String,
    /// If true, treat input as inline content
    pub inline: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoPullInput {
    /// Remote URL or SPARQL endpoint to fetch ontology from
    pub url: String,
    /// If true, treat url as a SPARQL endpoint and run a CONSTRUCT query
    pub sparql: Option<bool>,
    /// Optional SPARQL CONSTRUCT query (required if sparql=true)
    pub query: Option<String>,
    /// HTTP Basic username for authenticated endpoints (Stardog, GraphDB)
    pub username: Option<String>,
    /// HTTP Basic password for authenticated endpoints
    pub password: Option<String>,
    /// Bearer token for token-secured endpoints (overrides username/password)
    pub token: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoPushInput {
    /// Remote SPARQL endpoint URL
    pub endpoint: String,
    /// Optional named graph IRI
    pub graph: Option<String>,
    /// HTTP Basic username for authenticated endpoints (Stardog, GraphDB)
    pub username: Option<String>,
    /// HTTP Basic password for authenticated endpoints
    pub password: Option<String>,
    /// Bearer token for token-secured endpoints (overrides username/password)
    pub token: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoImportInput {
    /// Resolve and load all owl:imports from the currently loaded ontology
    pub max_depth: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoVersionInput {
    /// Version label (e.g. "v1.0", "draft-2026-03-09")
    pub label: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoRollbackInput {
    /// Version label to restore
    pub label: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoIngestInput {
    /// Path to the data file (CSV, JSON, NDJSON, XML, YAML, XLSX, Parquet)
    pub path: String,
    /// Data format (auto-detected from extension if omitted): csv, json, ndjson, xml, yaml, xlsx, parquet
    pub format: Option<String>,
    /// Mapping config as JSON string or path to mapping JSON file
    pub mapping: Option<String>,
    /// If true, treat mapping as inline JSON (default: false = file path)
    pub inline_mapping: Option<bool>,
    /// Base IRI for generated instances (default: http://example.org/data/)
    pub base_iri: Option<String>,
    /// Emit PROV-O provenance: each generated subject gets
    /// prov:wasDerivedFrom the source file, with a prov:Entity for the file
    /// carrying its path and ingestion timestamp. Interoperates with
    /// platforms that expect PROV-O (Semantica, TrustGraph). Default false.
    pub provenance: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoMapInput {
    /// Path to sample data file to generate mapping for
    pub data_path: String,
    /// Data format (auto-detected if omitted)
    pub format: Option<String>,
    /// Optional path to save the generated mapping config
    pub save_path: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoShaclInput {
    /// Path to SHACL shapes file OR inline SHACL Turtle content
    pub shapes: String,
    /// If true, treat shapes as inline Turtle content
    pub inline: Option<bool>,
    /// Validate the snapshot that was TRUE at this instant. Read like
    /// `onto_temporal_snapshot`'s `valid_at`: `xsd:date`, `xsd:dateTime`,
    /// `xsd:gYearMonth` or `xsd:gYear`, no offset meaning UTC.
    pub valid_at: Option<String>,
    /// Validate the snapshot that was KNOWN at this instant, the recorded-time
    /// axis. Combines with `valid_at`; either may be given alone.
    pub as_of: Option<String>,
    /// Validate every version at once, over a store that has versions. A real
    /// question ("does ANY version violate this shape") and a different one
    /// from any snapshot's, so it is said out loud. Refused together with
    /// `valid_at` or `as_of`. On a store that uses no temporal vocabulary this
    /// changes nothing: every graph is read either way.
    pub all_versions: Option<bool>,
    /// Run the VERIFIED evaluator instead of the SPARQL one.
    ///
    /// `Shacl/` is a mechanised SHACL Core evaluator whose soundness is a
    /// machine-checked theorem, `Shacl.validate_spec`. Setting this runs
    /// `oo-shacl` over the same store and shapes and returns its verdict,
    /// which is covered by that theorem, together with the theorem's name and
    /// what it does not cover.
    ///
    /// It answers a DIFFERENT set of questions from the default path, not a
    /// larger one. This evaluator covers SHACL Core and REFUSES `sh:sparql`
    /// and user-defined constraint components outright rather than skipping
    /// them, so where the default path would list a `skipped_constraints`
    /// entry this one returns `conforms: null` with a reason. That refusal is
    /// the point: "everything conforms" and "I did not check everything" are
    /// different answers and this path will not collapse them.
    ///
    /// Needs `oo-shacl` on disk: `cd lean && lake build`, or set `OO_SHACL`.
    /// Temporal scoping is not applied on this path and a scope argument
    /// alongside it is refused rather than silently ignored.
    pub verified: Option<bool>,
    /// `"json"` (the default), `"turtle"` or `"ntriples"`. The RDF forms are a
    /// W3C `sh:ValidationReport` graph carrying `sh:conforms` and, per result,
    /// `sh:focusNode`, `sh:resultPath`, `sh:value`, `sh:sourceShape`,
    /// `sh:sourceConstraintComponent`, `sh:resultSeverity` and
    /// `sh:resultMessage`, so the report can be loaded into a store or
    /// compared with pyshacl's or Jena's. An undetermined run (`conforms:
    /// null`) is written `sh:conforms false` plus
    /// `<https://open-ontologies.org/shacl#undetermined> true` and its reason,
    /// never `sh:conforms true`. Refused with `verified: true`, whose report
    /// is a different structure.
    pub report_format: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoShaclCheckInput {
    /// Path to SHACL shapes file OR inline SHACL Turtle content to dry-run-validate
    /// against the currently loaded ontology. Checks that the shapes parse and that
    /// every IRI they reference (`sh:targetClass`, `sh:path`, `sh:class`) actually
    /// exists in the ontology, plus a lightweight XSD-prefix check on `sh:datatype`.
    /// Does NOT apply or run the shapes — that's `onto_shacl`.
    pub shapes: String,
    /// If true, treat shapes as inline Turtle content (default false = file path).
    pub inline: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoVocabCheckInput {
    /// Path to a Turtle DATA file OR inline Turtle content to check against the
    /// currently loaded ontology. Every predicate and every `rdf:type` class used
    /// in the data, whose namespace belongs to the ontology, must be DECLARED in
    /// the ontology — otherwise it is reported as a hallucinated/undeclared term.
    pub data: String,
    /// If true, treat `data` as inline Turtle content (default false = file path).
    pub inline: Option<bool>,
    /// Optional extra namespaces to police, beyond the ontology's own namespaces
    /// (e.g. an imported vocabulary you also want closed-world-checked).
    pub namespaces: Option<Vec<String>>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoRulesImportInput {
    /// Source rule syntax: `swrl` for SWRL rules encoded in RDF, `rif` (or
    /// `rif-core`) for RIF Core in its normative XML syntax. The presentation
    /// syntax is not read.
    pub from: String,
    /// Document to read. Required for `rif`. Optional for `swrl`: without it
    /// the LOADED graph is read; with it the file is parsed into a store of its
    /// own, so importing rules never changes what is loaded.
    pub file: Option<String>,
    /// Where to write the `rules.tsv`. Without it nothing is written and the
    /// table is returned under `rules_tsv`.
    pub out: Option<String>,
    /// Import the rules that CAN be represented even though others cannot.
    /// Default false, and deliberately: a table that quietly lost a rule still
    /// reaches a fixpoint and still produces a certificate that checks green,
    /// which is a sound proof about a rule set nobody wrote. Set true and the
    /// import succeeds, `certifies_a_weaker_rule_set` is true, and every rule
    /// that went is named with the construct that stopped it.
    pub allow_partial: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoReasonInput {
    /// Opt in to durable evidence and derivation capture. Default false. Every
    /// rule instance is recorded, except that a property chain and a key are
    /// recorded in product form: one record per link reached from a start and
    /// one per shared key value, not one per path or per choice of shared values.
    pub track_derivations: Option<bool>,
    /// Reasoning profile: rdfs (default), owl-rl, owl-rl-ext, owl-dl, or
    /// owl-dl-sabrina to have the external SABRINA reasoner answer instead of
    /// the built-in tableau
    pub profile: Option<String>,
    /// If true (default), add inferred triples to the store. If false, dry-run only.
    pub materialize: Option<bool>,
    /// If true, materialise into the inference graph
    /// `https://open-ontologies.org/graph/inferred` instead of merging into the
    /// default graph, so an inference can never be mistaken for an assertion and
    /// `onto_save` to a triple format cannot publish one. Default false, which
    /// keeps the historical behaviour. Not available for the `owl-dl` profile.
    pub inference_graph: Option<bool>,
    /// Directory to write a derivation certificate to (`asserted.tsv` and
    /// `derivations.tsv`). The Lean checker in `lean/` verifies it against a
    /// machine-checked soundness theorem, so a run whose certificate checks
    /// contains only entailed triples whatever this engine did. Not available
    /// for `owl-dl`.
    pub certificate_dir: Option<String>,
    /// Path to a SUPPLIED Horn rule table in the `rules.tsv` format the Lean
    /// checker reads (`name TAB bodyLength TAB (s TAB p TAB o)* TAB hs TAB hp
    /// TAB ho`, a field beginning with `?` being a variable). When given, the
    /// run evaluates THAT table to a fixpoint instead of a built-in profile,
    /// and writes `rules.tsv`, `asserted.tsv` and `horn.tsv` to
    /// `certificate_dir`, which is then required.
    ///
    /// Nothing is materialised, and the response states no verdict. A rule the
    /// user supplied is an assumption nobody has checked, so what a checked
    /// certificate establishes is truth in every model of the asserted graph
    /// that ALSO satisfies those rules. `lake exe oo-horn check` is what
    /// pronounces on that, and it distinguishes the built-in table from any
    /// other. See docs/decisions/0003.
    pub rules_file: Option<String>,
    /// Reason over the snapshot that was TRUE at this instant. Read like
    /// `onto_temporal_snapshot`'s `valid_at`: `xsd:date`, `xsd:dateTime`,
    /// `xsd:gYearMonth` or `xsd:gYear`, no offset meaning UTC.
    ///
    /// No run over a versioned store materialises, and it refuses rather than
    /// dropping the flag, because there is no graph in such a store that a
    /// conclusion can be written to without becoming an axiom of every
    /// snapshot. Pass `materialize: false`.
    pub valid_at: Option<String>,
    /// Reason over the snapshot that was KNOWN at this instant, the
    /// recorded-time axis. Combines with `valid_at`; either may be given alone.
    pub as_of: Option<String>,
    /// Reason over every version at once, over a store that has versions.
    /// Refused together with `valid_at` or `as_of`. On a store that uses no
    /// temporal vocabulary this changes nothing.
    pub all_versions: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoJustifyInput {
    /// The conclusion to explain, as ONE N-Triples triple: `<s> <p> <o>`, with
    /// full IRIs in angle brackets and literals in quotes. Prefixed names are
    /// not read. A blank node may be written `_:label` and comes back the same
    /// way. Give this or `inconsistency`, never both.
    pub triple: Option<String>,
    /// Explain the CLASH instead of a triple: which asserted triples are
    /// responsible for the contradiction this engine found. The more valuable
    /// question, because an inconsistent ontology entails everything and the
    /// only useful answer is which axioms to remove.
    pub inconsistency: Option<bool>,
    /// A support set someone else produced, to be CHECKED rather than
    /// searched for. Each entry is one N-Triples triple. The answer is one of
    /// `minimal_justification`, `not_a_justification_not_minimal` (with the
    /// removable triples named) or `not_a_justification_target_not_reached`.
    pub candidate: Option<Vec<String>>,
    /// `rdfs`, `owl-rl` (the default here, because a clash needs the OWL
    /// rules), `owl-rl-ext` or `owl-dl`. Under `owl-dl` the oracle is the
    /// tableau and the target must be one of four shapes: `<A>
    /// rdfs:subClassOf owl:Nothing`, `<A> rdfs:subClassOf <B>` between named
    /// classes, `<x> rdf:type <A>`, or `inconsistency: true`. It must match
    /// the profile whose conclusion you are asking about.
    pub profile: Option<String>,
    /// Stop after this many justifications. Default 16. A run that stops here
    /// sets `truncated` and names the bound.
    pub max_justifications: Option<usize>,
    /// Stop after this many fixpoint re-runs. Default 400. Every node of the
    /// hitting-set tree and every minimality check is one re-run, so this is
    /// the real cost control.
    pub max_oracle_calls: Option<usize>,
    /// `owl-dl` only: stop the search after this many seconds. Default 60;
    /// 0 removes the bound. Each tableau run also has its own phase budget.
    pub max_seconds: Option<u64>,
    /// `owl-dl` only: cut each axiom into the finer axioms that together say
    /// exactly what it said (one subclass axiom per conjunct of an
    /// intersection, two per equivalence, one disjointness per pair, two
    /// subproperty axioms per property equivalence) and search over the
    /// pieces. Each piece names the axiom it came from.
    pub laconic: Option<bool>,
    /// Write one derivation certificate per justification, over exactly that
    /// justification's triples, so `lake exe oo-cert` can verify SUFFICIENCY
    /// under `OOCert.certificate_sound`. Minimality is not covered by any
    /// theorem and is verified by re-running the engine instead.
    pub certificate_dir: Option<String>,
}

#[derive(Deserialize, JsonSchema, Default)]
pub struct OntoRepairInput {
    /// The annotation property that carries an axiom's weight, read from its
    /// reification: `[] a owl:Axiom ; owl:annotatedSource S ;
    /// owl:annotatedProperty P ; owl:annotatedTarget O ; <this> "0.62"`. A
    /// full IRI, with or without angle brackets. Omitted, every axiom gets
    /// `default_weight`.
    pub weight_property: Option<String>,
    /// The weight of an axiom with no weight annotation. Default 1. Under
    /// `probability`, 1 makes unannotated axioms hard.
    pub default_weight: Option<f64>,
    /// `cost` (default): a weight is what dropping the axiom costs, and the
    /// sum over the dropped axioms is minimised. `probability`: a weight is
    /// the probability the axiom is right, and the sum over the dropped axioms
    /// of ln(p / (1 - p)) is minimised, which is the most probable coherent
    /// subset under independence. p = 1 is never dropped; p <= 0.5 is dropped
    /// at no cost when it is in a conflict.
    pub weights: Option<String>,
    /// Write the optimality certificate here: a CNF saying no cheaper set of
    /// soft axioms hits every collected conflict, refuted by picosat and
    /// checked by `oo-lrat` (`Lrat.unsat_of_check`). Without picosat or
    /// `oo-lrat` the status is `undetermined`, never `refuted`.
    pub certificate_dir: Option<String>,
    /// Branch-and-bound nodes one hitting-set computation may expand.
    /// Default 100000. When it fires on the last round the answer says
    /// `optimal: false` and names it.
    pub max_nodes: Option<usize>,
    /// Rounds of the implicit hitting set loop. Default 500. When it fires the
    /// repair is completed greedily and `optimal` is false.
    pub max_rounds: Option<usize>,
    /// Write the repaired graph here as Turtle. The store is NOT changed.
    pub out: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
pub struct ProvenanceWeight {
    /// One N-Triples triple that must be ASSERTED in the store.
    pub triple: String,
    /// Its weight. Non-negative for `tropical`; in [0, 1] when `trust` is
    /// asked for, because max-min's multiplicative identity is 1.
    pub weight: f64,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoProvenanceInput {
    /// Export the durable support ledger and an existing-format oo-cert proof
    /// forest here. Hashes bind bytes; only oo-cert checks semantic soundness.
    pub certificate_dir: Option<String>,
    /// The triple to annotate, as ONE N-Triples triple. Omit to get the shape
    /// of the derivation DAG with nothing annotated.
    pub triple: Option<String>,
    /// `rdfs`, `owl-rl` (default) or `owl-rl-ext`. `owl-dl` is refused.
    pub profile: Option<String>,
    /// Which semirings to evaluate. Any of `boolean`, `why`, `lineage`,
    /// `counting`, `tropical` (min-plus), `trust` (max-min). All of them by
    /// default.
    pub semirings: Option<Vec<String>>,
    /// Maximum rounds of the annotated fixpoint, which is a bound on
    /// derivation DEPTH: round k covers proof trees of height at most k.
    /// Default 32. Only `counting` can fail to converge before it.
    pub depth_bound: Option<usize>,
    /// Maximum monomials kept per fact in the `why` semiring. Default 64. When
    /// the cap bites, the SMALLEST monomials are kept and `truncated` is set.
    pub max_monomials: Option<usize>,
    /// Per-triple weights for `tropical` and `trust`. Absent means 1.0.
    pub weights: Option<Vec<ProvenanceWeight>>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoFolExportInput {
    /// Directory to write the export to. `ontology.p` (TPTP), `ontology.clif`
    /// or `ontology.cgif` lands here, plus one problem per goal under
    /// `goals/`.
    pub out_dir: String,
    /// `tptp` (FOF, what E and Vampire read), `clif` (ISO/IEC 24707 Common
    /// Logic Interchange Format), `cgif` (ISO/IEC 24707 Conceptual Graph
    /// Interchange Format, the SECOND Common Logic dialect, emitted as CORE
    /// CGIF in a compact sub-dialect and taking no flags of its own),
    /// `smtlib` or `ladr`. Default `tptp`. All five are renderings of ONE
    /// translation, and the two Common Logic ones are restricted to the
    /// first-order-equivalent fragment of it.
    pub format: Option<String>,
    /// A TSV of triples to ask as conjectures, one problem file per line. The
    /// `derivations.tsv` written by `onto_reason` with `certificate_dir` is
    /// the intended input; set `goals_skip_columns` to 1 for it, because its
    /// first column is the rule name.
    pub goals_file: Option<String>,
    /// Number of leading tab-separated columns to skip on each goals line
    /// before the subject. Default 0.
    pub goals_skip_columns: Option<usize>,
    /// Which CLIF spelling to emit, when `format` is `clif`. `iso` (default)
    /// writes `cl:text` / `cl:comment`, ISO/IEC 24707's own reserved tokens
    /// and what ISO publishes the BFO axiomatisation in with ISO/IEC 21838-2.
    /// `colore` writes `cl-text` / `cl-comment`, which is what the COLORE
    /// repository uses and what the Macleod toolchain's shipped lexer accepts;
    /// Macleod cannot read the ISO spelling. Ignored for `tptp`.
    pub clif_dialect: Option<String>,
    /// Where a formula's label goes, when `format` is `clif`. `standalone`
    /// (default) writes `(cl:comment '...')` as its own phrase and the
    /// sentence bare; `wrapped` writes `(cl:comment '...' SENTENCE)`, the
    /// shape ISO/IEC 21838-2's BFO files use. Wrapped is correct CLIF and,
    /// measured, unreadable: py-typedlogic discards the form and returns an
    /// EMPTY theory, and Macleod has no production for it, so both parsers
    /// lose the entire content of such a file, BFO's own included. Ignored
    /// for `tptp`.
    pub clif_comments: Option<String>,
    /// Carrier size, when `format` is `smtlib`. Omit for the UNBOUNDED
    /// encoding (`declare-sort U 0`), where a solver's `unsat` really is
    /// unsatisfiability and a `sat` carries no size bound. Set to `k` for the
    /// FINITE encoding (`U` as an enumeration datatype of exactly k elements),
    /// where a `sat` comes with a structure `oo-folmodel` can check and an
    /// `unsat` establishes ONLY that no model of size k exists, which is not
    /// unsatisfiability. Ignored for every other format; 0 is refused.
    pub smt_domain: Option<u32>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoFolModelInput {
    /// Working directory. Every intermediate file lands here: the problem in
    /// the checker's format, the problem in the solver's, the solver's raw
    /// output, the model in the checker's format, and the checker's own JSON.
    pub out_dir: String,
    /// `z3` (default; SMT-LIB, and the only finder that can be asked the
    /// UNBOUNDED question, hence the only route to `unsatisfiable_oracle`) or
    /// `mace4` (LADR, a dedicated finite model finder whose minimum carrier
    /// is 2, measured: `mace4 -n 1` is a fatal error).
    pub solver: Option<String>,
    /// Largest carrier the ladder tries. Default 16.
    pub max_domain: Option<u32>,
    /// Seconds per solver invocation. Default 30.
    pub timeout_secs: Option<u32>,
    /// After a bounded ladder finds nothing, ask the UNBOUNDED question too.
    /// Default true, and Z3 only. This is the ONLY route to
    /// `unsatisfiable_oracle`.
    pub unbounded_probe: Option<bool>,
    /// A TSV of triples to ask as conjectures, one run per line; the shape
    /// `onto_reason` writes with `certificate_dir`.
    pub goals_file: Option<String>,
    /// Leading tab-separated columns to skip before the subject. Default 0.
    pub goals_skip_columns: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoFolProveInput {
    /// Working directory. The problem, the prover's raw output and the report
    /// land here, so a run is reproducible by hand from what it leaves behind.
    /// Not needed when `problem` and `proof` are both given.
    pub out_dir: Option<String>,
    /// `vampire` (default) or `eprover`. Both are run WITH their
    /// proof-printing option; a run without one returns a word and no
    /// derivation, which is the state this tool exists to leave behind.
    pub prover: Option<String>,
    /// Seconds per prover invocation. Default 30.
    pub timeout_secs: Option<u32>,
    /// A TSV of triples to ask as conjectures, one run per line; the shape
    /// `onto_reason` writes with `certificate_dir`.
    pub goals_file: Option<String>,
    /// Leading tab-separated columns to skip before the subject. Default 0.
    pub goals_skip_columns: Option<usize>,
    /// CHECK-ONLY: a TPTP problem file. With `proof`, no prover is run and no
    /// store is read; the recorded pair is checked as it stands.
    pub problem: Option<String>,
    /// CHECK-ONLY: a file holding a prover's output for `problem`.
    pub proof: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoDlExplainInput {
    /// IRI of the class to explain unsatisfiability for
    pub class_iri: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoDlCheckInput {
    /// IRI of the sub-class (the more specific class)
    pub sub_class: String,
    /// IRI of the super-class (the more general class)
    pub super_class: String,
}

#[derive(Deserialize, JsonSchema, Default)]
pub struct OntoDlDiagnoseInput {
    /// Per unsatisfiable class: stop after this many justifications.
    /// Default 8.
    pub max_justifications: Option<usize>,
    /// Per unsatisfiable class: stop after this many tableau runs. Default 400.
    pub max_oracle_calls: Option<usize>,
    /// Per unsatisfiable class: stop its search after this many seconds.
    /// Default 60; 0 removes the bound.
    pub max_seconds_per_class: Option<u64>,
    /// The whole run, in seconds. Default 120; 0 removes the bound. A class
    /// not reached in time is listed under `not_searched`.
    pub max_seconds: Option<u64>,
    /// Search over the laconic split of each axiom, as `onto_justify` does
    /// with `laconic: true`.
    pub laconic: Option<bool>,
}

#[derive(Deserialize, JsonSchema, Default)]
pub struct OntoDlReportInput {
    /// Where to write the HTML file. An existing file there is replaced.
    pub path: String,
    /// What the page names as its source, such as the file name. Default
    /// `loaded store`.
    pub title: Option<String>,
    /// Per unsatisfiable class: stop after this many justifications.
    /// Default 8.
    pub max_justifications: Option<usize>,
    /// Per unsatisfiable class: stop after this many tableau runs. Default 400.
    pub max_oracle_calls: Option<usize>,
    /// Per unsatisfiable class: stop its search after this many seconds.
    /// Default 60; 0 removes the bound.
    pub max_seconds_per_class: Option<u64>,
    /// The whole run, in seconds. Default 120; 0 removes the bound.
    pub max_seconds: Option<u64>,
    /// Search over the laconic split of each axiom.
    pub laconic: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoExtendInput {
    /// Path to the data file
    pub data_path: String,
    /// Data format (auto-detected if omitted)
    pub format: Option<String>,
    /// Mapping config (inline JSON or file path)
    pub mapping: Option<String>,
    /// If true, treat mapping as inline JSON
    pub inline_mapping: Option<bool>,
    /// Base IRI for generated instances
    pub base_iri: Option<String>,
    /// Path to SHACL shapes file or inline Turtle
    pub shapes: Option<String>,
    /// If true, treat shapes as inline Turtle
    pub inline_shapes: Option<bool>,
    /// Reasoning profile (rdfs, owl-rl). Omit to skip reasoning.
    pub reason_profile: Option<String>,
    /// If true (default), stop pipeline on SHACL violations
    pub stop_on_violations: Option<bool>,
}

// ─── v2 input structs ───────────────────────────────────────────────────────

#[derive(Deserialize, JsonSchema)]
pub struct OntoPlanInput {
    /// New ontology as inline Turtle content
    pub new_turtle: String,
    /// Also answer whether the change alters any consequence over the names the
    /// store ALREADY uses, under the rule table in `conservativity_profile`.
    ///
    /// DEFAULT TRUE since #196. Pass `false` to skip it, and the plan then says
    /// it did not look rather than staying silent.
    ///
    /// This asks what the change MEANS; `check_logic` asks what it breaks.
    /// Everything else is shape, and shape cannot see the change that matters most: adding one
    /// `rdfs:domain` triple adds no class, removes nothing, has a blast radius
    /// of zero and scores `low`, while retyping every existing individual of
    /// that property.
    ///
    /// It reasons both graphs to a fixpoint, which is the reason it was opt-in.
    /// Measured: 900 individuals in 0.14s, 9,000 in 0.68s, 45,000 in 3.99s,
    /// roughly linear at about 11 microseconds an individual. A plan is a
    /// deliberate pre-production act rather than an interactive query, so that
    /// is worth paying by default; opt out on a store big enough that it hurts.
    #[serde(default)]
    pub check_conservativity: Option<bool>,
    /// Rule table for the conservativity check: `rdfs`, `owl-rl` (default) or
    /// `owl-rl-ext`. `owl-dl` is refused, because the tableaux path emits no
    /// rule trace and every row would be unchecked.
    #[serde(default)]
    pub conservativity_profile: Option<String>,
    /// Where the conservativity check's two certificates land, so the run is
    /// reproducible by hand. Defaults to a temporary directory.
    #[serde(default)]
    pub conservativity_out_dir: Option<String>,
    /// Also ask whether the change BREAKS something (#336): a TBox self-defect
    /// the store did not have (the eight kinds of `onto_defects`, such as a
    /// class made disjoint with its own ancestor), or a proposed graph the
    /// owl-dl tableaux proves inconsistent where the store was not. Either one
    /// makes `risk_score` `high`.
    ///
    /// DEFAULT TRUE. Pass `false` to skip it; the `logic` block then says
    /// `checked_by: "not_checked"` with every verdict `null`. The consistency
    /// half runs under the `[reasoner]` budget, and a run that exhausts it
    /// reports `abox_consistent: null` with the reason, never `true`.
    #[serde(default)]
    pub check_logic: Option<bool>,
}

/// Input for `onto_module_extract` — a locality module, not a slice.
#[derive(Deserialize, JsonSchema)]
pub struct OntoModuleExtractInput {
    /// The IRIs the module must cover. Not optional and not defaulted: the
    /// module over the empty signature is a real answer and never the wanted
    /// one.
    pub signature: Vec<String>,
    /// `star` (the iterated ⊥⊤*, default and smallest), `bottom` or `top`.
    #[serde(default)]
    pub locality: Option<String>,
    /// Re-attach `rdfs:label` / `rdfs:comment` for the terms the module keeps.
    /// They are not part of the logical module and are counted separately.
    #[serde(default)]
    pub include_annotations: Option<bool>,
    /// Reason the whole ontology and the module to a fixpoint and report every
    /// conclusion over the signature the module does not reach, which must be
    /// none. Writes both certificates here. Omit to skip the verification and
    /// say so.
    #[serde(default)]
    pub verify_out_dir: Option<String>,
    /// Rule table for the verification: `rdfs`, `owl-rl` or `owl-rl-ext`
    /// (default).
    #[serde(default)]
    pub verify_profile: Option<String>,
    /// How many of the conclusions the module does not reach are examined for
    /// signature membership. Default 200,000. A verification computed from a
    /// prefix of the difference is a SAMPLE, and `not_examined` says when the
    /// bound bit, so a clean result over a truncated scan cannot read as a
    /// clean result.
    #[serde(default)]
    pub verify_scan_rows: Option<usize>,
    #[serde(default)]
    pub max_rows: Option<usize>,
}

/// Input for `onto_conservative_check` — does adding these axioms change what
/// the ontology already said?
#[derive(Deserialize, JsonSchema)]
pub struct OntoConservativeCheckInput {
    /// The proposed axioms, as Turtle.
    pub extension_ttl: String,
    /// Directory for both certificates and the report.
    pub out_dir: String,
    /// `delta` (default) reads `extension_ttl` as the axioms being ADDED.
    /// `replacement` reads it as the whole proposed graph, the way `onto_plan`
    /// receives it, and then reports any asserted triple of the base it drops.
    /// This is not guessed: a delta that restates one base triple and a
    /// replacement that dropped everything else look identical.
    #[serde(default)]
    pub mode: Option<String>,
    /// `rdfs`, `owl-rl` (default) or `owl-rl-ext`. `owl-dl` is refused.
    #[serde(default)]
    pub profile: Option<String>,
    /// How many new consequences are examined for signature membership. The
    /// verdict is `undecided_scan_truncated` when there are more, because a
    /// verdict computed from a prefix of the difference is not a verdict.
    #[serde(default)]
    pub scan_rows: Option<usize>,
    #[serde(default)]
    pub max_rows: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoApplyInput {
    /// Apply mode: "safe" (default), "force" (ignores monitor), "migrate" (adds bridges)
    pub mode: Option<String>,
    /// Plan to apply, as returned by `onto_plan`. Defaults to the most recent plan.
    pub plan_id: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoLockInput {
    /// IRIs to lock (prevent removal, and changes to the statements each is the subject of)
    pub iris: Vec<String>,
    /// Reason for locking
    pub reason: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoDriftInput {
    /// First version as inline Turtle
    pub version_a: String,
    /// Second version as inline Turtle
    pub version_b: String,
    /// Output format. One of: "json" (default, existing schema with added/removed/likely_renames),
    /// "kgcl" (KGCL Controlled Natural Language, one change per line),
    /// "kgcl_json" (KGCL changes as structured JSON-LD).
    #[serde(default)]
    pub format: Option<String>,
    /// Confidence threshold above which a likely_rename is emitted as a KGCL
    /// obsoletion-with-replacement instead of a plain add+remove pair. Default 0.7.
    /// Only consulted when `format` is "kgcl" or "kgcl_json".
    #[serde(default)]
    pub rename_threshold: Option<f64>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoEnforceInput {
    /// Rule pack to enforce: "generic", "boro", "value_partition", or custom pack name
    pub rule_pack: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoMonitorInput {
    /// Inline JSON array of watchers to add, or omit to just run existing watchers
    pub watchers: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoCrosswalkInput {
    /// Clinical code to look up (e.g. "I10")
    pub code: String,
    /// Source system (e.g. "ICD10", "SNOMED", "MeSH")
    pub source_system: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoEnrichInput {
    /// IRI of the ontology class to enrich
    pub class_iri: String,
    /// Clinical code to map to
    pub code: String,
    /// Code system (e.g. "ICD10")
    pub system: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoLineageInput {
    /// Session ID to query (omit for current session)
    pub session_id: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoImportSchemaInput {
    /// Database connection string. Supported:
    ///   - `postgres://user:pass@host/db` (requires `postgres` feature)
    ///   - `duckdb:///path/to/file.duckdb` or bare `/path/to/file.duckdb` (requires `duckdb` feature)
    ///   - `:memory:` for an in-memory DuckDB database (requires `duckdb` feature)
    pub connection: String,
    /// Base IRI for generated classes (default: http://example.org/db/)
    pub base_iri: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoSqlIngestInput {
    /// Database connection string. Same forms as `onto_import_schema`:
    /// `postgres://…`, `duckdb:///path/to.duckdb`, `:memory:`, or a bare
    /// `*.duckdb` file path.
    pub connection: String,
    /// SQL SELECT statement to run. Returned rows are converted to RDF using
    /// the supplied mapping (or an auto-generated one).
    pub sql: String,
    /// Mapping config as JSON string or path to a mapping JSON file.
    /// Same shape as `onto_ingest`. Optional — if omitted, an auto-mapping
    /// is generated from the column names.
    pub mapping: Option<String>,
    /// If true, treat `mapping` as inline JSON (default: false = file path).
    pub inline_mapping: Option<bool>,
    /// Base IRI for generated instances (default: http://example.org/data/)
    pub base_iri: Option<String>,
    /// CDC sync key — when set together with `watermark_column`, the server
    /// records max(watermark_column) from this result set under this key,
    /// so the next call can fetch via `onto_sql_sync_state` and filter only
    /// new rows. Caller is responsible for writing the WHERE clause; the
    /// server only stores state.
    #[serde(default)]
    pub sync_key: Option<String>,
    /// CDC watermark column name — column to track the max value of for the
    /// next sync. Typical values: `updated_at`, `modified_at`, `id` for
    /// monotonic IDs (string-sorted, so zero-pad integers).
    #[serde(default)]
    pub watermark_column: Option<String>,
}

/// Input for `onto_sql_sync_state`.
#[derive(Deserialize, JsonSchema)]
pub struct OntoSqlSyncStateInput {
    pub sync_key: String,
}

/// Input for `onto_sql_sync_reset`.
#[derive(Deserialize, JsonSchema)]
pub struct OntoSqlSyncResetInput {
    pub sync_key: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoAlignInput {
    /// Source ontology: inline Turtle content or file path
    pub source: String,
    /// Target ontology: inline Turtle content or file path. If omitted, aligns against loaded store
    pub target: Option<String>,
    /// Minimum confidence threshold for auto-apply (default 0.95, or 0.85 under
    /// `scoring: "legacy"`). Back-compat alias for `high_threshold` — if both are
    /// set, `high_threshold` wins.
    pub min_confidence: Option<f64>,
    /// Confidence threshold above which a candidate is auto-applied (default 0.95, or
    /// 0.85 under `scoring: "legacy"`, the same strictness on each scale; or
    /// `min_confidence` if provided for back-compat). Candidates above this land in
    /// `auto_applied`.
    pub high_threshold: Option<f64>,
    /// Confidence threshold below which a candidate is dropped entirely (default 0.4).
    /// Candidates in [low_threshold, high_threshold] are surfaced in `borderline` with
    /// enriched context (parents, siblings, labels) so the calling LLM can judge them
    /// and record verdicts via `onto_align_feedback`.
    pub low_threshold: Option<f64>,
    /// If true, return candidates only without inserting triples (default false)
    pub dry_run: Option<bool>,
    /// Fusion strategy for combining the per-signal scores into a confidence score.
    /// One of "weighted_sum" (default — learned weights over the 7 signals, cold-start
    /// equal-weighted) or "rrf" (Reciprocal Rank Fusion at k=60, validated by Agent-OM
    /// at VLDB 2025). RRF doesn't need learned weights so it's a sensible cold-start
    /// choice; the weighted_sum self-calibrates from `onto_align_feedback` over time.
    #[serde(default)]
    pub fusion: Option<String>,
    /// How the weighted sum becomes a confidence. "informative" (default): the
    /// weighted mean over the signals BOTH sides carry data for, each candidate
    /// naming them in `informative_signals`. "legacy": the fusion the published
    /// OAEI figures were measured with (label x 0.85 when no structural signal
    /// fires, otherwise the weighted sum over all signals).
    #[serde(default)]
    pub scoring: Option<String>,
    /// "one-to-one" (default) keeps one row per source and per target.
    /// "many-to-one" lets several source terms map to the same target, which
    /// is right when the source is finer than the target.
    #[serde(default)]
    pub cardinality: Option<String>,
    /// Hold back for review each row that, with the other rows to be written,
    /// makes an entity of either ontology fall under two classes declared
    /// disjoint (default true). A held row names the conflict in
    /// `coherence_conflict`.
    #[serde(default)]
    pub coherence_repair: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoAlignFeedbackInput {
    /// Source class IRI from the alignment candidate
    pub source_iri: String,
    /// Target class IRI from the alignment candidate
    pub target_iri: String,
    /// Whether the alignment candidate was correct
    pub accepted: bool,
    /// Signal values from the alignment candidate (copied from the "signals" field in align output)
    pub signals: Option<std::collections::HashMap<String, f64>>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoLintFeedbackInput {
    /// The lint rule ID (e.g. "missing_label", "missing_comment", "missing_domain", "missing_range")
    pub rule_id: String,
    /// The entity IRI that triggered the lint issue
    pub entity: String,
    /// true = this is a real issue, false = dismiss/ignore
    pub accepted: bool,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoEnforceFeedbackInput {
    /// The enforce rule ID (e.g. "orphan_class", "missing_domain", "missing_range", "missing_label", or custom rule ID)
    pub rule_id: String,
    /// The entity IRI that triggered the violation
    pub entity: String,
    /// true = this is a real violation, false = dismiss/override
    pub accepted: bool,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoEmbedInput {
    /// Structural embedding dimension. Default: 32
    pub struct_dim: Option<usize>,
    /// Structural training epochs. Default: 100
    pub struct_epochs: Option<usize>,
    /// Optional map from class IRI to a free-text description used for text-embedding
    /// in place of the class's rdfs:label. When set, classes present in the map are
    /// embedded from their description (richer semantic context); classes absent from
    /// the map fall back to the existing label-based embedding. This is the
    /// MCP-native form of the GenOM pattern (Mensa et al. 2025, accepted World Wide
    /// Web Journal): instead of the server calling an LLM to author descriptions, the
    /// connected orchestrator (Claude) authors them in-conversation and passes them
    /// in this map. Net new dependencies: zero.
    pub descriptions: Option<std::collections::HashMap<String, String>>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoHnswBuildInput {
    /// HNSW `ef_construction` — size of the dynamic candidate list during
    /// graph construction. Higher values yield better recall at the cost of
    /// slower build. instant-distance's default (100) is a sensible starting
    /// point; tune upward (e.g. 200-400) for high-recall workloads.
    pub ef_construction: Option<usize>,
    /// HNSW `ef_search` — size of the dynamic candidate list during query.
    /// Higher values yield better recall per query at the cost of slower
    /// search. instant-distance's default works for most ontologies; raise
    /// (e.g. 100-200) when search recall matters more than latency.
    pub ef_search: Option<usize>,
    /// When true (default), persist the built index to SQLite so subsequent
    /// process restarts can skip the rebuild via `VecStore::load_cosine_index`.
    /// Set false for ephemeral one-shot builds.
    #[serde(default)]
    pub persist: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoSearchInput {
    /// Natural language query
    pub query: String,
    /// Number of results. Default: 10
    pub top_k: Option<usize>,
    /// Search mode: "text", "structure", or "product". Default: "product"
    pub mode: Option<String>,
    /// Weight for text vs structure in product mode (0.0-1.0). Default: 0.5
    pub alpha: Option<f32>,
    /// When true (text mode only), route the search through the HNSW cosine
    /// index instead of the brute-force linear scan. Recommended for ontologies
    /// with more than a few hundred classes. Default: false.
    pub use_hnsw: Option<bool>,
    /// Optional HNSW `ef_search` override. When provided AND `use_hnsw` is true,
    /// the index is rebuilt with this `ef_search` before searching.
    /// **Caveat:** `instant-distance` bakes `ef_search` into the HNSW index at
    /// build time and does not support per-query overrides, so changing this
    /// value triggers a rebuild. Prefer setting `ef_search` once via
    /// `onto_hnsw_build` if you query frequently with the same value.
    pub ef_search: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoSimilarityInput {
    /// First IRI
    pub iri_a: String,
    /// Second IRI
    pub iri_b: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoMarketplaceInput {
    /// Action: "list" to browse the curated and community ontologies, "search" to search ohi releases, "install" to fetch and load one
    pub action: String,
    /// Ontology ID to install (e.g. "prov-o", "schema-org", "foaf"), or an ohi reference from "search" (e.g. "w3c/prov-o@2013", or "w3c/prov-o" for the latest release). Required for "install".
    pub id: Option<String>,
    /// Filter list by domain (e.g. "foundational", "metadata", "iot", "geospatial"). For "search", an ohi domain id (e.g. "health-and-medicine")
    pub domain: Option<String>,
    /// Include community packs from the open registry (default true). Set false to leave them out. This does not turn ohi off: "search" and ohi references still contact api.ohi.dev unless ohi=false.
    pub community: Option<bool>,
    /// Words to search ohi for. Used by "search"; empty browses.
    pub query: Option<String>,
    /// Use the ohi catalogue at api.ohi.dev (default true). Set false to refuse "search" and ohi references without a network call.
    pub ohi: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoPluginCallInput {
    /// Plugin name (as reported by onto_plugin_list)
    pub plugin: String,
    /// Tool name within the plugin (as reported by onto_plugin_list)
    pub tool: String,
    /// JSON input passed to the plugin tool
    pub input: Option<serde_json::Value>,
    /// Optional SPARQL SELECT run against the loaded store first; its result bindings are injected into the plugin's input as "bindings". This is the only way a plugin sees graph data — plugins have no direct store access.
    pub sparql: Option<String>,
}

// ─── Prompt input structs ───────────────────────────────────────────────────

#[derive(Deserialize, JsonSchema)]
pub struct BuildOntologyInput {
    /// Description of the domain to model (e.g. "A pizza ontology with toppings, bases, and named pizzas")
    pub domain: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct ValidateOntologyInput {
    /// Path to the ontology file to validate
    pub path: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct CompareOntologiesInput {
    /// Path to the old/original ontology file
    pub old_path: String,
    /// Path to the new/modified ontology file
    pub new_path: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct IngestDataInput {
    /// Path to the data file (CSV, JSON, NDJSON, XML, YAML, XLSX, Parquet)
    pub data_path: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct AlignOntologiesInput {
    /// Path to the source ontology file
    pub source_path: String,
    /// Path to the target ontology file
    pub target_path: String,
}

/// Input for the CIVeX-style action certification tool (`onto_certify_action`).
/// Mirrors the paper's action frame structure plus the policy thresholds needed
/// for the triage step. See `src/civex.rs` for the full semantic.
#[derive(Deserialize, JsonSchema)]
pub struct OntoCertifyActionInput {
    /// Name of the state-changing onto_* tool whose execution this gates.
    pub tool: String,
    /// The IRIs being targeted by the proposed change.
    pub target_iris: Vec<String>,
    /// The proposed change as Turtle.
    pub proposed_delta_ttl: String,
    /// Utility metric name. One of "dependent_query_pass_rate" (default — caller
    /// supplies `dependent_queries`), "triple_count_delta", "class_count_delta",
    /// "property_count_delta".
    #[serde(default = "default_utility_metric")]
    pub utility_metric: String,
    /// SPARQL queries that should remain answerable post-change. Used when
    /// `utility_metric == "dependent_query_pass_rate"`.
    #[serde(default)]
    pub dependent_queries: Vec<String>,
    /// Cost budget (triples-affected). Action is REJECTED if cost > this.
    pub cost_threshold: u64,
    /// Utility threshold for EXECUTE. LCB must clear this.
    pub utility_threshold: f64,
    /// Risk threshold. Hard reject if cost exceeds this (even within budget).
    pub risk_threshold: u64,
    /// Whether the action is reversible.
    pub reversible: bool,
    /// Authorise the EXPERIMENT verdict (caller commits to running a sandbox replay).
    #[serde(default)]
    pub allow_experiment: bool,
    /// One-sided confidence level α for the LCB. Default 0.05.
    #[serde(default = "default_alpha_pub")]
    pub alpha: f64,
    /// Optional name of a registered Dynamics action schema (#43) — echoed
    /// into the certificate's assumptions so the audit trail is explicit
    /// about which action was certified.
    #[serde(default)]
    pub action_schema_name: Option<String>,
    /// Identification mode (#48, v0.5). One of `"structural"` (default,
    /// the v0.4 behaviour) or `"do_calculus_backdoor"`. The latter only
    /// takes effect when the server was built with the `causal-pywhy`
    /// Cargo feature; otherwise the verifier silently falls back to
    /// structural identification and records the reason in assumptions.
    #[serde(default)]
    pub identification_mode: Option<String>,
}

fn default_utility_metric() -> String {
    "dependent_query_pass_rate".to_string()
}

fn default_alpha_pub() -> f64 {
    0.05
}

/// Input for `onto_align_flora` (#38) — end-to-end FLORA alignment over
/// every plausible class-pair across the loaded source and a caller-
/// supplied target ontology (as Turtle).
#[derive(Deserialize, JsonSchema)]
pub struct OntoAlignFloraInput {
    /// Target ontology as Turtle. The source side is the currently-loaded
    /// graph.
    pub target_ttl: String,
    /// Lower threshold for FLORA verdict bucketing (default 0.4).
    #[serde(default)]
    pub low_threshold: Option<f64>,
    /// Upper threshold (default 0.65).
    #[serde(default)]
    pub high_threshold: Option<f64>,
}

/// Input for `onto_align_fuzzy` (#38, FLORA ISWC 2025 Best Paper).
#[derive(Deserialize, JsonSchema)]
pub struct OntoAlignFuzzyInput {
    /// Caller-supplied signals JSON: `{label_jaccard, parent_overlap,
    /// sibling_overlap, datatype_overlap}` all in `[0, 1]`.
    pub signals_json: String,
    /// One of `"min"`, `"product"`, `"lukasiewicz"`. Default `"min"`.
    #[serde(default)]
    pub tnorm: Option<String>,
    pub low_threshold: f64,
    pub high_threshold: f64,
}

/// Input for `onto_policy_register` (#40, ARGOS ISWC 2025 WOP).
#[derive(Deserialize, JsonSchema)]
pub struct OntoPolicyRegisterInput {
    pub name: String,
    /// `"allow"` or `"deny"`.
    pub effect: String,
    /// SPARQL ASK (may include `{target}` placeholder).
    pub condition: String,
    #[serde(default)]
    pub description: Option<String>,
}

/// Input for `onto_policy_check` (#40).
#[derive(Deserialize, JsonSchema)]
pub struct OntoPolicyCheckInput {
    pub target_iris: Vec<String>,
}

/// Input for `eval_rag` (#41, mmRAG ISWC 2025).
#[derive(Deserialize, JsonSchema)]
pub struct OntoEvalRagInput {
    /// JSON array `[{question_id, gold_iri, retrieved, generated_answer?,
    /// gold_answer?, retrieved_text?}, ...]`.
    pub qa_json: String,
}

/// Input for `eval_rag_mmrag` — parse a full mmRAG dataset JSON and score
/// it in one call.
#[derive(Deserialize, JsonSchema)]
pub struct OntoEvalRagMmragInput {
    /// JSON array of mmRAG records (see `MmRagRecord` in `src/eval_rag.rs`).
    pub dataset_json: String,
}

/// Input for `onto_eval_alignment` (#31, OAEI-style P/R/F1).
#[derive(Deserialize, JsonSchema)]
pub struct OntoEvalAlignmentInput {
    /// Reference alignment as JSON array of `{source, target, relation}`.
    pub reference_json: String,
    /// Computed alignment in the same shape.
    pub computed_json: String,
}

/// Input for `onto_shape_combinatorics` (#36).
#[derive(Deserialize, JsonSchema)]
pub struct OntoShapeCombinatoricsInput {
    pub class_iri: String,
    #[serde(default)]
    pub max_size: Option<usize>,
}

/// Input for `onto_shape_induce` — Kastor data-driven SHACL induction.
#[derive(Deserialize, JsonSchema)]
pub struct OntoShapeInduceInput {
    pub class_iri: String,
    /// Maximum subset size to enumerate (default 3, capped at 2^max for sanity).
    #[serde(default)]
    pub max_size: Option<usize>,
    /// Return the top-k candidates by support × confidence (default 10).
    #[serde(default)]
    pub top_k: Option<usize>,
    /// Filter: require this minimum support fraction (default 0.1).
    #[serde(default)]
    pub min_support: Option<f64>,
    /// Filter: require this minimum confidence fraction (default 0.5).
    #[serde(default)]
    pub min_confidence: Option<f64>,
}

/// Input for `borderline_partition` (#37).
#[derive(Deserialize, JsonSchema)]
pub struct BorderlinePartitionInput {
    /// JSON array `[{id, score, context?}, ...]`.
    pub candidates_json: String,
    pub low_threshold: f64,
    pub high_threshold: f64,
}

/// Input for `borderline_record_verdict` (#37).
#[derive(Deserialize, JsonSchema)]
pub struct BorderlineRecordVerdictInput {
    pub candidate_id: String,
    #[serde(default)]
    pub namespace: Option<String>,
    /// Either "accept" or "reject".
    pub verdict: String,
    #[serde(default)]
    pub rationale: Option<String>,
}

/// Input for `onto_extract_scaffold` (#28, OntoGPT SPIRES MCP-native).
#[derive(Deserialize, JsonSchema)]
pub struct OntoExtractScaffoldInput {
    /// Class IRI to build the extraction prompt for.
    pub class_iri: String,
}

/// Input for `onto_extract_validate` (#28 companion).
#[derive(Deserialize, JsonSchema)]
pub struct OntoExtractValidateInput {
    /// The scaffold previously emitted by `onto_extract_scaffold` (JSON).
    pub scaffold_json: String,
    /// The LLM's extraction (must be a JSON array of objects).
    pub extraction_json: String,
}

/// Input for `onto_documents_read`.
#[derive(Deserialize, JsonSchema)]
pub struct OntoDocumentsReadInput {
    /// Files or folders to read. A folder is read recursively, in sorted order.
    /// Formats: .txt, .md, .html, .docx and .pdf; other files are listed as
    /// skipped.
    pub paths: Vec<String>,
    /// The `cursor` an earlier call returned, to get the chunks after it.
    /// Pass the same paths.
    #[serde(default)]
    pub cursor: Option<String>,
}

/// One chunk's facts for `onto_documents_add`.
#[derive(Deserialize, JsonSchema)]
pub struct OntoDocumentsChunkFacts {
    /// The chunk id `onto_documents_read` handed out.
    pub chunk_id: String,
    /// The facts read from the chunk, each in the form `fact_schema` gives:
    /// subject, subject_type, predicate, object, object_kind, object_type for
    /// an entity, single_valued, and the quote copied exactly from the chunk.
    pub facts: serde_json::Value,
}

/// Input for `onto_documents_add`.
#[derive(Deserialize, JsonSchema)]
pub struct OntoDocumentsAddInput {
    /// The chunks, each with its id and the facts read from it.
    pub chunks: Vec<OntoDocumentsChunkFacts>,
    /// Base IRI that entities are named under. Default
    /// `http://example.org/data/`, the one `onto_ingest` uses.
    #[serde(default)]
    pub base: Option<String>,
}

/// Input for `onto_cq_run` (#29, competency-question runner).
#[derive(Deserialize, JsonSchema)]
pub struct OntoCqRunInput {
    /// Inline JSON array of competency questions
    /// `[{id, question, sparql, expected_min_rows?}, ...]`.
    pub cqs_json: String,
}

/// Input for `onto_verify_cq` (#39, LLM-assisted CQ verification).
#[derive(Deserialize, JsonSchema)]
pub struct OntoVerifyCqInput {
    pub cq_id: String,
    /// One of `"correct"`, `"incorrect"`, `"partial"`.
    pub verdict: String,
    #[serde(default)]
    pub rationale: Option<String>,
    #[serde(default)]
    pub judge: Option<String>,
}

/// Input for `onto_cq_verdicts_list`.
#[derive(Deserialize, JsonSchema)]
pub struct OntoCqVerdictsListInput {
    pub cq_id: String,
}

/// Input for `onto_owl_shacl_coevolve_incremental` (#33 follow-on).
#[derive(Deserialize, JsonSchema)]
pub struct OntoCoevolveIncrementalInput {
    pub shapes_ttl: String,
    /// IRIs that changed since the last validation (classes, properties).
    /// Shapes whose dependencies don't intersect this set are skipped.
    pub changed_iris: Vec<String>,
    #[serde(default)]
    pub profile: Option<String>,
}

/// Input for `onto_coevolve_dependency_graph` (#33 follow-on).
#[derive(Deserialize, JsonSchema)]
pub struct OntoCoevolveDepGraphInput {
    pub shapes_ttl: String,
}

/// Input for `onto_segment_retrieve` (#34, SEMANTiCS 2025 GrOWL-RAG) —
/// retrieve a TBox-slice neighbourhood for grounding LLM reasoning.
#[derive(Deserialize, JsonSchema)]
pub struct OntoSegmentRetrieveInput {
    /// Seed IRIs whose neighbourhoods to extract.
    pub seed_iris: Vec<String>,
    /// BFS hop budget. Default 2.
    #[serde(default)]
    pub hops: Option<u32>,
    /// When `true`, also include `?inst a <seed>` triples. Default `false`.
    #[serde(default)]
    pub include_abox: Option<bool>,
}

/// Input for `onto_owl_shacl_coevolve_check` (#33, K-CAP 2025) — validate
/// SHACL shapes against the OWL closure of the loaded graph, not just the
/// raw ABox.
#[derive(Deserialize, JsonSchema)]
pub struct OntoOwlShaclCoevolveInput {
    /// SHACL shapes as Turtle.
    pub shapes_ttl: String,
    /// Reasoner profile. Default `"owl-rl"`.
    #[serde(default)]
    pub profile: Option<String>,
}

/// Input for `graph_projection_lossy_check` (#35) — audits whether a projected
/// Turtle slice has dropped predicates/objects vs the full source neighbourhood
/// of the seed IRIs.
#[derive(Deserialize, JsonSchema)]
pub struct GraphProjectionLossyCheckInput {
    /// Seed IRIs whose neighbourhoods should be preserved by the projection.
    pub source_iris: Vec<String>,
    /// The projected Turtle slice that's being passed to a downstream consumer.
    pub projected_ttl: String,
}

/// Input for `graph_projection_entailment_check`. The goal-directed form: the
/// caller supplies the claims its answer rests on, because at query time it
/// knows what it is about to assert.
#[derive(Deserialize, JsonSchema)]
pub struct GraphProjectionEntailmentCheckInput {
    /// The slice as Turtle. Mutually exclusive with `projection_graph`.
    #[serde(default)]
    pub projected_ttl: Option<String>,
    /// A named graph of the loaded store holding the slice. Preferred: blank
    /// node identity survives, so subsethood is verified over every triple
    /// rather than approximated over the ground ones.
    #[serde(default)]
    pub projection_graph: Option<String>,
    /// Turtle in which every triple is a claim the answer rests on. Blank nodes
    /// and non-triple claims are refused BY NAME, never silently dropped.
    pub goals_ttl: String,
    /// One profile for both runs. Default `owl-rl`.
    #[serde(default)]
    pub profile: Option<String>,
    /// Seeds for the demoted coverage proxy. Never derived from `goals_ttl`.
    #[serde(default)]
    pub seed_iris: Vec<String>,
    /// Where the two certificates and the per-goal slices land. Defaults to a
    /// temporary directory.
    #[serde(default)]
    pub certificate_dir: Option<String>,
    /// Turn an absent Lean checker into an error instead of an honest unchecked
    /// verdict.
    #[serde(default)]
    pub require_checker: Option<bool>,
}

/// Input for `onto_trace_label`. The per-step form: the caller supplies a trace
/// that CLAIMS inference steps and each step is labelled against the rule table.
#[derive(Deserialize, JsonSchema)]
pub struct OntoTraceLabelInput {
    /// The trace as `oo-trace/1` text. Exactly one of this and `trace_file`.
    #[serde(default)]
    pub trace_tsv: Option<String>,
    /// A file holding the trace. A `derivations.tsv` written by `onto_reason`
    /// with a certificate directory is a valid input.
    #[serde(default)]
    pub trace_file: Option<String>,
    /// `rdfs`, `owl-rl` or `owl-rl-ext`. `owl-dl` is refused: the tableaux path
    /// records no rule applications, so there is nothing to label a step
    /// against.
    #[serde(default)]
    pub profile: Option<String>,
    /// A supplied Horn table. Every checked step then earns
    /// `entailed_under_supplied_rules_checked` and nothing stronger.
    #[serde(default)]
    pub rules_file: Option<String>,
    /// Where the certificates and `labels.jsonl` land.
    pub out_dir: String,
    /// Turn an absent Lean checker into an error instead of an honest unchecked
    /// label.
    #[serde(default)]
    pub require_checker: Option<bool>,
}

/// Input for `onto_closure_diff` — entailment preservation under projection,
/// with no goals supplied.
#[derive(Deserialize, JsonSchema)]
pub struct OntoClosureDiffInput {
    /// The projected slice, as Turtle.
    pub projected_ttl: String,
    /// Directory for both certificates and the report.
    pub out_dir: String,
    /// `rdfs`, `owl-rl` or `owl-rl-ext`. `owl-dl` is refused.
    #[serde(default)]
    pub profile: Option<String>,
    /// Default true. With it false, every triple touching a blank node is
    /// reported as NOT COMPARED rather than guessed at.
    #[serde(default)]
    pub skolemise_source: Option<bool>,
    #[serde(default)]
    pub max_rows: Option<usize>,
    /// Seeds for the demoted coverage proxy.
    #[serde(default)]
    pub seed_iris: Vec<String>,
}

// ─── Full BC+ semantics (#43 follow-on) ─────────────────────────────────────

/// Input for `onto_action_apply_concurrent` — fire a tick of concurrent
/// action instances. The whole tick is atomic: if any pair of steps
/// conflicts (one adds a triple another removes) OR any registered invariant
/// fails post-tick, nothing is applied.
#[derive(Deserialize, JsonSchema)]
pub struct OntoActionApplyConcurrentInput {
    pub steps: Vec<ConcurrentStepInput>,
}

#[derive(Deserialize, JsonSchema)]
pub struct ConcurrentStepInput {
    pub action_name: String,
    #[serde(default)]
    pub bindings: std::collections::BTreeMap<String, String>,
}

/// Input for `onto_invariant_register` — persist a SPARQL ASK invariant
/// (BC+ static causal law) that the graph must always satisfy.
#[derive(Deserialize, JsonSchema)]
pub struct OntoInvariantRegisterInput {
    pub name: String,
    /// SPARQL ASK query (or just the body inside `{ ... }`). Must return
    /// `true` for the law to hold.
    pub ask_query: String,
    #[serde(default)]
    pub description: Option<String>,
}

/// Input for `onto_invariant_remove`.
#[derive(Deserialize, JsonSchema)]
pub struct OntoInvariantRemoveInput {
    pub name: String,
}

/// Input for `onto_default_register` — persist a BC+ default-value law.
#[derive(Deserialize, JsonSchema)]
pub struct OntoDefaultRegisterInput {
    pub name: String,
    /// SPARQL ASK that activates the default when it returns `true`.
    pub condition_ask: String,
    /// Triples to assert when the condition fires. Each entry is `[s, p, o]`.
    pub defaults: Vec<Vec<String>>,
    #[serde(default)]
    pub description: Option<String>,
}

// ─── Dynamics layer (#43) — action schemas, applicability, apply ────────────

/// Input for `onto_action_register` — persist an action schema by name.
/// Schema is supplied as inline JSON matching `dynamics::ActionSchema`.
#[derive(Deserialize, JsonSchema)]
pub struct OntoActionRegisterInput {
    /// Inline JSON for the action schema. Must deserialize into the structure:
    /// `{ "name": "...", "parameters": [...], "preconditions": [...],
    ///    "effects": [{"kind": "add_triple"|"remove_triple"|"add_class", ...}],
    ///    "reversible": true|false, "description": "..." }`.
    pub schema_json: String,
}

/// Input for `onto_action_applicable` — evaluate a registered action's
/// preconditions against the loaded graph under the given parameter bindings.
#[derive(Deserialize, JsonSchema)]
pub struct OntoActionApplicableInput {
    /// Name of a previously registered action schema.
    pub action_name: String,
    /// Bindings: `{ "param_name": "iri-or-literal" }`. Substituted into
    /// precondition SPARQL via `{param_name}` placeholders.
    pub bindings: std::collections::BTreeMap<String, String>,
}

/// Input for `onto_action_apply` — execute a registered action's effects,
/// returning the KGCL patch and an IES4-style event IRI.
#[derive(Deserialize, JsonSchema)]
pub struct OntoActionApplyInput {
    /// Name of a previously registered action schema.
    pub action_name: String,
    /// Parameter bindings (same shape as in `onto_action_applicable`).
    pub bindings: std::collections::BTreeMap<String, String>,
    /// If `true` (default), re-check preconditions before applying and abort
    /// if they don't hold. Set `false` only if you have already certified the
    /// action via `onto_certify_action`.
    #[serde(default = "default_true")]
    pub check_preconditions: bool,
    /// Ramification (#47): if `Some(profile)`, run the reasoner after `apply`
    /// to materialise downstream entailments. Accepted profiles: `"rdfs"`,
    /// `"owl-rl"`, `"owl-rl-ext"`, `"owl-dl"`. `None` (default) skips
    /// ramification — the literal effects land and that's it.
    #[serde(default)]
    pub ramify: Option<String>,
    /// Non-deterministic outcomes (#49): when the registered schema has a
    /// non-empty `outcomes` list, this seed makes the sample reproducible.
    /// `None` (default) uses `SystemTime::now()` for non-reproducible
    /// sampling. Ignored for deterministic schemas (empty `outcomes`).
    #[serde(default)]
    pub seed: Option<u64>,
}

fn default_true() -> bool {
    true
}

/// Input for `onto_plan_classical` (#50, Planner #45 follow-up) — invoke
/// Fast Downward as a subprocess on a precompiled PDDL domain + problem and
/// return the parsed sas_plan.
#[derive(Deserialize, JsonSchema)]
pub struct OntoPlanClassicalInput {
    /// PDDL domain text (as produced by `onto_plan_compile_pddl`).
    pub domain: String,
    /// PDDL problem text (as produced by `onto_plan_compile_pddl`).
    pub problem: String,
    /// Optional path to the Fast Downward binary (or wrapper script).
    /// Resolution order: this field > `FAST_DOWNWARD_BIN` env var >
    /// `fast-downward.py` on PATH.
    #[serde(default)]
    pub fast_downward_bin: Option<String>,
    /// Fast Downward search-engine string (e.g. `"lama-first"`,
    /// `"astar(lmcut())"`). Default `"lama-first"`.
    #[serde(default)]
    pub search: Option<String>,
}

/// Input for `onto_plan_validate` (#45 — LLM-Modulo validator) — check that
/// a candidate plan (typically produced by a client-side solver) actually
/// executes step-by-step against the loaded graph in a sandbox, without
/// mutating the real store.
#[derive(Deserialize, JsonSchema)]
pub struct OntoPlanValidateInput {
    /// Candidate plan: an ordered list of `{action_name, bindings}` steps.
    /// `bindings` is a `{param_name: iri-or-literal}` map.
    pub steps: Vec<PlanStepInput>,
    /// Optional goal triples. Each is `[s, p, o]` in N-Triple-position form
    /// (e.g. `["<http://ex.org/Cat>", "<http://www.w3.org/2000/01/rdf-schema#subClassOf>", "<http://ex.org/Animal>"]`).
    /// Reported in `unsatisfied_goals` if any goal does not hold post-plan.
    #[serde(default)]
    pub goal_facts: Vec<Vec<String>>,
}

#[derive(Deserialize, JsonSchema)]
pub struct PlanStepInput {
    pub action_name: String,
    #[serde(default)]
    pub bindings: std::collections::BTreeMap<String, String>,
}

/// Input for `onto_plan_compile_pddl` (#45 — Planner v0.6 stub) — emit a PDDL
/// domain from registered action schemas plus a problem instance from the
/// current graph + goal triples.
#[derive(Deserialize, JsonSchema)]
pub struct OntoPlanCompilePddlInput {
    /// Domain name to embed in `(define (domain ...))`. Default `"ontology"`.
    #[serde(default)]
    pub domain_name: Option<String>,
    /// Subset of registered action schema names to include. Omit / empty for
    /// "include every registered schema".
    #[serde(default)]
    pub action_names: Vec<String>,
    /// Goal triples in Turtle that must hold in the post-state.
    #[serde(default)]
    pub goal_ttl: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoOssieImportInput {
    /// Path to an Apache Ossie ontology document (YAML or JSON) OR the document
    /// content itself when `inline` is true.
    pub source: String,
    /// If true, treat `source` as inline document content rather than a file path.
    pub inline: Option<bool>,
    /// Base IRI to mint terms under. Defaults to
    /// `https://ossie.apache.org/ontology/{document name}#`.
    pub base_iri: Option<String>,
    /// If true (the default), emit SHACL shapes alongside the OWL. The shapes
    /// carry the constraints OWL 2 DL cannot state, so turning this off loses
    /// every OneToOne identifier and every n-ary multiplicity in the source.
    pub emit_shacl: Option<bool>,
    /// If true, load the compiled graph into the active ontology store so the
    /// other tools (`onto_reason`, `onto_shacl`, `onto_tableaux`, `onto_query`)
    /// can work on it. Defaults to false.
    pub load: Option<bool>,
    /// If true, return the full Turtle in the response. Defaults to false, which
    /// returns only the statistics and the unenforceable-construct report.
    pub include_turtle: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoCommunitiesInput {
    /// Ignore communities smaller than this (default 3)
    pub min_size: Option<usize>,
    /// How many members, relations and bridges to describe per community (default 8)
    pub top_members: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoPackInput {
    /// Where to write the pack
    pub path: String,
    /// Pack name (default: the file stem)
    pub name: Option<String>,
    /// Version string (default: "1.0.0")
    pub version: Option<String>,
    /// Record lint and enforce results in the manifest as evidence (default true)
    pub include_evidence: Option<bool>,
    /// A certificate directory written by a previous `onto_reason` with
    /// `certificate_dir`. Its files travel inside the pack and the manifest's
    /// content digest covers them, so the receiver re-runs the Lean checker
    /// over them instead of trusting this engine. Refused at pack time when the
    /// certificate rests on assertions the graph being packed does not contain.
    pub certificate_dir: Option<String>,
    /// The profile the certificate came from, recorded as a SENDER'S CLAIM. No
    /// checker reads it: `oo-cert` checks each step against the rule the step
    /// names.
    pub profile: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoUnpackInput {
    /// Pack to read
    pub path: String,
    /// Verify the digests and the certificate and report, without loading
    /// (default false)
    pub verify_only: Option<bool>,
    /// Run the Lean checker over the packed certificate (default true). Off
    /// reports `checker_absent_nothing_was_checked`; there is no setting that
    /// makes an unchecked run print a checked word.
    pub check_certificate: Option<bool>,
    /// Path to `oo-cert` or `oo-horn`. Default: $OO_CERT / $OO_HORN, then
    /// lean/.lake/build/bin, then $PATH.
    pub checker: Option<String>,
    /// Keep the unpacked certificate files here so the check can be repeated by
    /// hand. Default: a scratch directory that is removed.
    pub certificate_out_dir: Option<String>,
    /// Load the graph even when its certificate was refused (default false)
    pub load_even_if_refused: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoSupportCheckInput {
    /// Provenance predicate linking a claim to its source
    /// (default: prov:wasDerivedFrom)
    pub prov_predicate: Option<String>,
    /// Maximum tasks and unsourced examples to return (default 25)
    pub limit: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoSupportVerdictInput {
    /// claim_id from onto_support_check
    pub claim_id: String,
    /// supported | refuted | unrelated
    pub verdict: String,
    /// Optional note: which passage decided it
    pub note: Option<String>,
    /// Optional: who judged, a person's name or a model id (#568)
    pub judge: Option<String>,
    /// Optional: the SHA-256 of the copy of the source that was read, 64
    /// hexadecimal characters. The engine reads no source, so it records the
    /// hash as given (#568)
    pub source_sha256: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoSupportReportInput {
    /// Provenance predicate (default: prov:wasDerivedFrom)
    pub prov_predicate: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoReasonIncrementalInput {
    /// Opt in to durable evidence and derivation capture. Default false.
    pub track_derivations: Option<bool>,
    /// Assertions to withdraw, as N-Triples. Dependency invalidation and RDF
    /// removal commit together. May be used with an empty delta.
    pub removed: Option<String>,
    /// The added triples as N-Triples: what to derive consequences of
    #[serde(default)]
    pub delta: String,
    /// Write the inferences into the store (default true)
    pub materialize: Option<bool>,
    /// Reason over every version at once, over a store that has versions.
    /// This path has NO snapshot form: it reads the union of every graph and
    /// materialises into the default graph, so over a versioned store it is
    /// refused unless this says the union is what you meant. Use `onto_reason`
    /// with `valid_at` / `as_of` for a snapshot.
    pub all_versions: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoTemporalSnapshotInput {
    /// Instant to evaluate validity at, e.g. "2026-03-01". Omit for any time.
    pub valid_at: Option<String>,
    /// Only consider what was BELIEVED at this instant: recorded by then and not
    /// retired by then. An assertion whose temporal:recordedUntil has passed is
    /// excluded rather than carried forward. Omit for everything known.
    pub as_of: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoTemporalQueryInput {
    /// SPARQL graph pattern, the body of a WHERE clause
    pub pattern: String,
    /// Instant to evaluate validity at
    pub valid_at: Option<String>,
    /// Only consider what was BELIEVED at this instant: recorded by then and not
    /// retired by then (temporal:recordedUntil closes the interval)
    pub as_of: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OntoInduceInput {
    /// Path to one data sheet (CSV, JSON, NDJSON, XML, YAML, XLSX, Parquet)
    pub path: String,
    /// Base IRI for everything minted (default: http://example.org/data/). The
    /// class and properties live under `{base_iri}ont#`, the instances under `{base_iri}`.
    pub base_iri: Option<String>,
    /// Class name (default: derived from the file stem, `pizza-menu.csv` -> `PizzaMenu`)
    pub class_name: Option<String>,
    /// Load the induced ontology, its shapes and the rows into the store (default: true).
    /// With false the result is returned and nothing in the store changes.
    pub load: Option<bool>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn onto_embed_input_accepts_optional_descriptions_map() {
        // GenOM enrichment: caller supplies {iri → description} mappings.
        // The input must deserialize when the map is provided.
        let json = serde_json::json!({
            "struct_dim": 32,
            "descriptions": {
                "http://ex.org/Cat": "A domestic feline, kept as a companion animal.",
                "http://ex.org/Dog": "A domestic canid, kept as a companion or working animal."
            }
        });
        let parsed: OntoEmbedInput = serde_json::from_value(json).expect("deserialize");
        let desc = parsed.descriptions.expect("descriptions field present");
        assert_eq!(desc.len(), 2);
        assert!(desc.get("http://ex.org/Cat").unwrap().contains("feline"));
    }

    #[test]
    fn onto_embed_input_descriptions_default_is_none() {
        // Existing callers that don't pass `descriptions` must still
        // deserialize correctly (back-compat).
        let json = serde_json::json!({});
        let parsed: OntoEmbedInput = serde_json::from_value(json).expect("deserialize");
        assert!(parsed.descriptions.is_none());
        assert!(parsed.struct_dim.is_none());
    }
}
