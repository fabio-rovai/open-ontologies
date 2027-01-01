# Changelog

All notable changes to Open Ontologies are documented here.

## [Unreleased]

### Added

- **The front page has a Japanese translation, `README.ja.md`.** It has the same
  sections, commands and numbers as the English page, and its two figures are
  drawn in Japanese by the same generators. The tests that hold the Chinese and
  Korean pages to the English one now cover it too.
- **`replay_certificate` in `open-ontologies-lite` checks a Horn certificate in
  plain Python.** It is one file that uses only the standard library, so it can
  be copied and run alone. It carries no proof and gives no verdict; `oo-horn`
  still does that.
- **`open-ontologies-lite` 0.7.0.** This is the release that carries
  `replay_certificate`.
- **`reason --profile owl-dl-sabrina` uses SABRINA instead of the built-in
  tableau.** SABRINA is a separate OWL 2 DL reasoner written in Lean 4 by
  @TheHugoHypothesis. Put `sabrina-query` on the `PATH`, or set `OO_SABRINA` to
  its path. An answer that SABRINA has not proved is reported as undecided.

### Fixed

- **owl-dl, the EL classifier and the first-order export now list SWRL rules
  as not modelled (#624).** They never read the rules, but an ontology with
  rules was still reported as complete. Found by @TheHugoHypothesis.
- **`monitor` no longer reports a watcher that could not run as passed.** A
  query with a syntax error or without a numeric `?count`, and an unknown
  `check_type`, counted as 0, so a `block_next_apply` watcher with a typo never
  blocked and the status was `ok`. Such a watcher is now listed under `errors`,
  the status is `error`, and `open-ontologies monitor` exits 2 when it does not
  go through a daemon. `onto_monitor` also returns an error for a `watchers`
  value it cannot read, which it used to ignore.
- **A `block_next_apply` watcher that cannot run now blocks the next apply.** The
  status is `blocked`, with the reason under `errors`. To lift the block, add a
  corrected watcher with the same `id` and run `monitor-clear`. An existing
  watcher with a broken query starts to block after this change.
- **Words in a PDF that places its text letter by letter are read whole.** Chrome
  does this with many fonts, and so does wkhtmltopdf. "Harrow" was read as
  "H a r r o w", so quotes were not found in the document and their facts were
  dropped. A move along the line is now a space only when it leaves a gap.
- **`ingest`, `extend` and `map` keep rows apart when the first column
  repeats.** Without a mapping file, all rows with the same value in the first
  column became one resource, and which cells belonged together was lost. If
  two different rows share a value there, `ingest` now looks for another column
  with an identifier's name that is filled and different in every row. If there
  is none, it makes the subjects from the file name and the row number, as
  `induce` already does. `batch` and the MCP tools do the same. The subjects of
  such files change, so clear the old ones before you load a file again. Other
  files keep their subjects, and SQL rows are read as before.

## [3.0.1] - 2026-12-29

### Security

- **A class expression that contains itself no longer crashes the server or the
  command line (GHSA-8x48-jw76-grx3).** owl-dl reasoning and the first-order
  export now report it as not modelled, and the OFN writer leaves it out of the
  functional syntax. The same goes for one that is nested or shared too deeply.
- **A SPARQL query that is too deep or too long is refused with an error
  (GHSA-vjxv-mq3x-mvh7).** The limits are 128 levels of nesting and 1,000
  chained operations. Such a query used to overflow the stack and stop the
  server.
- **The tool filter now applies to every `/api` route and to each command in a
  batch (GHSA-5337-4v73-vjgp).** `--tools-allow`, `--tools-deny` and
  `--tool-profile` used to cover only `/mcp`. In addition, if the body of a
  batch exceeds 64 MiB, it is rejected.
- **`sh:pattern` with a regular expression the engine cannot compile is listed
  as skipped, and `conforms` is null (GHSA-2p68-hrjf-4pmr).** In the past, it
  would have been `conforms: true`. A blank node now violates `sh:pattern` on a
  property shape.
- **RDF/XML documents whose entities expand to far more text than they hold are
  refused before parsing (GHSA-9j6c-fprr-gwfw).** For example, a 551-byte file
  could expand to 10 MB in memory.
- **`check_consistency` on `serve-unix` now works on a copy of the graph
  (GHSA-pxxx-fx4w-9j8w).** It used to delete triples the graph already held, and
  a crafted object could run its own SPARQL update.
- **`daemon start` no longer shows the token in the process list
  (GHSA-gwxj-cr9v-fqxq).** The `daemon.json` file is now readable only by its
  owner. If you use a token, restart the daemon and change the token.
- **A cardinality of 2^32 or more is listed in `constructs_not_modelled`, and
  the answer is not complete (GHSA-864m-x9vh-4qwh).** It used to be dropped and
  the ontology reported as consistent.

### Changed

- **`onto_ossie_import` reads the `concepts` layout.** Newer Ossie documents
  list their components under `concepts`, each with a `name`, where earlier ones
  used `ontology` and `concept`. The importer refused them with "missing field
  `ontology`". It now reads both, and refuses a document that has both lists
  (#609).
- **`reason --profile owl-dl` gives an annotation property's domain and range
  no logical effect.** An `owl:AnnotationProperty` with a datatype range was
  read as a data property, so its domain typed every individual that carried
  it. MITRE D3FEND was reported inconsistent for that reason, and HermiT finds
  it consistent (#610).
- **`align` holds back rows that would make the merge incoherent.** Two rows
  can each look right and still, when written together, put an entity under
  two classes the ontologies declare disjoint. `align` now holds the weakest
  such row back for review and names the conflict in `coherence_conflict`. On
  the six pairs of the DISO track, the repair holds back 6 rows. Three of the
  above rows (Location to Location, Room to Room and a Space to Space) are
  also left out of the track's own repaired reference. Micro F1 against that
  reference stays at 0.843, with precision from 0.973 to 0.976 and recall from
  0.744 to 0.742. On the Anatomy track, it holds back 3 rows, and the
  published figure and set hash, which count every candidate row, do not
  change.
- **`align` keeps a row for each declared copy.** `align` no longer treats a
  tie between two entities that the ontology declares to be one concept as
  ambiguous, and keeps a row for each. It improved the micro F1 score from 0.833
  to 0.843 on the six pairs of DISO-OAEI 2026 Task 1.
- **`align` reads properties and individuals.** `align` now aligns object
  properties, datatype properties and individuals as well as classes, and
  compares each with its own kind. On the six pairs of DISO-OAEI 2026 Task 1,
  scored with the track's own scorer against the repaired references, the
  micro F1 score increased from 0.358 to 0.833. The reason for this improvement
  is that 298 of the 488 reference cells are individuals and 3 are properties,
  which align could not propose before. The 1,152 class rows on OAEI Anatomy are
  the same as before, plus one additional property row.
- **`open-ontologies-lite` 0.6.0.** This is the first Python release of
  open-ontologies-lite since 0.5.0 in August. It includes all of the changes to
  the Python package that have been recorded in 2.0.1, 2.1.0, 2.2.0 and 3.0.0.
- **`plan` and `vocab-check` read RDF/XML, and with `align` relative-IRI Turtle.**
  `plan` (CLI and `batch`) and `vocab-check` (CLI and MCP) gave a file as it is
  to the Turtle parser, so an RDF/XML `.owl` file that `load` takes failed with
  a parse error. Turtle with relative IRIs failed there too, and in `align`
  (CLI and MCP). They now read a file like `load` does. On the command line, a
  file that cannot be read is now a JSON `error`, still with exit code 1.
- **`drift`, and `diff` in a `batch`, read RDF/XML and relative-IRI Turtle.**
  CLI `drift` and the `batch` forms of `diff` and `drift` gave the raw file to
  the Turtle parser, so an RDF/XML `.owl` file failed with "Invalid IRI code
  point" and `<#Dog> a owl:Class .` with "No scheme found in an absolute IRI",
  while CLI `diff` and `onto_diff` read both since #317. They now read the
  files the same way, with relative IRIs in both versions resolved against the
  old file.
- **A SHACL shapes file can be in any format that `load` reads.** `shacl` (CLI
  and `batch`), `extend --shapes`, `onto_shacl`, `onto_shacl_check` and
  `onto_extend` gave the shapes file as it is to the Turtle parser. Shapes in
  RDF/XML failed with "Invalid IRI code point", and shapes named with a
  relative IRI, such as `<#PersonShape>`, with "No scheme found in an absolute
  IRI". On the command line, a shapes file that `shacl` cannot read is now a
  JSON `error`, still with exit code 1.

### Fixed

- **The `owl2_dl` check now finds a property cycle that mixes property chains
  with `rdfs:subPropertyOf` or `owl:inverseOf` (#620, #621).** It used to report
  `in_owl2_dl: true` for such an ontology, which the OWL API rejects. Reported
  and fixed by @TheHugoHypothesis.
- **A failing CLI command keeps its exit code on a persistent store.** The
  process ran RocksDB's static destructors while the store was still open, and
  its timer thread sometimes crashed on them. The shell then saw 139 instead of
  1. On a busy machine this was 87 of 1,899 runs, and is now 0 of 1,939 (#616).
- **`drift` compares every domain and range of a property.** The range of a
  property with no domain was left out when another property stated one, and of
  several values only one was compared. `apply migrate` could bridge a property
  to the wrong replacement.
- **`benchmark/tool_choice` compares two runs on the cases they share.** The
  accuracy in `compare` counted every case each run had scored, so a failing
  case that the second run skipped raised it although no pick had changed. It
  now counts the cases both runs scored. The request to empty the store also
  says that the ontology came from a file, because `onto_unload` empties the
  store only then.
- **`onto_documents_report` leaves out facts that `apply` removed (#603).**
  When `apply` took a fact out of the store (for example, one of two chief
  executives that two documents named), the documents report still counted it
  as kept and listed it in the contradiction. The report now counts only the
  facts that are still in the store, and counts the facts taken out since the
  documents were read. We keep the record of where the fact came from, so if a
  later change puts the fact back in, the report will show the sentence again.
- **`plan` counts each affected triple once.** The blast radius added up the
  references to each removed term, so a triple between two removed terms counted
  twice and `triples_affected` could exceed the number of triples in the store.
- **Label normalisation split acronyms after an accented letter (#595).** Corrected
  the label normalisation to compare the letters with the previous letter
  instead of each letter with the byte at the same index. This corrected the
  issue of splitting acronyms (e.g. ÉtéUSA) into individual letters (e.g. été u
  s a).
- **`apply` deletes a removed triple from the graph that holds it.** `plan`
  compares the proposal with every graph of the store, but `apply` wrote its
  deletions to the default graph alone. Over a store loaded from TriG or
  N-Quads it answered `ok: true` and `triples_deleted: 1` and deleted nothing,
  and the next `plan` listed the same removal again. Conclusions kept in the
  inference graph outlived their premises the same way. A triple the store had
  only inferred also counted as present, so a proposal that stated it did not
  insert it and a `save` to Turtle left it out. The delta now names the graph
  of each deletion, and inserts what was only inferred.
- **With `idle_ttl_secs` above 0, every tool call now restores an evicted
  store before it runs.** Before, only the 11 tools that called `ensure_loaded`
  themselves did. The other 68 read an empty store (`onto_reason` reported a
  fixpoint over 0 triples) or wrote to it, and the write was lost when the next
  restoring call reloaded the snapshot. The restore now happens once, in the
  server's `call_tool`.
- **Six tools run without that restore.** The following changes have been
  made to `onto_cache_status` and `onto_cache_list`. No longer do they restore
  the store first, so they can still show that the store was evicted. We've
  changed the behaviour of `onto_clear`, `onto_unload`, `onto_recompile` and
  `onto_cache_remove` in such a way that they no longer restore the store
  first, so if a restore fails, it will not be able to stop the call that
  fixes it. When a restore fails, the tool now returns an error that names
  those four tools, instead of a protocol error.
- **`apply` keeps the record of document sources when it reloads.** With a blank
  node in the store or in the proposal, such as an OWL restriction, `apply`
  replaces the whole store, and that also removed the graph that records which
  document and quote each fact came from. A `delta` never touched it. A reload
  now leaves it in place as well.
- **YAML and NDJSON ingestion reject shapes they cannot map.** A YAML file with
  a single record gave zero rows, and YAML items or NDJSON lines that were not
  records were dropped without a word. A single record is now one row, as in
  JSON, and anything else is an error that names the item's index or the line.

## [3.0.0] - 2026-12-27

### Added

- **`onto_justify` now accepts profile `owl-dl` and uses the tableau as its
  oracle.** It explains four kinds of target: (1) a class that is unsatisfiable,
  (2) a subclass relation between two named classes, (3) an individual's type
  and (4) the inconsistency of the whole ontology. It searches the locality
  module of the target, and finds the first justification with QuickXplain and
  the rest with Reiter's hitting-set tree. The number of justifications, oracle
  calls and time is limited by `max_justifications`, `max_oracle_calls` and
  `max_seconds` respectively. It never reads a run that ran out of budget as a
  yes or a no, and the list is considered complete only when no bound fired, no
  run was undecided and every justification passed its re-check.
  `certificate_dir` is not accepted under owl-dl because there is no Lean
  certificate for the tableau.
- **`laconic: true` splits the axioms it can into smaller axioms that together
  say the same thing before the owl-dl search.** An intersection on the right of
  a subclass axiom gives one subclass axiom per part, an equivalence gives two
  subclass axioms, owl:AllDisjointClasses gives one disjointness per pair, and a
  property equivalence gives two subproperty axioms. Each piece names the axiom
  it came from. This is the structural part of laconic justifications, as
  described by Horridge, Parsia and Sattler (2008). Nothing inside a restriction
  is weakened.
- **The new `onto_dl_diagnose` tool and the `diagnose` command will identify
  which unsatisfiable classes need to be fixed first.** The tool will first
  check for consistency. If an ontology is not consistent, it will provide
  justifications for the inconsistency and nothing else. A class is derived when
  every justification found for the class strictly contains a justification for
  another unsatisfiable class. An unsatisfiable class is a root if it is not
  derived. The split follows Kalyanpur's 2006 thesis with one change: his
  containment is not strict, and here it is strict. Under his, two classes with
  the same justification would be both derived, and neither would be a root. A
  decision that rests on a cut-short list is marked partial.
- **The new `onto_dl_report` tool and the `report` command write the diagnosis
  in one HTML file that can be opened offline.** The HTML file will contain the
  verdict, the counts, each root class with justifications, each derived class
  with classes it depends on, and what the tableau does not model. There is no
  script and the page loads nothing, and every label from the ontology is
  escaped.
- **The `justify` command is now available as a command-line command and can be
  run over one file with the same search as `onto_justify`.** This command can
  be run with the following options: `--triple`, `--class`, or
  `--inconsistency`, and will print text on a terminal and JSON when piped.
  `--profile owl-dl` selects the tableau.
- **The owl-dl justifications have been checked against HermiT.** In 300 random
  SHIQ ontologies and 8 test fixtures, with and without the laconic split, the
  two reasoners agreed on consistency in all 303 cases where the tableau decided
  and on unsatisfiable classes in all 279 consistent ones. HermiT confirmed
  every justification returned, 132 plain and 138 laconic. Each justification
  entails its target and none still does with any single axiom removed. In 5 of
  the 300 ontologies, the owl-dl reasoner ran out of time on consistency. In one
  of the 300 ontologies, the owl-dl reasoner left two classes undecided. The
  existing owl-dl classification runs out of time on the same 6 in the same
  debug build.
- **The owl-dl tableau was checked against HermiT on the ORE 2015 benchmark.**
  We ran the owl-dl tableau against HermiT 1.4.3.456 on the 919 files of the ORE
  2015 dl, pure_dl and el tracks, four files at a time. In 808 of the files,
  both reasoners completed, and the tableau reported no subsumption and no
  unsatisfiable class that HermiT contradicts. In 16 of the files, HermiT
  reported that the files were inconsistent, and the owl-dl tableau never
  reported them as consistent. It reported itself incomplete on every file where
  it missed pairs. HermiT failed or timed out in 78 of the files, while the
  tableau timed out in 14 of the files. In 3 of the files, the IRIs contained
  characters that are not allowed by RFC 3987, so they did not load.
- **`read` compares facts the documents word differently.** The extraction
  prompts now list the terms in use. When every chunk has been read, the model
  is asked if there are any new words that mean the same as another word. The
  answer is checked in code and the facts are stored under the agreed terms.
  This means a fact worded in different ways, or from the other side, is still
  compared.
- **A name that differs only by a legal form is one entity.** A name that is
  the same except for the legal form (e.g., "Smith Ltd" vs. "Smith Limited")
  is now one entity. `--no-settle` turns off the settling step.
- **On held-out documents, a local model found every planted contradiction.**
  A local model ran once on a held-out set of five documents that had been
  written prior to any model run. The local model found all four planted
  contradictions and reported none that were not planted.
- **Documents are read into the store, each fact with its sentence.** The new
  `read` and `conflicts` commands read .txt, .md, .html, .docx and .pdf files
  into the store. In the `read` command, a fact is only kept if the sentence it
  came from is in the document and its value is in that sentence, and the
  sentence is stored with it. The `conflicts` command lists the contradictions
  between documents with both sources. The `read` command will skip files that
  have not changed and replace the facts of those files that have changed.
- **The agent, or any OpenAI-compatible endpoint, extracts the facts.** In an
  MCP client, the calling agent reads the documents without a key, and can do
  so using the three new tools: `onto_documents_read`, `onto_documents_add`
  and `onto_documents_report`. On the command line, `read` uses any
  OpenAI-compatible endpoint identified by `ONTO_LLM_BASE_URL` and
  `ONTO_LLM_MODEL`. It will load a schema if the `--ontology` option is used,
  and will only load facts in the terms of the schema, and will write the
  graph to a .ttl file if the `--out` option is used, or to a .trig file with
  the sources.
- **`certificate-check` is a top-level command.** In the previous version of
  the README, it was assumed that the `certificate-check` command was a
  top-level command. The command only worked within `batch`, and therefore
  failed when run as written. It is now a top-level command that does the same
  thing as before. If the certificate is not about the store, it will exit 1.
- **The `owl-dl` tableau applies keys.** The owl-dl tableau now applies
  owl:hasKey to named individuals, for a key on a named class, its complement
  or owl:Thing. It applies them over simple object properties and data
  properties. On four sets of 2,000 random ontologies with keys, the owl-dl
  tableau agreed with HermiT on 1,937, 1,943, 1,954 and 1,955, up from 1,521,
  1,541, 1,339 and 1,315. It gave no wrong answer. Every key test in the W3C
  OWL 2 suite now agrees with HermiT. A key on a class expression, a
  non-simple property or owl:topObjectProperty is still listed as not
  modelled, because HermiT is incomplete on all three.
- **The `owl-dl` tableau reads patterns and language ranges.** The owl-dl
  tableau now reads xsd:pattern and rdf:langRange facets with automata over
  character sets. On two sets of 2,000 random ontologies with patterns and
  language ranges it agreed with HermiT on 1,078 and 1,092, up from 268 and
  294. It gave no wrong answer. One disagreement is a HermiT error on an
  ontology with no data property: HermiT finds a class unsatisfiable, then
  satisfiable once an unused inverse property is added. The build before this
  change gives the same answer as this one. String types defined by a pattern,
  such as xsd:NCName, are still read approximately and listed.
- **The `owl-dl` tableau reads data properties and datatypes.** The owl-dl
  tableau now reads the data properties and datatypes of the OWL 2 datatype
  map. The owl-dl tableau also reads the datatypes and facets of the OWL 2
  datatype map. This change was tested on 2,000 random ontologies with
  datatypes. It agreed with HermiT on 1,777 and did not give a wrong answer.
  Before this change the owl-dl tableau agreed with HermiT on 181. The owl-dl
  tableau reads XML literals approximately and lists them. It will not write a
  model certificate for an ontology that has a data range or data value.
- **The `owl-dl` tableau reads property chains.** The owl-dl tableau now
  reads property chains. In 2,000 random ontologies with nested chains, it
  agreed with HermiT on 1,965, timed out on 35, and gave no wrong answer.
  Before the change, it agreed on 113. When the chains would need an automaton
  of more than 4,096 states, or the property hierarchy is not regular, it
  leaves the chains out and lists them. It will not write a model certificate
  for an ontology with a property chain.
- **The `owl-dl` tableau reads six more OWL 2 constructs.** The owl-dl tableau
  now reads owl:hasSelf, reflexive, irreflexive and asymmetric properties,
  disjoint object properties, and negative object property assertions. The
  owl-dl tableau agreed with HermiT on 1,971 out of 2,000 random ontologies that
  use these constructs. It timed out on 29 of the 2,000 random ontologies and
  gave no wrong answer. Before this change it agreed with HermiT on 166 of them.
  No model certificate is written when an axiom uses a self restriction or
  disjoint properties, because the Lean model cannot state them. A refutation is
  still written, from the axioms that do not use a self restriction.
- **A test set for whether a model picks the right tool (#508).**
  `benchmark/tool_choice` holds 40 requests in plain language, most written
  around tools that are easy to confuse, and a runner that scores a model's
  first call against the server's own tool list. It compares two runs, so a
  change to a description can be measured. No model results are included.
- **`onto_support_verdict` records who judged a claim and which copy of the
  source they read (#568).** The engine now supports a support verdict that can
  include the name of the judge (`judge`) and the SHA-256 of the copy of the
  source that was read (`source_sha256`). The engine reads no source, so it
  records the hash as given, and it will refuse a hash that is not 64
  hexadecimal characters. The support report now counts the verdicts that name
  no judge and those with no source hash (`verdicts_without_judge`,
  `verdicts_without_source_sha256`). The existing databases are now upgraded
  (state schema version 4) and their existing verdicts are retained, with
  neither field filled in.
- **There is now a bridge between Graphiti and Open Ontologies.** This bridge
  will build the entity types, edge types and edge type map for Graphiti from
  an OWL ontology. The bridge will also write the nodes and edges that were
  extracted by Graphiti as TriG, one named graph per edge with its valid and
  recorded time. The exported memory can be checked with SHACL at one date. At
  one date the check finds the single contradiction Graphiti kept. Run over
  every version at once and the check would wrongly show one person with two
  employers at the same time. It lives in `integrations/graphiti`.
- **The `owl-dl` report says whether the ontology is inside OWL 2 DL.** A new
  module, `src/owl2_dl.rs`, checks the graph against the OWL 2 Structural
  Specification. It checks simple roles, the order of property chains,
  anonymous individuals, datatypes, typing rules, reserved vocabulary, and
  whether the RDF mapping can read each construct. Over the 339 repository
  files that both this check and the OWL API can load, the two agree on 337
  about whether the file is inside OWL 2 DL. Before this change, a maximum
  cardinality on a transitive property came back consistent and complete.
  When the only problems are missing declarations, the reasoner reads them
  from use and still answers; `docs/reasoning.md` says how.
- **The `owl-dl` tableau is measured against HermiT.** The script
  `tools/dl_differential.py` compares the consistency, satisfiability,
  subsumption and entailment answers of the `owl-dl` tableau and HermiT. The
  inputs are the W3C OWL 2 test cases, the repository's ontologies, and
  randomly generated SHIQ and OWL 2 ontologies. The script minimises each
  disagreement to a small ontology. If the engine returns a wrong answer
  without flagging it as incomplete, the tool fails. How to run it is in the
  README in `benchmark/reasoner`.
- **The `owl-dl` tableau now reads nominals, so its logic is SHOIQ.** An
  `owl:oneOf` over individuals and an object `owl:hasValue` are read as
  nominals. `owl:sameAs`, `owl:differentFrom` and `owl:AllDifferent` over
  named individuals are read through their nominals too. A data
  `owl:hasValue` or `owl:oneOf` is still flagged as not modelled. Before this
  change an ontology with `owl:hasValue` got no answer. Against HermiT, the
  count of wrong answers given without a flag remains at zero. No model
  certificate is written when an axiom uses a nominal, because the Lean model
  has no nominal. A refutation certificate is still written.
- **A merge that clashes is not tried again in another order.** When two
  nodes are merged in the tableau and the merge clashes, that proves the two
  nodes are different. The merges tried after it now carry that inequality,
  so the search does not try the same merge again in another order. A test
  with a functional role and seven successors used to run out of its budget.
  It now completes in 0.04 seconds.
- **A union inside a conjunction is split before absorption.** A union inside
  a conjunction on the left of an axiom is now split into separate axioms, one
  per case, up to 32 cases. The change does not affect the meaning of the
  ontology. Without this change, reading the nominals in Pizza made its
  classification about ten times slower.
- **The tableau reads the top and bottom properties.** The tableau now reads
  `owl:topObjectProperty` as the universal role, and `owl:bottomObjectProperty`
  and `owl:bottomDataProperty` as relating nothing. An individual typed
  `owl:Nothing` makes the ontology inconsistent. A cardinality on a non-simple
  role is now reported as not modelled, instead of answered.
- **The reasoner now evaluates `prp-spo2` (#504).** The OWL 2 RL rule for
  `owl:propertyChainAxiom` is now evaluated at `owl-rl` and `owl-rl-ext`.
  Before this change, the reasoner did not evaluate `prp-spo2`: from
  `:t owl:propertyChainAxiom ( :r :s )`, `:a :r :b` and `:b :s :c` it
  concluded nothing, and now it concludes `:a :t :c`.

  In the case of `prp-spo2`, the certificate cites the axiom triple, the list
  cells and the path, and `oo-cert` checks them. The axiom and its list are
  read from the asserted triples only. If the chain is empty, then it
  concludes nothing. If the chain has an inverse property as a member, then
  it also concludes nothing (see #512). `onto_reason_incremental` hands a
  store that states a chain to the full reasoner.
- **The reasoner now evaluates `prp-fp`, `prp-key` and `cls-maxqc3` (#503,
  #505, #506).** The reasoner now evaluates three more OWL 2 RL rules:
  `prp-fp` and `prp-key` at `owl-rl`, and `cls-maxqc3` at `owl-rl-ext`. These
  rules all conclude `owl:sameAs`. The rule table is now 37 of OWL 2 RL's 78
  rules.

  A functional property with two values for one subject now makes the two
  values the same. If the graph also says they are different, the reasoner
  reports the clash and writes a refutation. Before, the reasoner reported
  nothing and exited 0. In a restriction with a qualified maximum cardinality
  of one, two fillers of one member are now the same. Two members of a class
  that share a value for every property of its key are now the same.

  No profile writes `x owl:sameAs x`. A run over the built-in rule table does,
  because a row of the table cannot say that two values differ. So `prp-fp`
  and `cls-maxqc3` there also conclude that a term is the same as itself.
  `cls-maxqc3` fires only on the literal
  `"1"^^xsd:nonNegativeInteger`. A key is read from the asserted triples, and
  an empty key does not conclude anything. A conclusion with a literal subject
  is not written and is counted in `skipped_unserialisable`.

  Lean proves the three rules sound, and Isabelle and Rocq prove `prp-fp` and
  `cls-maxqc3`, the two that are rows of the built-in table. Each rule has one
  condition: the pair it concludes is in `owl:sameAs`. Lean and Isabelle do
  not assume that every element is `owl:sameAs` itself. Decision 0021 records
  it. `onto_reason_incremental` hands a store that declares a functional
  property, a key or a qualified maximum cardinality of one to the full
  reasoner.
- **The first community skill in `skills/community` is `evidence-receipts`
  (#500).** This skill was contributed by bayfitt. The purpose of this skill
  is to verify whether the verification receipts support an outcome for a
  task and an artifact version. The skill checks whether the receipt's
  structure is correct according to SHACL. Additionally, it uses a SPARQL
  query to find the receipts that match the task and version. The results
  are then classified as verified, failed, conflict, or unverified. The
  source IDs of the receipts are also reported.

- **Studio has component tests (#538).** They mount the tree view and the
  Property Inspector in jsdom. The three Undo and inspector defects fixed in
  #520 will not be able to come back unseen. `jsdom`, `@testing-library/react`
  and `@testing-library/dom` are new dev dependencies of `studio/`.
- **Every tool now tells the client whether it reads, adds or can overwrite.**
  No tool carried MCP annotations, so by the protocol's defaults `onto_stats`
  looked as risky as `onto_clear`. Each tool now sends `readOnlyHint` and
  `openWorldHint`, and a tool that writes also sends `destructiveHint`. The
  lists are in `src/toolfilter.rs`, and `tests/tool_annotations_test.rs` fails if
  a registered tool is in none of them or in two. The operator's groups, and
  which tools they expose, are unchanged.

### Changed

- **The owl-dl profile names its logic SROIQ(D).** The owl-dl profile now
  reports description_logic as SROIQ(D), the logic of OWL 2 DL. The reasoning
  page, the quickstart and the tool descriptions all say the same.
- **The ORE driver runs files in parallel and isolates each engine run.** The
  ORE driver (run_ore.py) can now run multiple files at once (with the --jobs
  option) and will refuse to run a file if it has the same name as another file.
  It will also stop unless every file has been run with exactly one row of data.
  The driver also now runs the engine in isolation for each file, with
  --no-connect and an empty data directory for each engine run.
- **Document sources live in their own named graph,
  `https://open-ontologies.org/graph/sources`.** The reasoner and SHACL
  validation do not include the sources graph. The Turtle or N-Triples save
  will not include the sources graph, but the save to TriG will include it.
- **`reason --track-derivations` records a key and a property chain in
  product form (#529).** Since #518, a tracked run was refused when one
  conclusion had more than 10,000 instances of a key or a property chain,
  because those instances are a product. Now the run records them by their
  factors, so the count is a sum. A key now gets one record for each key
  property and shared value, and one record that joins them. A property chain
  now gets one record for each link reached from a start, and one record for
  each conclusion. A graph with a key of 6 properties and 8 shared values each
  is now tracked in 198 records. Before this change the run was refused at
  262,144 instances. A withdrawal keeps exactly what the full record kept. A
  differential test compares the two records over 256 random graphs. The
  ledger format is now `oo-derivation-ledger/2`, and a version 1 ledger can
  still be read. `onto_provenance` and `onto_justify` still have a limit of
  10,000. Decision 0023 gives the design.
- **The equality rules no longer conclude again an identity the closure
  already holds.** A clique of 300 names took 24 seconds on a debug build
  and now takes 2 seconds. The closure is the same.

### Security

- **Studio and its agent sidecar now install a vite past
  GHSA-p4f5-76q4-ffq7** (CVE-2026-140097, rated critical): a vite dev server
  exposed to the network ran code sent to it in a request.
  `studio/package-lock.json` moves vite from 7.3.7 to 7.3.8, and
  `studio/src-tauri/sidecars/agent/package-lock.json` moves vite from 8.3.5
  to 8.3.8 and rolldown from 1.2.16 to 1.2.18, which holds the vite 8 fix.

### Removed

- **The hosted try page (#535).** The hosted page where a visitor could try
  the engine in the browser was taken down on 22 December 2026. The READMEs no
  longer link to it, and its source, `web/try/`, has been removed from the
  repository.

### Fixed

- **Superclasses of owl:Thing are reported when a run stops early.** When a file
  is loaded into the owl-dl tableau and says owl:Thing rdfs:subClassOf X, the
  owl-dl tableau will report X as a superclass of every class straight from the
  axioms, without waiting for the subsumption sweep. In the past, a run that was
  stopped by its budget did not report the remaining pairs of classes, which
  would have been reported if the sweep had been continued. On one ORE 2015
  file, where 59 superclasses are declared below owl:Thing, this left 458,431
  of its 683,182 pairs not reported.
- **`onto_extract_scaffold` marks required properties (#584).** Before this
  change, `onto_extract_scaffold` marked every property as optional, which
  resulted in `onto_extract_validate` not reporting any missing required
  fields. Now, a property is marked required when a SHACL shape has a
  `sh:minCount` of 1 or more, or when an OWL restriction has a minimum or exact
  cardinality of 1 or more, or a `someValuesFrom`.
- **`--version` works, and `--help` speaks plainly.** `open-ontologies
  --version` now prints the package version. Before, the flag was an error.
  `open-ontologies --help` no longer calls the engine "Terraform for Knowledge
  Graphs", and the daemon help no longer calls its store both persistent and in
  memory.
- **The README shows the derivation the engine writes.** The coffee example in
  the README showed the derivation that the cup is a Drink from Coffee, while
  the engine derives it from Espresso. The README now shows the line that the
  engine writes and the premises that the checker shows.
- **A blank node with an object property assertion is read as an anonymous
  individual (#581).** The owl-dl tableau now reads a blank node with an
  object property assertion as an anonymous individual. Before, it dropped a
  blank node whose only assertions were object property assertions, so
  [] :r :b with the domain of :r owl:Nothing came back consistent and
  complete. HermiT finds it inconsistent.
- **A blank node with a data value is read as an individual.** The owl-dl
  tableau now reads a blank node which provides a value for a data property as
  an anonymous individual. In the past, the value was dropped, so a blank node
  with two values of a functional data property came back consistent and
  complete. HermiT finds the ontology to be inconsistent.
- **The owl-dl tableau no longer aborts when its depth cap is raised
  (#577).** The owl-dl tableau no longer aborts on a stack overflow when
  tableaux_max_depth is raised. Every 64 levels the search now continues in a
  new thread with a 16 MiB stack, so the depth of the search is bounded by the
  cap and not by the stack of the thread that started it.
- **The DL differential asks HermiT about the ontology the engine answered
  for.** The DL differential now gives HermiT the declarations the engine
  inferred from use. A run in which no question was compared now reports not
  measured instead of passing.
- **`ingest`, `extend` and `map` take the first column of the file as the
  identifier.** Without a mapping file they took the first column in
  alphabetical order. A CSV file with the columns `id`, `name` and `active` got
  its subjects from `active`, so all rows with `true` became one resource. CSV,
  XLSX and Parquet files now keep their column order, as `induce` already did,
  and so do the MCP tools and `batch`. JSON, NDJSON, XML and YAML rows still use
  the alphabetical order, and so do SQL rows.
- **`onto_reason_incremental` concludes from a new edge whose object is a blank
  node (#562).** In the past, if the object of a new edge was a blank node, the
  incremental reasoner would skip three rules (range, symmetric, inverse:
  `rdfs3`, `prp-symp`, `prp-inv1` and `prp-inv2`) and still report the result as
  complete. In this fix, the incremental reasoner now skips only the literal
  object (which cannot be the subject) and gets the same conclusions as the full
  reasoner.
- **`onto_reason_incremental` now concludes through an anonymous inverse
  property (#559).** `onto_reason_incremental` now handles anonymous inverse
  properties by giving the blank nodes the same names as `onto_reason` (decision
  0022). This eliminates the error "The predicate of a triple must be an IRI"
  and allows the store to retain the blank node. A conclusion with one of these
  names as its predicate is used in the run and not written, and the run reports
  it in a new field, `anonymous_inverse_properties`. A store that declares an
  anonymous inverse `owl:TransitiveProperty` is now refused. The reason it gives
  says to run `onto_reason`. The incremental reasoner can't do that join because
  the old edges it needs are not in the store. The incremental reasoner now
  counts the conclusions it cannot write in any RDF format, in
  `skipped_unserialisable`, and shows up to three of them in `skipped_examples`.
  `sample_inferences` and `materialized` now reflect only the triples it
  actually wrote.
- **The incremental transitive join on a blank individual joins only that
  individual's edges.** The incremental reasoner was putting the joined term
  directly in the query text. The issue was that a blank node in a query is
  considered a variable, which in turn would match all the edges of the property
  and conclude triples that do not follow. Now the term is passed as a value in
  the query, which gives the correct conclusions.
- **The `owl-rl` and `owl-rl-ext` profiles now conclude through an anonymous
  inverse property (#528).** An anonymous inverse is a blank node written with
  `owl:inverseOf`. In the run, each such blank node is assigned a reserved IRI,
  so the conclusion through the blank node is certified by the existing
  checkers. The store keeps the blank node. A conclusion with a reserved IRI as
  its predicate is used but never written. Each certificate gains a file,
  `skolem.tsv`, that maps each reserved IRI to its blank node, and packs carry
  it. Decision 0022 provides a written argument explaining why the naming is
  sound. This argument has not been machine-checked. `onto_dlp_boundary` now
  lists these axioms in a new group,
  `inside_the_fragment_through_an_anonymous_inverse`. A derivation ledger
  recorded before this change will refuse export because the hash of the
  built-in rules has changed.
- **Realization no longer takes a punned individual for the class of the same
  name.** One IRI can name both a class and an individual. In the owl-dl
  profile, realization treated the two as the same thing, and therefore an
  individual could be given a type that does not follow from the ontology. No
  longer is this the case.
- **A punned individual keeps its own types.** A subject typed owl:Class was
  never read as an individual, even when it was also declared
  owl:NamedIndividual, so its own type assertions were dropped. An
  inconsistent ontology could then come back consistent. A subject declared
  owl:NamedIndividual is now read as an individual even when it also names a
  class.
- **The DL differential files an answer withheld outside OWL 2 DL as
  OUTSIDE_DL.** `tools/dl_differential.py` compares the `owl-dl` tableau with
  HermiT. In the past, when the engine would not give an answer because the
  ontology was outside OWL 2 DL, the script reported this as TIMEOUT. The
  script now reports it as OUTSIDE_DL. When the engine runs out of budget, it
  still reports TIMEOUT.
- **Studio Undo no longer drops a version when the project file cannot be
  saved.** The failed save was only logged, so the undone edit came back at
  the next start. Undo now shows a message, restores the version it was
  undoing and keeps it on the stack (#536).
- **YAML ingest writes a list or a nested object as JSON text.** The value
  went into the graph as Rust debug output, so `tags: [a, b]` became
  `Sequence [String("a"), String("b")]`. It is now `["a","b"]`, the text the
  same data gives from a JSON file. A column whose name is a number, such as
  `2024`, was read as `Number(2024)` and could not be mapped by its name.
- **Studio no longer offers Undo straight after start-up (#537).** The Undo
  button is not available until you edit something. Each time you start
  Studio, it saves one snapshot of the project instead of two.
- **The data pipeline guides check the ontology before any data is mapped
  (#540).** In the past, the data pipeline guides ran the defect check after
  ingest and SHACL. A defect fixed then changed the ontology that the mapping
  and the SHACL result were made against. Every line that offers `onto_extend`
  says to run the check first, because `onto_extend` does not run it.
  `tests/workflow_guidance_test.rs` fails on a guide that maps data before the
  check.
- **The tool count test reads more forms (#541).** The tool count test now
  reads a hyphenated count, a count split over a line end, and more than one
  word before the word `tools`. In the past, the tool count test left a stale
  total in one of these forms without checking.
- **The docs say the library can certify a no answer from the tableau
  (#527).** `docs/trusted-computing-base.md` and `docs/lean-certificates.md`
  said that a no answer from the tableau carries no certificate at all. This is
  true for `reason --profile owl-dl`. However, the library can write a closed
  tableau that Lean checks, and only the tests call it. Both docs say this now.
  `docs/assurance-architecture.md` no longer says there is no Aeneas.
- **The support tools read every claim (#526).** `onto_support_check` and
  `onto_support_report` now read every claim and every source link, so the
  totals and the unsourced rate cover the whole graph. Before, they stopped at
  5,000 without saying so, and could list a claim as unsourced while it cited a
  source.
- **`onto_version` counts what it stores (#530).** A saved version reads its
  content and its count from the same moment. In the history, the count of the
  version will always match what is restored with `onto_rollback`. In the past,
  a write that was done during the save could result in a version being listed
  with 2,000 triples that restored none.
- **`onto_align_flora` compares every class (#551).** The alignment now
  compares every class of both ontologies. In the old version of the
  alignment, it would read up to 5,000 classes per ontology. It would not put
  the classes in any order and would report 5,000 as the class count. It would
  not say that the remaining classes were left out of the alignment.
- **The measured figures name the commit they were measured at (#542).** The
  trust page, the certificates page and the CI gates page now give their
  measured figures with the commit they were measured at. The trust page said
  302 axiom pins, and there are 408. Two hand-written theorems
  (`OOCert.W3C.fp_identity` and `OOCert.W3C.maxqc3_identity`) had no pin. They
  have been pinned now. A new test in `tests/readme_claims_test.rs` fails when
  the trust page gives a pin count that the Lean files do not have.
- **`tools/horn_differential.py` says why a Rust run failed (#553).** Before,
  the row for a failed run would say `rust exit 1` and nothing else. The batch
  command writes the reason to stdout, and the tool only read stderr.

- **The `owl-dl` tableau no longer misses entailments HermiT proves.** The
  `owl-dl` tableau could answer satisfiable, consistent or not subsumed where
  HermiT proves the opposite, and it still said `complete: true`. In the W3C
  OWL 2 test cases, the repository's ontologies and 4,000 generated
  ontologies, there were 66 such answers. Six rules were missing or
  incorrect. Successors made by an at-least rule were not kept distinct.
  There was no choose rule for a qualified at-most bound. A universal
  restriction did not follow a transitive sub-role. An at-most bound was
  checked only once. The merge dropped the edge between the two merged nodes.
  A declared inverse overwrote a role's symmetry. Over the same inputs the
  engine now gives none.
- **`onto_dl_check` and `onto_dl_explain` say whether their answer is
  complete.** A model certificate that fails its own check now withholds
  `complete` and names the failing axiom. When the search is stopped by the
  step budget or the clock, the search stops immediately. Before, an ontology
  of 18 axioms ran for 41 minutes, past the 180-second ceiling, before it was
  killed.
- **The `oo-cert` checker now refuses a `cls-int1` step over an empty list
  (#507).** This step was accepted in the past: from
  `C owl:intersectionOf rdf:nil` alone it gave `x rdf:type C` for any `x`.
  OWL 2 RL states the rule for a list with at least one member. The engine
  never wrote the step because it skips empty lists.
- **`oo-cert` now accepts the engine's certificate when an `owl:sameAs`
  names a class in an `owl:intersectionOf` or `owl:unionOf` list (#509).** In
  the past, with `owl-rl-ext`, the engine's certificate was rejected in that
  case: a step cited a list cell that `eq-rep-o` had concluded. The list
  rules `cls-int1`, `cls-int2`, `cls-uni` and `cls-oo` were changed to read
  lists from the asserted triples only. The closure is the same.
- **The daemon liveness check now refuses a pid that is not a positive
  `pid_t` (#510).** This is because the daemon liveness check read a pid
  greater than `i32::MAX` as a process group, and the cast to `pid_t` gave a
  negative number. This could result in a pid that cannot exist being read as
  a live daemon.
- **`reason --certificate` writes the same `derivations.tsv` on every run when
  the graph states an `owl:sameAs` (#514).** `eq-trans` walked its index in
  hash order, so the lines came out in a different order each time. The steps
  were the same and `oo-cert` accepted every one of them.
- **Studio's Undo button works.** It sent `name` to `onto_version` and
  `onto_rollback`, which require `label`, so the server refused every snapshot
  and every rollback, and Studio read the refusal as a success. With that fixed,
  a second Undo would still have stopped at the first one's result, because the
  reload after an undo saves the restored state as a new version. Undo now steps
  back one edit at a time without saving that copy, writes the result to the
  project file as every other edit does, and refreshes the 3D graph and the
  Property Inspector along with the tree.
- **Three files stated tool totals the server had outgrown, and the test that
  checks totals now reads that phrasing.** `SKILL.md`, `studio/README.md` and
  `docs/interop-with-graph-platforms.md` said 110, 109 and 113. The server
  registers 124, and a default build advertises 116, which is the number the
  interop doc now gives. `no_file_states_a_tool_count_this_build_cannot_justify` only
  matched a number directly followed by the word, so a qualifier such as `MCP`
  between the two hid the total from it.
- **The prompts and skill files now say to run `onto_defects` before
  reasoning.** `CLAUDE.md` calls it the first step, because a self-contradicting
  ontology makes every inference suspect. The six workflow prompts and the three
  skill files never named it, so an agent that followed them skipped the check.
  `build_ontology`, `validate_ontology` and `ingest_data` now include it, the
  skill files include it with `onto_dlp_boundary`, and
  `tests/workflow_guidance_test.rs` fails if a guide that reaches `onto_reason`
  leaves it out or puts it later. `build_ontology` also ends with `onto_version`
  now, so the finished ontology is saved as a version it can be rolled back to.
- **`onto_dlp_boundary` now lists an axiom over an anonymous inverse property
  (#512).** It counted such an axiom, for example `[ owl:inverseOf :r ]
  rdfs:subPropertyOf :t`, as fully seen. The engine concludes nothing from it
  because the rules require a blank node as a predicate. The report now lists
  these axioms in `inside_the_fragment_but_a_property_is_a_blank_node`, with
  the rules blocked and the fix, which is to name the inverse. #528 tracks
  making the engine conclude through it.
- **The headline of `onto_dlp_boundary` counts each axiom once (#525).**
  `not_fully_seen_by_the_rule_table.axioms` was the sum of the cause lists. An
  axiom in two lists was counted twice, so an ontology of one axiom could
  report 2.
- **`reason --track-derivations` refuses a capture that would multiply
  (#518).** It did not complete on small graphs with a long property chain or
  a key. It records one instance per path or per choice of shared values. For
  a key with 6 properties and 8 shared values each, that is 262,144 instances.
  The run is now refused when one conclusion has more than 10,000 instances,
  and the error names the rule and the conclusion. #529 tracks a compact
  record.
- **Three hand tools under `isabelle/` can no longer report success without
  running (#516).** `differential_matrix.sh` now exits 3 and names the rows
  that could not be checked. It used to exit 0 with an empty matrix when
  Poly/ML was missing. `run_checker.sh` now finds Poly/ML with the same search
  as `build_native.sh`. `OO_Audit.thy` no longer writes a file in `/tmp`.
- **The Python engine keeps every literal as the document wrote it (#515).**
  The pyoxigraph store respelled a typed literal when it was inserted, so
  `"01"^^xsd:nonNegativeInteger` came back as `"1"^^xsd:integer`, and two
  spellings of one value became one triple. The rule `cls-maxqc3` would never
  fire in the Python engine for that reason, and now it does. Load and stats
  can report a higher triple count than before. SPARQL results still reflect
  the store's spelling.
- **`oo-refute` names the reading each refutation rests on (#517).** The
  refutation checker described every accepted refutation as resting on
  `owl:disjointWith`, which is true for only one clash rule. A clash between
  `owl:sameAs` and `owl:differentFrom` holds no `owl:disjointWith` triple and
  was reported as resting on one. The checker now reports the reading of the
  rule that closed the refutation in three new fields, `reading`, `condition`
  and `reading_theorem`. The verdict word and the theorem name are unchanged.
  The engine's own sentence about an accepted refutation no longer names
  `owl:disjointWith` either.
- **Prose cites `src/reason.rs` by function name and states the rule counts
  the engine has (#519).** Two documents cited the reasoner's source file by a
  line number that had come to hold other code, and now cite the function by
  name. Four files gave rule counts the engine had outgrown, such as twenty
  rules where it runs 37. Tests fail when a line citation or a stale count
  comes back.
- **`tools/horn_differential.py` no longer returns 1 on every run that
  includes the coverage fixtures (#533).** Its audit named the five equality
  fixtures for firing more than one rule, which cannot be avoided. The audit
  now allows them the rules of their own family, as the test already did.
- **`onto_induce` keeps letters that are not ASCII in the names it makes.**
  It dropped them, so Korean headers became `column`, `column_` and so on, and
  every Korean file name became the class `Row`. Two such sheets loaded into
  one store were merged into one class with shared properties. `고객.csv` with
  a column `이름` now gives `:고객` and `:이름`, and `straße` is no longer cut
  to `straE`. A sheet with such names gets new IRIs when it is induced again.
- **A failed tool call now carries `isError: true`.** Every tool returns a string,
  and the MCP library marks any string as a success, so a client was told the
  call worked while the text said `{"error": ...}`. The server now sets the flag
  on any result whose top-level `error` is a string. The text is unchanged, and
  a check that ran and found problems is still a success. Clients that branch on
  `isError` will start to take that branch.

## [2.2.0] - 2026-12-20

### Added

- **`onto_marketplace` can search and install versioned releases from
  [ohi](https://ohi.dev), and checks each file's hash before loading it.**
  The curated catalogue and the community registry only store a URL, with no
  version or hash, so the same id can load a different file next time without
  anyone noticing. The new `search` action finds the latest ohi release of
  each ontology matching `query` and returns its reference
  (`w3c/prov-o@2013`) and release page. `install` accepts that reference as
  `id`. ohi references always contain a `/` and curated and community ids
  never do, so they can't clash; a test checks this for every curated id and
  every community pack, and that the registry rejects a `/`.
  `install` picks one OWL file from the release, always the same one: the
  publisher's original over a file ohi converted, Turtle over RDF/XML, then by
  URL. It never loads the RDFS, SHACL, LinkML or Ossie files as the ontology,
  and skips files that depend on other files. If the download's size
  or sha256 doesn't match the release metadata, nothing is loaded and the
  error shows both hashes. The result names the release that was loaded
  (`ohi.reference`) and the reference that pins it (`ohi.pin`, such as
  `w3c/prov-o@2013-no-revision`), because `@2013` means the latest revision of
  2013 and moves when ohi publishes one.
  `search` and `install` work the same way in the `marketplace` CLI command
  and in `batch`. `ohi=false` on the tool, or `OPEN_ONTOLOGIES_OHI=0`, turns
  ohi off. `list` never contacts ohi.
  The client is the `ohi-sdk` crate with default features off, running on the
  `reqwest 0.12` this crate already uses. `Cargo.lock` only gains `ohi-sdk`.
  18 new tests in `tests/ohi_marketplace_test.rs` run offline against a fake
  HTTP client that serves the same data ohi.dev serves for PROV-O, and two in
  `src/output.rs` cover the text output. Seven mutations of
  `src/ohi_source.rs` (no hash check, no size check, converted file before
  original, SHACL loadable, RDFS loadable, no roots filter, no URL tie-break)
  each made its test fail. Against ohi.dev, `install w3c/prov-o@2013` loaded
  1,146 triples (30 classes, 59 properties) from the original Turtle file,
  sha256 `7d203989…2b79a96`.
  Review fixes on landing: an id with a `/` must be a reference, so a URL is
  refused before any request instead of being fetched as release metadata and
  reported as an ohi release, and a release whose file sits outside the
  catalogue or that answers for another ontology is refused; a download longer
  than its metadata says is refused from `Content-Length` or as soon as the
  bytes pass it, and search and metadata responses stop at 8 MiB (a 300 MiB
  answer to a 10-byte file had peaked at 666 MB); the MCP tool, the CLI and
  `batch` take an injectable catalogue and each has a forged-file test that
  fails when that path downloads with `fetch_url`; the result carries
  `ohi.pin`, `license` is a string as for the other sources, ohi titles print
  without control characters, and SECURITY.md and the `community` parameter
  name api.ohi.dev.

- **The front page has a Korean translation, `README.ko.md`, held to the
  English page by the same tests as the Chinese one.** It carries the same 20
  headings, and the three figures are drawn in Korean by the same generators:
  `knowledge-graph.ko.svg` from a live certified run over `ies-core.ttl` (243
  nodes, 420 asserted and 257 derived edges, the forged line refused under
  rdfs11), `hqdm-audit.ko.svg` and `certified-claims.ko.svg`. The hand-drawn
  animation `knowledge-graph.ko.webp` is rendered from its own scene in a
  subset of the OFL font Gaegu, and `hero.js` now sets any Hangul string in the
  hand for the scene's language. The parity, count, caption, figure and
  scene-digest tests that covered `README.zh-CN.md` now loop over both
  translations, and a new test requires each of the three pages to link the
  other two. Each new gate was watched failing first: 9 tests failed with no
  Korean file present, and five mutations (a dropped switcher link, a changed
  count, a changed rule caption, the English WebP in place of the Korean one,
  the English figure on the Korean page) each failed the test written for it.
  The English and Chinese figures regenerate byte-identical from the same run.

- **Every hand-written public theorem in `lean/` is now covered by an axiom
  pin, and a library-module audit covers the theorem constants no pin
  names.** The trust page said 44 hand-written theorems were unpinned; the first
  scan found 88 at the base, pinned across the 19 files that declared them. A
  follow-up measurement of the pins' transitive closure then found 47 more
  hand-written public theorems unpinned at that same base (23 in `Fo`, 17 in
  `Lrat`, 4 in `OOCert`, 2 in `MatCert`, 1 in `Dl`), so 135 were unpinned at the
  base, and all 135 are now pinned; all 681 hand-written public theorems parsed
  out of the source are covered, 0 outside. Each pin is the existing three-line idiom — a `#guard_msgs` expected
  message naming the exact footprint, then `#print axioms` — so a footprint that
  changes fails the build. Every expected footprint was generated from actual
  v4.33.1 output, and a theorem with no axioms pins the exact `does not depend
  on any axioms` wording. That takes `lean/` from 167 anchored pins across 24
  files to 302 across 42, 135 added in total, and no pin is duplicated.

  Pins only reach names somebody typed, so `lean/AxiomAudit.lean` is the belt:
  it reaches every library module under `lean/` except `AxiomAudit.lean` itself
  through its direct imports and their closure — every library root, plus the
  declared roots `Dl` and `Fol` (which re-export the `Dl.All` / `Fol.All`
  aggregator modules) and `OOCert.HornParse`, the last missed by the first
  revision of the audit — walks
  `Environment.constants` for theorem constants declared in a repository library
  module it imports — public or private, so the
  `_private` match equations are included — calls `Lean.collectAxioms`, and
  `throwError`s at elaboration naming the theorem and the axiom when any axiom
  outside `[propext, Classical.choice, Quot.sound]` appears. The ten executable
  entry modules cannot be imported (Lean forbids two root `main` declarations in
  one environment) and are outside this audit. So is `AxiomAudit.lean` itself,
  which its own walk cannot reach. `tests/lean_axiom_audit_coverage_test.rs`
  enforces only the audited set: every library module except the auditor must be
  imported, and every audited module's root must be listed. It is in `defaultTargets`, so bare `lake build` runs it. Measured on
  the tree it ships with: 2,660 theorem constants, `propext` used by 1,068,
  `Classical.choice` by 251, `Quot.sound` by 380, none outside. A deliberately
  introduced `sorry`, and a private one, are both caught (verified, then
  removed).

  The audit found three real holes rather than confirming the claim: `Fo.F_unsat`
  and `Lrat.F₁_unsat`/`F₂_unsat` were proved by `native_decide`, whose axiom on
  v4.33.1 is a per-declaration `<theorem>._native.native_decide.ax_1_1` outside
  the allowlist. The three demos use `decide` now, so the trust base is what the
  page says it is, and the eight comments that named `Lean.ofReduceBool` name
  the measured axiom instead.

  CI now replays every module under `lean/` through `lake env leanchecker`
  (prefix mode, every root in `r4RepoRoots` and the ten executable entry
  modules) in the existing `lean / certificate checker` job, after the build,
  with a 20-minute step timeout; no new job, no new dependency, no change to the
  required-check name. `docs/trusted-computing-base.md`,
  `docs/independent-rechecking.md`, `docs/reasoning-systems-inventory.md`, the
  `lean` job comment and the `Dl`/`Fol` root-module headers now say "wherever a
  pin reaches" and name the audit, instead of claiming a bare `lake build`
  catches a `sorry` anywhere; the pin count (121), theorem-constant count
  (1,178), unpinned count (44), "13 of the 121" import gap and
  `leanprover/lean-action@v1` claims are replaced with measured values. The
  stale "only one of the seventeen clash rules" comment in
  `tests/lean_refutation_test.rs` now says ten of the seventeen are detected and
  can be certified. The refutation layer's own declarations now match the code
  too: `docs/trusted-computing-base.md` gives the real reason the audit walks
  library roots rather than the executable entry modules, and `src/justify.rs`,
  `src/reason.rs`, decision 0003 and a comment in `tests/temporal_scope_test.rs`
  say ten certifiable clash rules rather than `cax-dw` alone.

- **The Rust reasoner now runs `oo-refute` over the refutation it writes.**
  `certificate_dir` used to produce `refutation.tsv` beside `asserted.tsv` and
  `derivations.tsv`, and nothing in `src/` ever called the checker: the report
  said `refutation_written_not_yet_checked`, which was true and is no longer
  the end of the story. The run now finds the binary (`$OO_REFUTE`, then
  `lean/.lake/build/bin/oo-refute`, then `PATH`), checks the pair, and an
  accepting run mints its own word,
  `refutation_accepted_by_this_machines_checker`, and sets
  `checked_by_lean: true`. A rejected or unreadable answer keeps
  `clash_found_by_this_engine` and carries the checker's bytes under
  `checker.stdout`; a machine with no checker reports
  `checker_absent_nothing_was_checked`, which is not a pass. `onto_unpack`
  re-checks a packed `refutation.tsv` with this machine's `oo-refute` and
  refuses the load when it is rejected, and `onto_pack` runs the same check on
  the certificate it is about to ship and bails on a refusal. The engine never
  copies the checker's `unsatisfiable_under_disjointness` or its theorem name
  into an engine field. The certificate vocabulary's stale claim that only
  `cax-dw` was certifiable is corrected throughout: `OOCert.RefuteConditions`
  carries twelve of the seventeen clash rules and the engine detects ten of
  those twelve. Certifiability is per witness for `cls-maxc1`: a zero written
  `owl:maxCardinality 0` (typed `xsd:integer`) is detected and reported with
  `certifiable: false`, but it is not certified, because the checker requires
  the canonical `"0"^^xsd:nonNegativeInteger` spelling.

- **Studio has a Graph view beside the 2D tree and the 3D view** (#415).
  Schema mode draws classes with their subclass and object-property links,
  each class's field codes and a Focus filter. Instances mode shows one
  individual's neighbourhood, groups large sets of the same type and expands a
  group on double-click. It is laid out with cytoscape and cytoscape-dagre,
  both already Studio dependencies.

- **SHACL property paths now translate all seven forms, not only a direct
  IRI and `sh:inversePath`** (#418). Sequence paths (`rdf:List`), `sh:alternativePath`,
  `sh:zeroOrMorePath`, `sh:oneOrMorePath` and `sh:zeroOrOnePath` become SPARQL
  1.1 property paths with the parentheses their precedence needs, instead of
  being skipped and turning the whole report into `conforms: null`. A path
  node is resolved by the predicate it carries, so a named IRI carrying
  `sh:zeroOrMorePath` is read as that path and not as an edge named after the
  node (#205); a node that is both an `rdf:List` head and carries
  `sh:inversePath` is read as the sequence the W3C `path-strange` cases
  expect. Cyclic lists and self-referencing nodes are refused with the reason
  in `skipped_constraints` rather than followed. The RDF report writes the
  full path structure (`sh:alternativePath` lists, repetition blank nodes,
  `sh:inversePath` under a sequence) rather than only the inverse form. On the
  W3C SHACL suite the gated column rises from PASS 62 / FAIL 15 / UNDETERMINED
  43 to PASS 73 / FAIL 13 / UNDETERMINED 34, and the full-tuple column from
  PASS 54 / FAIL 23 / UNDETERMINED 43 to PASS 65 / FAIL 21 / UNDETERMINED 34,
  of 120; the eleven `core/path` cases all move to PASS. A standalone
  `sh:PropertyShape` carrying `sh:targetClass` is now discovered as a target
  as well.

- **`serve-http` can accept Host names other than localhost on `/mcp`.**
  rmcp's Host check, which blocks DNS rebinding, has refused every `Host`
  header except `localhost`, `127.0.0.1` and `::1` with 403 since rmcp 1.4.
  So a server bound to `0.0.0.0` and reached by its LAN address, a container
  name, or a public name behind the reverse proxy SECURITY.md recommends
  could not serve MCP at all, and there was no setting to change that.
  `[http] allowed_hosts`, `OPEN_ONTOLOGIES_HTTP_ALLOWED_HOSTS`
  (comma-separated) and `--allowed-host` (repeatable) add names to the
  loopback three rather than replacing them, so the Studio and local probes
  keep working. A bare name matches any port, `host:port` one port, and
  `"*"` turns the check off. At startup `serve-http` prints the list it
  enforces, and warns when it binds a non-loopback address with no extra
  name set. `/api` and `/health` never had the check and still do not.

- **An exception to a disjointness can be declared and compiled away, so
  every tool reads one classical ontology** (#347). `exc:exceptFor E` on the
  reified `owl:disjointWith` axiom (`exc:` is
  `https://open-ontologies.org/exceptions#`), in either direction, names the
  classes the disjointness should not reach. `compile-exceptions FILE --out
  COMPILED` (CLI; without `--out` it is a dry run), `compile-exceptions` in
  `batch` and `onto_compile_exceptions` (MCP, the loaded store in place)
  rewrite each annotated `X ⊥ Y` over the asserted hierarchy of named classes
  under one reading: a class under X and a class under Y stay compatible
  exactly when an exception, or a class below one, is told-below both. `X ⊥ Y`
  is removed; with Z the exceptions, what is below them and all their
  ancestors, `S ⊥ Y` is emitted for every S under X outside Z, `T ⊥ X` for
  every T under Y outside Z, and `a ⊥ b` for each most general pair inside Z
  with nothing licensed below both (two exceptions under different
  intermediate classes keep those intermediates apart). On the issue's
  example `Houseboat` and its subclass become satisfiable to the owl-dl
  tableau, `FloatingRestaurant` (under both, not an exception) stays
  unsatisfiable, and `Car ⊓ Building` is still unsatisfiable. An exception not under both sides is rejected by name
  (`exception_not_under_both`). The cost is in the report:
  `exempted_classes`, with `exempted_beyond_the_exceptions` naming those that
  are not exceptions (here `Vehicle` and `Building`, so an individual typed
  only as both is no longer a contradiction). The axiom becomes a record
  (`exc:compiledDisjointWith`, an annotation property) rather than a dangling
  reification, a re-run adds pairs for new subclasses and never retracts one,
  and a run over a compiled graph changes nothing. `defects` on an uncompiled
  store still reports the exception as an error, as every reasoner still
  does, and marks the row `declared_exception: true` with a hint naming the
  compile; `declared_exceptions` counts them. The issue's defeasible
  semantics is not built, for four reasons given in decision 0019.

- **`repair` returns the cheapest set of asserted axioms whose removal makes
  every class coherent, and says what checked each half of that** (#346).
  `defects` said that a class could have no instances and `onto_justify` said
  which axioms were responsible; nothing said which to drop. `repair`
  (CLI), `onto_repair` (MCP) and `repair` (`batch`) read per-axiom weights
  from `owl:Axiom` reifications (`--weight-property`, `--default-weight`, 1 by
  default) and return the dropped axioms with the conflicts each one hits, the
  total weight, the classes made coherent, `optimal` with its basis, a
  `lower_bound`, and `--out` writes the repaired Turtle. Coherence is judged in
  the atomic named-class fragment `defects` judges (`subClassOf`,
  `disjointWith`, and `equivalentClass` as one axiom with two edges, between
  IRIs), plus a class disjoint with itself; every other triple is counted by
  bucket under `scope` and never read. The search is the implicit hitting set
  loop of Davies and Bacchus (CP 2011): a hitting set of the conflicts
  collected so far is removed and the fragment re-checked, greedy in the
  intermediate rounds and exact (branch and bound) once a greedy repair is
  coherent, and an exact repair that comes out coherent is optimal by
  monotonicity; it does not enumerate every MinA first. `--weights
  probability` minimises the summed log-odds of what is dropped, the most
  probable coherent subset under independence, because summing raw
  probabilities is not: conflicts `{a=0.6, c=0.9}` and `{b=0.6, c=0.9}` drop
  `c` under `cost` and `a` and `b` under `probability`, and both are pinned.
  `p = 1` is hard and a conflict of hard axioms is reported `unrepairable`;
  `p <= 0.5` is dropped at no cost with that reason. Conflicts are re-run,
  coherence is re-run (and the `--out` file is read back through `defects`),
  and with `--certificate-dir` optimality is written as CNF (one clause per
  conflict, the cost bound as a reduced BDD), refuted by picosat and checked by
  `oo-lrat` under `Lrat.unsat_of_check`; without either tool the status is
  `undetermined`, never `refuted`. `max_nodes` and `max_rounds` bound the
  search and name themselves when they fire. The `lean` CI job now installs
  Ubuntu's `picosat` and runs `repair_certificate_test` strictly against its
  `picosat.trace` build.
- **A plan says whether the change breaks the ontology, and scores it `high`
  when it does** (#336, reported by @jpsanchezcalypso). `risk_score` came from
  removal counts alone, so a change that made a named class unsatisfiable (R1:
  `Manager ⊑ Person ⊑ Agent`, `Manager ⊥ Agent`) or the ABox inconsistent (R2:
  `Machine ⊥ Person`, `alice a Machine` where `alice a Person`) removed nothing
  and scored `low`. `plan`, `batch` `plan` and `onto_plan` now carry a `logic`
  block through one function (`Planner::plan_with`): `new_defects`, the
  `defects` findings the store did not have, and `abox_consistent`, the owl-dl
  tableaux on the proposed graph under the `[reasoner]` budget, with
  `abox_consistent_before` for the store when the proposed graph is
  inconsistent. A new error- or warning-severity defect, or an inconsistency
  the store was not proven to have, sets `risk_score` to `high`, and the new
  `risk_reasons` says why. A check that ran out of budget, or a graph using a
  construct the tableaux does not model, reports `abox_consistent: null` with
  the reason, never `true`. On by default; `--no-logic-check` (CLI, `batch`) or
  `check_logic: false` (`onto_plan`) skips it and the block says
  `not_checked`. `apply` is unchanged and does not gate on the verdict, and the
  exit code of `plan` is unchanged (1 on an error only), as it already was for
  a `high` score from removals; `docs/lifecycle.md` says so. R1 and R2 now plan
  `high` on all four entry points; the benign control stays `low`.
- **`defects` says how many classes are affected, and its 50-a-kind listing
  can be lifted** (#341). `defect_count` counts findings, one per query row,
  and for `inherited_disjoint` a row is a (class, disjoint pair), so a class
  under two disjoint pairs counted twice and the headline ran higher than the
  reasoner's list of unsatisfiable classes with nothing saying why. The report
  now carries `affected_classes` and `affected_properties` (distinct subjects)
  beside it, and `kind_counts` gives `findings` and the affected count for each
  of the eight kinds. `defects --limit N` on the CLI and `limit` on
  `onto_defects` set the per-kind listing bound (default 50, `0` lists every
  row), and `truncated` names a kind only when the bound in force cut it. On
  the issue's reproduction: `defect_count` 2, `affected_classes` 1; with 80
  classes under one disjoint pair, `--limit 0` lists all 80.
- **`onto_convert`, the CLI `convert` and `batch` `convert` write OWL 2
  functional syntax (`--to ofn`)** (requested by @noahgift in #322). #311 gave
  the engine an OFN reader and no writer, so handing an ontology to the OWL
  API, ELK, HermiT, Protégé or ROBOT meant converting through another tool, and
  the reader had no round-trip test. `src/ofn_writer.rs` recognises exactly the
  image of the reader's W3C mapping (Table 1, Table 2, Section 2.3) and writes
  one axiom per line, declarations first, each group in byte order, with the
  document's own prefixes. Anonymous expressions are written inline; the only
  printed blank-node labels are anonymous individuals, labelled by RDFC-1.0
  over their blank-node components, so two runs are byte-identical. Every
  triple that maps back to no axiom (an unrecognised blank-node structure, a
  malformed `rdf:List`, `rdf:type rdf:Property`, an OWL 1 `owl:distinctMembers`,
  an `xsd:integer` cardinality the reader would retype) is named and counted in
  `constructs_not_exported` with the reason, never dropped, and a shared
  anonymous expression, which OFN can only write twice, is listed under
  `constructs_not_round_trippable`. MEASURED: `ofn::parse(write_ofn(G))` is
  RDFC-isomorphic to `G`, two parses write identical bytes, and writing the
  re-read graph gives the same bytes again, on `tests/fixtures/ofn/all_constructs.ofn`,
  17 targeted documents, and 1,550 of 1,550 ORE 2015 pool files of up to 10 MB
  that the reader accepts (5 of the 1,555 are refused by the reader; the 363
  larger files were not run). Conversion reads the document without a store,
  because the store retypes `xsd:nonNegativeInteger` as `xsd:integer`.
- **`onto_shacl` and `shacl` write a W3C `sh:ValidationReport` graph**
  (#318, reported by @noahgift). `report_format: "turtle" | "ntriples"`
  (`--report-format` on the CLI) returns the report as RDF, carrying
  `sh:conforms` and, per result, `sh:focusNode`, `sh:resultPath`, `sh:value`,
  `sh:sourceShape`, `sh:sourceConstraintComponent`, `sh:resultSeverity` and
  `sh:resultMessage`; a custom severity IRI and a language-tagged `sh:message`
  are written as declared. An undetermined run (`conforms: null`) is written
  `sh:conforms false` plus `oo:undetermined true` and its reason, never
  `sh:conforms true`, and keeps the results it found. The CLI exit code is
  still taken from the verdict (0, 1, 2) in every format. JSON stays the
  default and is unchanged apart from `value`. Measured against the W3C suite:
  48 of the 56 `core/` cases that pass today produce a report matching the
  expected one after RDFC-1.0 canonicalisation; the 8 that differ are named in
  `tests/shacl_validation_report_w3c_test.rs` with their causes, which include
  an `sh:or` false negative on IRI and ill-typed values.

- **`reason --phase-timeout-ms` and `--classify-timeout-ms`** (#339). They set
  the two `owl-dl` wall clocks for one run, in milliseconds, with `0` meaning
  no limit, as in `config.toml`. The precedence is the flag, then `[reasoner]`
  in `<data-dir>/config.toml`, then the default (10 000 and 180 000). No
  environment variable sets either clock. The `budget` block reports the
  values in force. A daemon fixes its clocks when it starts, and it serves
  every client from one process. For that reason a `reason` that carries
  either flag is never proxied. While a daemon is up, the command exits 1 and
  names `--no-connect`, because a local run would read a different store from
  the graph the daemon holds. In memory mode, that local store is empty.

### Security

- **A web page can no longer drive a `serve-http` that has no token**
  ([GHSA-4rr5-47cj-4j9c](https://github.com/fabio-rovai/open-ontologies/security/advisories/GHSA-4rr5-47cj-4j9c)). The
  router answered every origin with `Access-Control-Allow-Origin: *`, and a
  loopback bind does not keep out a page open in the operator's own browser.
  Any site the operator visited could read every loaded graph, change it, and
  make `/api/save` write the serialised graph to any path the operator can
  write. `/api` also skipped the Host check rmcp applies to `/mcp`, so a
  DNS-rebinding page reached it under its own name. Without a token, CORS now
  answers only the Studio's origins (`tauri://localhost`,
  `http(s)://tauri.localhost`, and the dev server on port 1420), any other
  `Origin` gets 403 before a handler runs (a text/plain POST to `/api/batch`
  needs no preflight, so the refusal is what stops it), and `/api` checks
  Host against the list `/mcp` uses. With a token set, the token is the check
  and any origin may present it, so the Obsidian plugin is unaffected.
  `tests/serve_http_browser_origin_test.rs` replays the report against a live
  server; on the previous code it fails on the granted preflight and on the
  foreign Host. Reported privately by security researchers at Johns Hopkins
  University.

- **The dependencies clear the four advisories the daily audit reported.**
  calamine 0.39 (RUSTSEC-2026-0628: a crafted `.xls`, `.xlsb` or `.ods`
  file made the spreadsheet reader panic or allocate without bound),
  serde_json 1.0.157 (RUSTSEC-2026-0649, -0650, -0659) and url 2.5.9
  (RUSTSEC-2026-0592). `ingest` reads XLSX through calamine.

### Fixed

- **SHACL-SPARQL pre-binding is visible inside nested groups, for blank
  nodes as for IRIs.** Pre-binding is substitution into the parsed query
  (`PreparedQuery::substitute_variable`), for `$this`, `$shapesGraph`,
  `$currentShape` and a custom component's parameters. Upstream Oxigraph
  planned a substituted query as if nothing were bound, so
  `{ FILTER(bound($this)) }` folded to an empty group, and it refused a
  variable the query did not project, such as `$currentShape` or a parameter
  an ASK reads only in a `FILTER`. The pinned fork plans from the substituted
  variables and projects such a variable for the evaluation. `$shapesGraph`
  names a graph of a temporary store that carries the shapes triples beside
  the scoped data. `pre-binding-003`, `pre-binding-004`, `pre-binding-005` and
  `shapesGraph-001` now PASS: the W3C suite moves from 80 PASS / 5 FAIL to
  84 PASS / 1 FAIL. The one FAIL, `unsupported-sparql-002`, is a forbidden
  `VALUES ?any { true }` that should report `sht:Failure` instead of being
  evaluated, in the unsupported-SPARQL group this change does not address.

- **Blank nodes and three more defects in the pre-binding above, before
  release** (#495, #496, #497). For a while the validator wrote IRI terms into
  the query text as `VALUES` clauses and substituted blank focus nodes only.
  A blank focus node then passed a constraint that tests `$this` in a nested
  group (#495). A blank `$currentShape`, a blank focus node or parameter value
  in a custom component, and a comment between a group's brace and a
  sub-SELECT each made the query unparseable, and the constraint was skipped
  with a bare parse error (#497). Every focus node paid its own parse, and
  every constraint that read `$shapesGraph` copied the whole in-scope store
  (#496). Every term is now substituted, so a constraint is parsed once, and
  the shapes-graph store is built once per run, in one transaction.

- **A routine `cargo update` no longer breaks the build** (#494). The
  Oxigraph fork declared md-5, sha1 and sha2 each as `">=0.10,<0.12"`, so
  updating an unrelated crate moved sha2 to 0.11 while md-5 stayed on 0.10,
  and spareval failed with E0277. The fork now puts all three on 0.11, which
  its own lock already used, and which is the sha2 `rmcp` already pulls in.

- **Five defects in the SHACL work above, found in review before release.**
  A custom component's parameters were bound at the query's first brace only,
  so a `FILTER` on `$lo` or `$hi` inside a `UNION` branch saw them unbound and
  the run answered `conforms: true` over out-of-range values; they now reach
  every group that names them. An apostrophe inside an IRI reference
  (`<http://ex.org/o'brien>`) ended the IRI, the rest of the query read as a
  string, and no `VALUES ?this` was injected, so a `FILTER NOT EXISTS`
  constraint passed a violating node. `MINUS` after a `<` comparison was not
  refused, and with `$this` injected it removed the focus node's own solution.
  A group opening with a multi-byte character (`{ ?名前 ...`) panicked: the CLI
  exited 101 and a `serve` tool call never answered. And a property shape that
  reaches itself through `sh:property` was followed to the depth bound, which
  took 145 s on 1,000 nodes; it is now recorded as a recursive shape where it
  repeats.

- **SHACL-SPARQL no longer answers `conforms: true` over data it did not
  read.** Three paths in the pre-binding work above could report a false
  clean. The temporary store that carries the shapes graph copied the scope's
  quads but never the scope's query dataset, so an unguarded pattern in it
  read only its default graph and data held in a named graph (a TriG or
  N-Quads source, or a temporal snapshot) disappeared; the store is now built
  once per constraint from `GraphStore::scoped_quads` and evaluated through
  `GraphStore::sparql_select_scoped_on`, which applies the `ReadScope` dataset
  to it and adds the shapes graph as an AVAILABLE named graph only — never to
  the default union, so shapes triples cannot leak into a data pattern. The
  group scanner treated every `<` as the start of an IRI reference, so a
  comparison such as `FILTER (?o < 5)` swallowed the rest of the group,
  `VALUES ?this` was never injected, and a query that named `$this` only in a
  filter returned no rows; `<` is now an IRI only when a well-formed IRIREF
  follows. And a single blank node in a shape's focus set sent every focus
  node down the substitution path, where `$shapesGraph` was never built;
  routing is now per focus node. A result row always carries the focus node,
  so `{$this}` in `sh:message` expands even when the WHERE clause never names
  it. The scanner, brace matcher and variable detector now share one lexer, so
  `?this` and `$this` — one variable in SPARQL — are both recognised, and a
  name inside a string, IRI or comment is not.

- **SHACL-SPARQL custom constraint components are evaluated.** A component is
  any `rdfs:subClassOf* sh:ConstraintComponent`; its `sh:parameter` paths name
  the variables (`ex:lang` becomes `$lang`), and `sh:optional true` makes a
  parameter optional. A node shape's `sh:validator` ASK runs once per focus
  node and a false answer is a violation; a property shape's
  `sh:propertyValidator` SELECT runs once per focus node and every row is a
  result with `$this` as the focus, `$PATH` substituted through the parsed
  query, and `?value` as the value. `optional-001`,
  `propertyValidator-select-001` and `validator-001` now PASS, so the
  12-case `sparql/component` group moves from 77 PASS / 9 FAIL to 80 PASS /
  5 FAIL. The whole-stack column is FAIL 11 → 5 and UNDETERMINED 34 → 35,
  because `sparql/pre-binding/unsupported-sparql-006` is now correctly
  undetermined rather than a wrong FAIL answer. The pass walks a target
  shape's direct `sh:property` shapes only: a custom component on a nested
  property shape (depth ≥ 2) is still not evaluated, and that is now recorded
  in `skipped_constraints` — naming the parameter — instead of passing
  silently.

- **SHACL: a property shape's nested `sh:property` is evaluated, not silently
  skipped.** `core/property/property-001` and
  `core/validation-reports/shared` answered `conforms: true` with an empty
  `skipped_constraints` because the property loop never walked a property
  shape's own `sh:property`. The nested shape's value nodes are now its focus
  nodes, and nested `sh:class` results carry the nested shape's focus, path,
  value and source shape (preserving the W3C multiset: two root nodes that
  reach the same value produce two results). Any other nested constraint is
  named in `skipped_constraints` and forces `conforms: null`, and a chain
  deeper than 8 is recorded rather than followed. On the W3C SHACL suite this
  moves 75 PASS / 11 FAIL to 77 PASS / 9 FAIL; the remaining 9 failures are
  the custom-component, pre-binding and unsupported-SPARQL groups.

- Lite SHACL, vocabulary checks, stats and lint now include named graphs
  (#475).

- The `--storage-mode` flag takes precedence over
  `OPEN_ONTOLOGIES_STORAGE_MODE` in both server modes (#476).

- File-backed MCP loads now inherit the server auto-refresh setting when
  the load does not specify an override (#477).

- **A built Studio app starts its engine on a machine other than the one that
  built it** (#463). The app looked for the engine only at paths fixed at
  compile time. It now looks beside its own executable first, which is where
  `tauri build` puts it.

- **Studio's chat runs the tools for a request to act and for every slash
  command** (#470). Only a request to build or sketch an ontology reached the
  tools. Everything else was answered from the loaded graph with no tools, so
  "install prov-o from the marketplace" never called `onto_marketplace`, and
  `/validate`, `/reason`, `/enforce`, `/query`, `/stats`, `/save` and
  `/expand` got an answer about the graph instead of running. A message now
  goes to the agent loop, with tools, when it starts with a verb that names an
  engine action (`run`, `validate`, `install`, `search` and eleven others, in
  the agent's `routing.ts`) or names a tool or the marketplace; questions stay
  on question answering. The verb is read before the build test, so `/expand`
  with a topic that contains a build word, such as "buildings", no longer
  starts a build workflow, which clears the graph first. A command typed and
  sent as is (`/validate`) is replaced by the prompt that picking it fills in.
  `onto_marketplace` joins `MUTATION_TOOLS` in the agent and in `useChat.ts`,
  so the tree and the status bar reload after an install. The new
  `slash-commands.test.ts` sends every slash command's prompt through the
  agent's rule, and `routing.test.ts` covers free text and questions; 30 of
  the new tests fail without the fix.

- **Studio's chat works with hosted OpenAI-compatible APIs such as Gemini.**
  The OpenAI-compatible provider sent `chat_template_kwargs` with every
  request. Only Qwen-family servers read it, and Gemini's endpoint refuses any
  request that carries it with HTTP 400 ("Unknown name chat_template_kwargs"),
  so the chat failed on the first message. The key is now sent only when the
  base URL's host is `localhost`, `127.0.0.1` or `[::1]`, where those servers
  run. `openai-provider.test.ts` checks both cases; the hosted case fails
  without the fix. The rebuilt `dist/index.js` also drops `displayModel`,
  which the source lost in 8d2a60b.

- **A Studio panel that calls the engine before the MCP session is open
  retries instead of showing an error.** The engine answers such a call with
  "Bad Request: Session ID is required", and `mcp-client.ts` only retried on
  "Session not found", so the Findings panel showed "Failed to parse response:
  Bad Request: Session ID is required" at startup. Both messages now open a
  session and repeat the call. A new test in `mcp-client.test.ts` fails
  without the fix.

- **A lock covers the locked term's own statements, not only its removal**
  (#464). `plan` built `locked_violations` from the removed classes and
  properties alone, so a locked `ex:A` could keep its name and take a
  different `rdfs:subClassOf` parent and a different `rdfs:comment` with no
  violation, risk `low`, and `apply safe` wrote the change. `plan` now lists,
  under a new `locked_changes` key, every locked IRI the change keeps whose
  statements it alters, with the statements (those with the locked IRI as
  subject) that the change removes and adds; a non-empty `locked_changes`
  raises the risk to at least `medium` and adds a `risk_reasons` line.
  `locked_violations` still means removal, and a removed locked IRI is not
  listed twice. A blank-node object, such as a restriction on the locked
  class, is compared by the structure it heads, so restating it is no change
  and a new filler is one; statements that only mention the locked IRI as
  object or predicate are other terms' statements and are not covered. `apply`
  reads the locks at apply time and refuses a locked change in every mode but
  `force`, exactly as it refuses a locked removal: `ok: false`, `blocked:
  true`, `locked_changes`, `exit_code: 1` and a message naming the IRI and each
  statement; `force` lists what it overrode under `overrode_locked_changes`.
  The CLI, `batch`, the MCP tools and the human-readable output carry it. The
  regression tests (the issue's case through the library, the CLI batch and
  the MCP handlers, plus the rendering) were run on the unfixed code and seen
  failing first: no `locked_changes` key, and `apply safe` returned `ok: true`
  with three triples deleted and three inserted.

- **Batch reports failed reasoning and SHACL verdicts through its exit code**
  (#457). Local and daemon-backed runs exit 1 on a reported clash or SHACL
  violation and 2 when SHACL conformance is undetermined. The batch still
  runs subsequent commands after a finding. An `enforce` with an
  error-severity violation now fails a batch too, through the same
  `output::enforce_exit_code` the standalone gate uses.

- **`apply` refuses a plan that removes a locked IRI** (#455). `plan` listed
  the lock under `locked_violations` and `apply safe` removed the class
  anyway, so a lock was a report and never a gate. Apply now reads the locks
  at apply time (a lock taken after the plan holds too) and, in every mode
  but `force`, returns `ok: false`, `blocked: true`, the `locked_violations`
  and `exit_code: 1`; the CLI exits 1. `force` stays the stated override and
  lists what it overrode under `overrode_locks`.

- **`enforce generic` reports structural faults as errors, and an unknown pack
  is refused** (#456). Two rules join the pack at `error` severity, so the
  documented exit 1 fires: an `rdfs:subClassOf` cycle (OOPS! P06) and a
  superclass never declared as `owl:Class` or `rdfs:Class`. The CLI and
  `batch` reason into the default graph, where an inference cannot be told
  from an assertion, so the cycle check merges classes joined by
  `owl:equivalentClass` (transitively) before looking for strongly connected
  sets: an equivalence, and the mutual subclass triples scm-eqc1 and rdfs11
  write for it, is not reported, and a cycle that goes beyond one is. A pack
  name that is neither built in nor carries a stored custom rule used to
  return `total_rules: 0, compliance: 1.0`; it is an error now.

- **An identity carries every statement: `eq-trans`, `eq-rep-s`, `eq-rep-p` and
  `eq-rep-o` run under `owl-rl`** (#454, second part). They were a recorded
  exclusion, on the argument that the corpus asserted no `owl:sameAs`. A user's
  graph did: `owl-rl` closed `a sameAs c, c sameAs b` without `a sameAs b`,
  carried no statement across an identity, and so missed the `cax-dw` clash an
  identity between members of two disjoint classes is. Each conclusion is a
  certificate line under its own W3C name, premises in the W3C order. No new
  semantic condition was needed: every checker already reads `owl:sameAs` as
  identity of denotation, and each of the four is proved from it in all three
  kernels (Lean `oo-cert` and `oo-horn`, Isabelle with its export regenerated,
  Rocq). No `x owl:sameAs x` is concluded (`eq-ref` stays out), no statement is
  carried onto a literal subject or a literal or blank predicate, and a graph
  with no `owl:sameAs` pays nothing. The incremental reasoner hands any
  identity, in the delta or in the store, to the full one rather than computing
  a different closure. The rule table is 33 of OWL 2 RL's 78 rules (was 29) and
  the built-in Horn table 31 rows (was 27), with the four after `eq-sym`, so
  builtin indices from `scm-eqc1` on moved up by four. Decision 0020 records
  the reversal.

- **The four OWL 2 RL clash rules that read an RDF list are detected** (#454,
  first part). `cax-adc` (`owl:AllDisjointClasses`), `prp-adp`
  (`owl:AllDisjointProperties`), `eq-diff2` and `eq-diff3` (`owl:AllDifferent`
  with `owl:members` or `owl:distinctMembers`) were in
  `CLASH_RULES_NOT_DETECTED`, so a graph that contradicted them reported no
  `inconsistency` while the pairwise spelling of the same axiom was caught.
  `find_clashes` reads the list now: one clash per unordered pair, premises in
  the W3C order, and a malformed or cyclic list supports none. They stay
  uncertifiable, because the refutation step format carries no list, and each
  clash says `certifiable: false`. Fourteen of the seventeen rules that
  conclude `false` are looked for, not ten; the reports that state the figure
  derive it from the constant now (`reason::clash_coverage_words`), and the
  DLP boundary report sees the list-shaped axioms. The second part of #454,
  `eq-trans` and `eq-rep-s`/`eq-rep-o`, is a recorded exclusion
  (`src/reason.rs`, `reason_incremental.rs`,
  `the_rules_that_were_left_out_stay_out`) and is not changed here.

- **An `sh:sparql` result carries the severity its shape declares** (#452).
  Only `sh:severity` on the `sh:sparql` constraint node was read, so a shape
  declared `sh:Warning` or `sh:Info` reported its query's results as
  `"Violation"`, and the Turtle report wrote `sh:resultSeverity sh:Violation`.
  SHACL 2.1.5 makes the result's severity the shape's `sh:severity`, with
  `sh:Violation` only when the shape has none. The shape is the one carrying
  `sh:sparql`, so a property shape reached through `sh:property` reports its
  own severity, not its parent's. `sh:severity` on the constraint node is
  still read and still wins when both are present.

- **The Lean kernel replay and the axiom audit cover what the docs say they
  cover** (review follow-up to #451). The CI `leanchecker` step ran `--fresh`
  on `OOCert`, `Shacl.All`, `Dl` and `Fol`; `--fresh` takes one module per
  run, and those four do not import `OOCert.Refute` (behind `oo-refute`),
  `OOCert.HornParse` (`oo-horn`), `Lrat` (`oo-lrat`), `Fo` (`oo-resolution`),
  `MatCert`, `SelfId` or `Institution`: 25 of the 70 library modules, holding
  108 of the 302 pinned theorems. The step now names
  every root and the ten executable entry modules in prefix mode, so every
  module under `lean/` is replayed: 171 s on a laptop, against 6m59s for the
  four. `AxiomAudit` walked theorems only, so `def x : Nat := sorry` reached by
  no theorem built green; it now walks definitions and `opaque` constants too
  (3,051 on this tree, none outside the three axioms), and the theorem figures
  are unchanged. The coverage test blanked `/--/` as a complete comment, so an
  import written inside a doc comment counted as imported; Lean ends the header
  at a doc comment, and so does the test now. A new test fails if `AxiomAudit`
  leaves `defaultTargets`, the allowlist changes, or the CI replay drops a root
  or an entry module or gains `--fresh`. `docs/trusted-computing-base.md` no
  longer calls the hole latent: the three `native_decide` demo theorems made it
  live. `docs/lean-certificates.md` again lists node merging and cardinality
  bounds above zero as outside the refutation format.

- **An `sh:sparql` constraint under `sh:property` is evaluated, and a node
  shape's `$PATH` query is refused** (#447, #448). The `sh:sparql` pass walked
  only shapes with targets of their own, so a constraint on a property shape
  reached through `sh:property` never ran and was not listed as skipped: the
  report said `conforms: true` where pyshacl reports a violation. It now runs
  over the parent's focus nodes with the property shape's `sh:path` standing
  for `$PATH`, and the result names the property shape as `source_shape`. A
  node shape has no path, so `$PATH` in its query matched every predicate of
  the focus node; that constraint is now refused with `conforms: null` and a
  reason.

- **The OAEI hybrid benchmark calls a model that exists, and gives it class
  names** (#445, #446). `benchmark/oaei/run_oaei_llm_benchmark.py` called
  `claude-sonnet-4-20250514`, retired on 15 June 2026, and `llm_adjudicate`
  caught the 404 and printed `[LLM ERROR]`, so the run finished with no LLM
  matches in its "hybrid" score. It now calls `claude-sonnet-5-5` with
  `thinking: {"type": "between_tools"}` and reads the reply from its text
  blocks (from @leninworld). The label maps it puts in the prompt were always
  empty, because the loops read `row["class"]` from a query that selects `?c`;
  they now read `?c` and take the literal's lexical value, so a tagged label
  is `aorta`, not `aorta"@en`. No new benchmark score is claimed.

- **`lint` reports a property with no `rdfs:range`** (#444). The CLI help and
  the `onto_lint` description promised range checks, but the lint ran a
  missing-domain query and no missing-range one, so a property without a range
  passed in silence. Every `owl:ObjectProperty` or `owl:DatatypeProperty` with
  no `rdfs:range` is now an `info`-level `missing_range` issue, like
  `missing_domain`; the Python lite engine already reported it. On IES Common
  the lint goes from 19 issues to 81 (19 `missing_domain`, 62 `missing_range`,
  all `info`), and `docs/ies-ecosystem.md` says so.

- **`stats` no longer counts datatypes as classes** (#443). The class count
  takes every `rdfs:range` object as an implicit class, so a datatype property's
  `rdfs:range xsd:decimal` added `xsd:decimal`: the repro declares 2 classes and
  was reported with 4. XSD datatypes, the RDF datatypes (`rdf:langString`,
  `rdf:HTML` and the rest) and anything declared `rdfs:Datatype` are now left
  out; an object property's undeclared IRI range still counts as an implicit
  class.

- **A locality module keeps the axioms of a reserved class the ontology uses
  as a class** (#442). `x rdf:type rdf:Property` is read as a declaration and
  builtins never enter the working signature, so `ex:Prop owl:equivalentClass
  rdf:Property` looked `⊥`-local and was dropped, while the rule table carries
  the type assertion through it to every superclass of `ex:Prop`. The module's
  own verification reported the loss: two conclusions over the signature
  (`ex:hasPhone rdf:type ex:Abstract`, `rdf:Property rdfs:subClassOf
  ex:Abstract`). schema.org is built this way. A declaration type that appears
  in a `subClassOf`, `equivalentClass` or `disjointWith` axiom is now in the
  working signature from the start, as verification already assumed for every
  builtin, and the report lists it under `reserved_classes_in_signature`. The
  repro loses nothing under `star`, `bottom` and `top`; an ontology that only
  declares with these types is extracted as before.

- **Studio's Graph view draws ontologies written in plain RDFS** (#440). The
  schema queries asked for `owl:Class` and for properties typed
  `owl:ObjectProperty` or `owl:DatatypeProperty`, so a vocabulary declaring
  `rdfs:Class` and `rdf:Property` loaded and drew nothing ("No classes in the
  store."), and the instance search and the tree's individuals list found
  nobody. Both class types are classes now, datatypes excepted, and an
  `rdf:Property` is a property (annotation properties excepted): an OWL type
  still decides its kind, otherwise it links two cards when its range is a
  class and is a field on its domain when it is not. The queries moved to
  `studio/src/lib/graph-queries.json`, which the component imports and
  `tests/studio_graph_queries_test.rs` runs through the engine over the issue's
  repro, since CI only type-checks the Studio.

- **`serve-http --port 0` reports the port it bound, and the HTTP tests no
  longer race a sibling test's fork for their port.** The startup line printed
  the port asked for, so with `--port 0` it said `:0`. It now prints the port
  the OS picked. `api_error_json_test` and `query_human_output_test` reserved a
  port by binding and dropping a listener, then polled with a TCP connect. A
  sibling test that forked while the reservation was open passed the listening
  socket to its child, the poll connected to that copy, and the first request
  was refused or reset, or the server could not bind at all. Main failed this
  way once on CI (1ba7ecf8) and 42 times in 2,000 runs on Linux. Both tests now
  start `serve-http --port 0` through `tests/common::spawn_serve_http`, which
  reads the address from the server's own startup line: 2,000 of 2,000 runs
  pass.

- **No label on the front-page figure sits on a node, an arrow or the panel
  border** (#436). Labels in `docs/assets/knowledge-graph.py` were checked
  against other labels only, so the unasked-question badge ran through a row of
  classes, the forged-line badge and the 無 glyph sat on nodes, three labels
  crossed the ontology panel's border and the provers' dotted curves cut through
  `problem.tsv`, while every test passed. Placement now goes through one `fits`
  check (labels, node discs, pipeline arrows, the forged and unasked lines, the
  panel edge); a badge with no clear candidate searches outward (the two beat badges in
  the panel then get a leader back to their line), and the generator refuses to
  draw if nothing fits. The canvas is
  1200 x 830 (was 1100 x 780) so the panel has room, the forged line is marked
  with a capsule instead of a circle that took in its neighbours, and
  `no_label_sits_on_a_node_an_arrow_or_the_panel_edge` checks both languages
  (30 violations on the old English figure, 0 now).

- **`$PATH` is substituted through the parsed SPARQL query, not by scanning
  its text.** A character scan could not tell a `$PATH` in a long string
  literal or an IRI from one in a predicate position, nor a `<` comparison
  from the start of an IRIREF. A SPARQL long string (`"""..."""` or
  `'''...'''`) was read as an empty short literal followed by more text, so a
  `$PATH` inside it was rewritten and could flip a FILTER's truth value: a
  shape that must report one violation came back `conforms: true` with none.
  `FILTER(0<.5)` made the scanner search for a `>` to the end of the query and
  skip every later `$PATH`, so `$this $PATH ?value` ran as an ordinary
  variable and reported values from unrelated predicates; a valid IRIREF such
  as `<.5-foo#frag>` could lose the text after its `#` the same way, and
  rewriting `<5+$PATH>` inside the IRI turned a constraint into a skipped one.
  The query is now parsed with `spargebra` and every triple pattern whose
  predicate is the variable `PATH` becomes a property-path pattern carrying
  the shape's path. String literals, IRIREFs, comments and comparison
  operators are left to the grammar, and a query that cannot be parsed is run
  as written rather than half-rewritten. `PATH` outside a triple pattern's
  predicate position is left as an ordinary variable, which is all
  SHACL-SPARQL 5.3 substitutes. All these cases are pinned in
  `tests/shacl_test.rs`.

- **The W3C SHACL suite's two columns now agree: every one of the 120 gated
  cases that passes on `sh:conforms` also passes on its full result tuple.**
  The gated column compared the expected verdict and the SET of `(focus node,
  source shape, component)` triples; the full-tuple column compared the same
  verdict plus the whole multiset of `(focus node, result path, value, source
  shape, component, severity)`. Eight cases passed the gated column and failed
  the full tuple; the ninth case counted by the more lenient partial-compliance
  rule, `sparql/property/sparql-001`, failed the gated column only on its
  results. So the engine was certified correct about nine cases whose results
  it reported wrongly. Five defects, each fixed against the clause that states
  it, none of them special-cased on a test id:

  `sh:node`, `sh:lessThan` and `sh:lessThanOrEquals` reported which nodes
  failed but not which value node did (SHACL 4.5.3, 4.5.4 and 4.7.1). They now
  project the value node. `sh:lessThan`/`sh:lessThanOrEquals` report one result
  per failing (value node, comparison value) pair, so `sh:value` repeats when
  one value fails against several comparison values; a `sh:node` result stays
  one per (focus node, value node) pair. The comparison is now wrapped in
  `COALESCE(…, false)`, so a pair whose operands cannot be ordered — an
  integer against a string — is a violation the clause calls for rather than a
  SPARQL type error that FILTER drops. `core/property/lessThan-002` is
  exactly that pair: it passed before because the error was dropped, and it
  now fails as a consequence of the general lessThan fix, not because the test
  id is special.

  A `sh:sparql` constraint now maps solution bindings to result properties as
  SHACL 5.3.2 directs: `sh:resultPath` falls back to a property shape's own
  `sh:path` when the query binds no `?path`, and `sh:value` falls back to the
  value node — the focus node for the node shapes the pre-binding cases use.
  The shape's path is resolved through the same `PathResolver` the
  property-shape loop uses, so an untranslatable path is refused rather than
  read as a direct edge.

  `$PATH` is substituted before execution, as SHACL-SPARQL 5.3 requires (5.3.1
  lists the variables that are pre-bound, and PATH is not one of them); only
  `$this` was being replaced, so `$this $PATH ?value` reached
  Oxigraph as an ordinary variable, matched every predicate of the focus node
  and reported results from triples the query never named. The substitute is
  the shape's path in SPARQL surface syntax, parenthesised so a compound path
  does not re-associate with the surrounding pattern.

  A shape is now validated once over the union of its target declarations
  (SHACL 2.1.3) instead of once per declaration, which duplicated every
  result of a node selected by two declarations (`core/node/class-003`,
  `core/targets/targetSubjectsOf-002`). The report's per-declaration counts
  in `focus_nodes_by_target` are unchanged; `skipped_constraints` now holds
  one entry per constraint-evaluation site rather than one per declaration,
  which `tests/shacl_subquery_prebinding_test.rs` pins. Every `sh:targetNode`
  value goes into one `VALUES` block and the other declarations form a
  balanced union: written as one flat `UNION` per declaration, 1,000 node
  targets overflowed a 2 MiB stack and aborted `serve`
  (`tests/shacl_target_union_scale_test.rs` runs 2,000).

  A `$PATH` query that does not survive being written back from its syntax
  tree is refused (`conforms: null`, reason in `skipped_constraints`) rather
  than run: the serialiser drops the braces of a nested group on the left of a
  join, which moves its FILTER or BIND into the outer group and changed a
  violation into a clean result. Queries that round-trip are substituted as
  before (`tests/shacl_path_roundtrip_guard_test.rs`).

  Measured on the vendored suite: gated PASS 73 -> 75, FAIL 13 -> 11;
  partial compliance 74 -> 75; full tuple PASS 65 -> 75, FAIL 21 -> 11;
  UNDETERMINED 34 and ERROR 0 unchanged in both columns, so the two columns
  are now equal at 75. The ratchet baseline is re-cut to hold the new floor of
  75. Unit tests for each fix are in `tests/shacl_test.rs`, cited to their
  clause.

- **`vocab-check` checks that each term is used in the role it is declared in**
  (#432). A class used as a predicate, or a property used as the object of
  `rdf:type`, passed with `conforms: true` because the check only asked whether
  the term was declared at all. Declared terms are now kept per role (typed
  classes and subjects of `rdfs:subClassOf`; typed properties and subjects of
  `rdfs:domain`, `rdfs:range` and `rdfs:subPropertyOf`), and a declared term used
  in the other role is reported under a new `wrong_role_terms` field and fails
  the check. Undeclared terms stay in `hallucinated_terms`, so the two cases
  remain distinguishable. A term declared in both roles is accepted in both. The
  Python `vocab_check` in `open-ontologies-lite` runs the same check and lists
  each such term under `wrong_role_terms` with the role it was used in and the
  role it was declared in.

- **`reason --certificate` writes the same `derivations.tsv` on every run over
  the same store** (#427). The conclusions were always the same set, but the
  premises a step recorded (which intermediate class justifies a transitive
  `rdfs11` step) and the order of the lines changed from run to run: the
  fixpoint walked its closure as a `HashSet` and recorded the first derivation
  it met, so three runs over `benchmark/reference/ies-core.ttl` wrote three
  different files. Every rule now walks a sorted copy of the closure, kept
  sorted by merging each round's new triples into it, which is how `run_horn`
  already kept `horn.tsv` stable, so the first derivation met is a function of
  the store. All three profiles had the defect and all three are fixed. The
  derivation DAG `onto_justify` and `onto_provenance` read, the derivation
  prefix of a `refutation.tsv` and `sample_inferences` follow the same order.
  Over the tracked corpus (307 files, three profiles, 921 certificates) the old
  binary wrote different bytes on two runs for 139 certificates and the fixed
  one for none, with the same conclusion set and line count as before for all
  921. It is faster, not slower: on LUBM(10) with a certificate, owl-rl-ext
  reasons in 6.3 s against 8.4 s, owl-rl in 4.4 s against 5.2 s and rdfs in
  3.3 s against 3.9 s. A file with anonymous blank nodes is still a new store
  on each load, because the parser mints fresh labels for them. The
  `onto_justify` caveat about its one non-monotone corner now says the value
  read is chosen by the engine's term numbering, not by hash order.
  `tests/certificate_determinism_test.rs` certifies one store three times in
  three processes, under each profile, and requires identical bytes.

- **The README figure's red edge is a forged claim, and the refusal it
  reports is a real run of `oo-cert`** (#428). `docs/assets/knowledge-graph.py`
  took one of the derived subClassOf edges, every one of which `oo-cert`
  accepts, chose it by where it landed in the layout and drew it as the
  forgery, so the figure painted a certified entailment red and stated a
  refusal no checker had made. It now forges a new claim `s subClassOf X`, X a
  class the closure does not reach from s, as `demo/build_certified_graph.py`
  does: a derived line of s is copied with its conclusion changed to X,
  appended to a copy of the certificate, and `oo-cert` is run on it
  (`--oo-cert PATH`, default `lean/.lake/build/bin/oo-cert`). Nothing is
  written unless `oo-cert` accepts the certificate and exits 1 on the copy,
  naming the forged line and its rule, and the rule and exit code on the
  figure are read from that report. On ies-core the forgery is
  `SetOfRepresentations subClassOf Sign`, refused at line 265 as an `rdfs11`
  step, drawn beside the 257 derived edges, which all stay certified. The
  legend counts the ontology's edges only, as the Studio legend has since
  #425: 420 asserted, 257 certified, 1 rejected, where it read 426 and 259 by
  taking in the pipeline's arrows. The certificate row states the 265 lines
  `oo-cert` read. Edges are sorted before the layout, so two certificates that
  differ only in premises (#427) draw byte-identical figures. Both languages'
  SVG, scene and WebP are regenerated, and
  `tests/knowledge_graph_asset_test.rs` checks the red edge and the certified
  edges against a live certificate.

- **The replay demo's 3D legend is true of the graph under it** (#425). The
  legend reads "ies-core.ttl · 1,083 triples" and names three warrants
  (asserted, certified under `OOCert.certificate_sound`, forged and refused),
  but the replay drew 28 DCAT-US classes with no warrant on any edge. The
  replay graph is now a certified run over ies-core.ttl, built by the new
  `demo/build_certified_graph.py` (`make demo-graph`): `oo-cert` accepts the
  built-in certificate, `oo-horn` and the Isabelle checker accept the Horn
  certificate over the built-in table on the same bytes, and a forged line is
  refused by all three, `oo-cert` exiting 1 and naming `rdfs11`. It draws 419
  asserted edges, the 257 derived subClassOf edges both certificates conclude,
  and the forged edge, with an evidence block of every verdict and digest.
  The legend's counts now cover the ontology's edges only, not the
  verification layer's; its proof parts appear over any graph with a
  certified or rejected edge and over no other, in replay as in live mode;
  and the replay's empty state no longer points to a Documents panel.
  `make demo` no longer overwrites `graph.json` with the DCAT-US store's
  graph, and the demo-artifacts job now runs the tests that hold the
  committed graph to its evidence.

- **Studio's live 3D view drops the replay demo's proof legend, empty-state
  text and tool-node tinting** (#424). In live mode the legend still listed
  CERTIFIED and REJECTED rows, always 0 because the live source sets no
  warrant, with the Lean 4 / Isabelle footer; an empty graph pointed to a
  "Documents panel" live mode does not have; and the verification-layer nodes
  were recognised by display name, so a live class called `E`, `Z3`,
  `Vampire` or `certificate` was pinned to the pipeline, pulled out of its
  component and tinted as a tool. In live mode the legend now shows its
  proof-carrying parts only when an edge is certified or rejected, the empty
  state says to load or build an ontology through Chat, and every node is a
  class whatever it is called. The replay view renders exactly as before.

- **Studio's auto-save writes the file the toolbar names after a Save As**
  (#423). Save As wrote `~/.open-ontologies/<name>.ttl` and renamed the
  toolbar, but every later automatic save, after a chat edit or a Property
  Inspector edit, still wrote the constant `studio-live.ttl`, so the file the
  toolbar and the 3D legend named went stale. `mcp-client.ts` now keeps the
  project file: it starts as `studio-live.ttl`, moves when a Save As
  succeeds, and is what auto-save writes and what an engine reconnect
  reloads. The toolbar reads its first name from the same place.

- **Studio's live graph loads even when the SHACL findings are undetermined**
  (#422). The store fetched the graph and the findings with one
  `Promise.all`, so when the live `findings()` threw, the graph it had already
  fetched was dropped and the 3D view stayed empty until a later refresh. The
  live `findings()` throws on purpose when `onto_shacl` reports
  `conforms: null`, which is the usual answer for an ontology that is not a
  DCAT-US catalogue. The two now settle apart: a failed graph is the shell's
  error, and a failed or undetermined findings run goes to its own
  `findingsError`, which the findings panel shows in place of "No findings in
  this corpus".

- **Studio's graph views keep refreshing after the 2D view is left** (#421).
  TreeView set `window.__refreshGraph` on mount and deleted it on unmount,
  and LiveChrome had wrapped that same global to refresh the store the 3D view
  draws. Switching from 2D to GRAPH or 3D therefore deleted LiveChrome's
  wrapper, and chat edits and engine reconnects refreshed nothing. Views now
  subscribe through `onGraphChanged` in `studio/src/lib/graph-refresh.ts`, each
  removing only its own subscription, and chat, the engine connection and the
  Property Inspector call `notifyGraphChanged`. Inspector edits refresh the 2D
  tree again as well as the store.

- **An error is valid JSON whatever its message contains** (#420). The
  `serve-http` REST routes, several CLI commands and `batch` wrote
  `{"error": ...}` by string formatting, so a message carrying a double quote,
  a backslash or a newline (a SPARQL or Turtle parse error quoting the
  offending character, a format name the caller supplied, any Windows path)
  was invalid JSON. `/api/query`, `/api/save` and the other `/api` routes
  then answered `null` with HTTP 200; `lint`, `diff`, `defects`, `drift` and
  `vocab-check` printed the broken text and exited 0; `batch` kept it only
  under `raw`. `/api/save` also answered `null` on success when the saved path
  needed escaping, which is every Windows path. All 36 sites now build the
  object with `serde_json`.

- **Studio's 3D legend names the ontology live mode has loaded** (#414). The
  legend read "ies-core.ttl · 1,083 triples", and its ASSERTED row "read from
  ies-core.ttl", in both builds. That is true of the replay demo, which is
  built from ies-core, and false over anything else the desktop app loads. In
  live mode the legend now names the file the toolbar shows and the engine's
  triple count from `/api/stats`, and leaves out whichever of the two is not
  known yet. The replay text is unchanged.

- **Studio's live 3D graph and finding provenance read the engine's own
  query payload** (#413). `POST /api/query` returns
  `{"variables":[...],"results":[...]}` with each value an N-Triples term, but
  the live source read W3C `results.bindings`, so every query came back
  empty: the 3D view showed "Build the knowledge graph first" whatever was
  loaded, and SHACL findings cited the focus node instead of the document.
  The live source now parses through `parseRows` (W3C JSON is still read as a
  fallback), draws a class the class query returns several times as one node,
  and throws the engine's `{"error": ...}` reply instead of drawing it as an
  empty store.

- **SHACL-SPARQL message templates substitute solution variables** (#411).
  Fallback `sh:message` text now expands `{?name}` and `{$name}` for each
  result, including the pre-bound focus node. Literals use their lexical
  values, while IRIs and blank nodes retain their RDF form. Unbound variables
  stay as written, and inserted values are not expanded again. JSON, Turtle
  and N-Triples reports carry the expanded message; RDF reports preserve its
  language tag or datatype. A bound `?message` keeps its existing precedence.

- **Incremental transitivity joins edges derived in the same run** (#416).
  Subproperty and inverse rules could produce two connected edges without
  their transitive consequence, while the response reported `complete: true`.
  Targeted joins now include an in-memory index of the current run's edges
  alongside the stored closure. Materialisation still happens after inference,
  and tracked runs retain alternative supports and dependency-based withdrawal.
  Regression tests cover tracked and untracked runs, multiple rounds, named
  graphs, dry runs, batching, and withdrawal of alternative or cyclic support.

- **Clinical validation and drift detection read a tagged label by its text**
  (#406). Both stripped quotes from the N-Triples form of the literal, so
  `"Dog"@en` became `Dog"@en`. Clinical validation searched the crosswalk for
  that string and reported it, and drift's label similarity scored `"Dog"@en`
  against an untagged `"Dog"` at 0.87 instead of 1.0. Both now use
  `language::parse_literal`, which also unescapes the value.

- **`onto_embed` uses the lexical value of an RDF label** (#404). Language
  tags and escaped quotes are no longer passed to the embedding model as part
  of the label text.

- **Loading an ontology and unloading another by name no longer race**
  (#405). `unload_named` checked which ontology was active, released the
  lock, then unloaded whatever was active by then, so a load landing in that
  gap was cleared from the store while still marked active. Loads,
  recompiles, reloads, eviction and unloads now take one lifecycle lock.

- **`stats` counts individuals by their type vocabulary, in both engines**
  (#399, #395). A node counts when it is typed `owl:NamedIndividual` or
  `owl:Thing`, or has a type outside the RDF, RDFS and OWL vocabularies.
  Restrictions, property characteristics such as `owl:TransitiveProperty`,
  annotation properties, datatypes, `owl:AllDisjointClasses` and `owl:Axiom`
  nodes no longer inflate the count. The Rust engine and
  `open-ontologies-lite` apply the same rule.

- **The MCP `initialize` reply names the server** (#400, #398). `serverInfo`
  reported rmcp's crate name and version (`rmcp`, `3.9.0`); it now reports
  `open-ontologies` and the release version.

- **Durable RDFS/OWL-RL provenance is opt-in** (#365). CLI and batch
  `reason --track-derivations`, or MCP `track_derivations: true`, persist
  evidence and rule instances in the existing materialisation transaction.
  Incremental reasoning accepts the same MCP option. Ordinary reasoning keeps
  its previous materialisation behaviour and does not capture derivations.
  Evidence, derivations, output locations and changes now use separate RDF
  records with dependency indexes, instead of one growing JSON literal.
  Loads and updates reconcile the affected dependency component without
  scanning or copying the dataset to track changes. Returned counts use actual
  data deltas. Stores without a ledger use Oxigraph's native SPARQL UPDATE
  executor, avoiding provenance journaling for ordinary bulk updates.
  Tracked publication uses a constant-size generation guard; untracked
  reasoning retains snapshot materialisation when a concurrent write occurs.
  Ordinary SPARQL DELETE retains inferred RDF. Explicit assertion withdrawal,
  the Rust `sparql_update_with_retraction` API, or HTTP `/api/update` with
  `retract_inferences: true` opt in to support-based retraction. Independent
  proofs survive withdrawal; unsupported cycles do not. The reserved ledger
  stays outside query datasets, including `GRAPH ?g` and SHACL-SPARQL
  constraints evaluated over all graphs. Dataset backups retain
  it, and old single-literal backups migrate on restore or persistent open.
  Provenance reports retain evidence, rule versions and withdrawal history;
  proof forests remain exportable to the existing independent oo-cert checker.
  The CLI help and reasoning guide disclose tracking's time and storage costs,
  including the maintainer's LUBM1 measurements.

- **`onto_repo_list` reports cache and active status for the matching file**
  (#386). Multiple repository directories can contain the same filename stem;
  status flags now match the cached and active source paths instead of marking
  every same-stem entry as cached or active.

- **Overlapping ontology repository roots no longer duplicate the same file**
  (#387). When a configured directory contains another configured directory,
  recursive listing now reports the physical ontology once, so loading it by
  bare stem does not fail with a false ambiguity.

- **OWL-DL discloses data restrictions marked with `owl:onDataRange`** (#388).
  A restriction remains reported as unmodelled even if its data property has
  no explicit `owl:DatatypeProperty` declaration.

- **Cache removal reports a cache file it could not delete** (#389). It now
  reports filesystem deletion failures and preserves the cache index entry
  instead of claiming success while leaving the file behind. Unloading the
  active ontology with `delete_cache` removes the cache before it clears the
  store, so that error leaves the ontology loaded.

- **Ossie `requires` keeps `inf` and `NaN` out of `xsd:decimal` bounds**
  (#390). Comparisons now accept only decimal numeral syntax for generated
  `xsd:decimal` facets; IEEE infinity and NaN tokens remain disclosed as
  unexpressible instead of becoming ill-typed bounds.

- **Incremental reasoning parses the complete N-Triples delta** (#391). Valid
  end-of-line comments are no longer appended to the object term, and
  malformed delta input now returns a parse error instead of being silently
  skipped.

- **`onto_stats` excludes anonymous OWL restrictions from the individual
  count** (#392). A restriction node is part of a class expression, not an
  ontology individual; it no longer inflates the count when it is typed
  `owl:Restriction`.

- **CDC watermark selection compares RFC 3339 timestamps by instant** (#393).
  Timestamps with differing UTC offsets, including daylight-saving fall-back
  values, no longer select an earlier watermark by lexical order. Other
  watermark formats retain string ordering.

- **`onto_save` and `onto_convert` list JSON-LD among their formats** (#394).
  Both already wrote JSON-LD (`jsonld`), but the format lists shown to callers
  left it out.

- **`import-schema` writes valid Turtle for SQL identifiers with spaces or
  quotes** (#384). Table and column names went into prefixed names and labels
  unescaped, so a quoted identifier such as `"customer archive"` made the
  generated Turtle unparseable. Characters a Turtle local name cannot hold are
  now percent-encoded as UTF-8 bytes, and labels are escaped string literals.
  Names that were already valid local names, including non-ASCII letters and
  a leading digit, keep the IRIs they had.

- **CSV and XLSX ingestion reject a repeated header instead of dropping a
  column** (#382, #402). Each row became a map keyed by header, so a later
  column with the same header overwrote the earlier one. The error names the
  header and its column number. A blank header names no column, so blank
  headers are not duplicates: a file whose lines end in empty columns, as
  spreadsheet exports such as `name,,` do, still loads, with the empty
  columns skipped and left out of the column list that mapping generation
  reads. A value under a blank header has no name to go under and is refused
  with its column number.

- **OWL-DL reports name `owl:NegativePropertyAssertion` as unmodelled**
  (#376). The tableau never read negative property assertions, so a
  certificate or a clean verdict over a graph that has them was over a
  weaker axiom set without saying so. They are now listed in
  `constructs_not_modelled`, and with no clash proved the headline is `null`.

- **OWL-DL no longer reads a data-qualified cardinality as an unqualified
  one** (#373). A restriction with `owl:onDataRange` had its range replaced by
  `Top`, so `min 1 xsd:string` and `max 0 xsd:integer` on one data property
  made the class unsatisfiable. The restriction now stays opaque, and the
  report still lists datatype restrictions as unmodelled.

- **Negating `owl:maxCardinality 4294967295` no longer overflows** (#374).
  `n + 1` panicked in debug builds and wrapped to `>= 0` in release builds.
  It now saturates, so the tableau keeps the large minimum and reports an
  incomplete result at its node cap.

- **OWL-DL realization reads an object's anonymous intersection types across
  a role edge** (#370). A `someValuesFrom` filler is now satisfied by a named
  class asserted inside the object's anonymous `rdf:type` intersection, so an
  equivalent-class definition realizes the role's subject.

- **A failed version rollback leaves the active graph in place** (#377). The
  store was cleared before the saved snapshot was parsed, so a corrupt
  snapshot left it empty. The snapshot is now parsed in full first and then
  replaces the dataset in one step.

- **`init` reports a malformed `config.toml` instead of falling back to the
  default embedding settings** (#375). With the `embeddings` feature, the
  fallback could start a download of the local ONNX model.

- **JSON ingestion rejects shapes it cannot map** (#378). A scalar root used
  to give zero rows, and non-object items in an array were dropped without a
  word. Both are now errors, and an array error names the item's index.

- **Rows without an ID get distinct generated subjects** (#379). The fallback
  ID used only the sub-second nanoseconds, so two rows mapped in the same
  clock tick shared one subject. It now joins the process ID, the full
  timestamp and an atomic counter.

- **Reusing an `onto_fol_export` directory removes the previous run's goal
  files** (#380). A shorter goals list left the old per-goal problems beside
  the new manifest, and an export with no goals left `goals.json` behind.
  Only files the exporter writes are removed; anything else in `goals/`
  stays.

- **OFN conversion refuses named graphs instead of flattening them** (#381).
  OFN holds one graph, and TriG or N-Quads input with named graphs lost each
  quad's graph name. TriG with only a default graph still converts.

- **Solver discovery finds Windows executables on `PATH`** (#372). The probe
  tries the `.EXE` and `.COM` entries of `PATHEXT`, so `z3` finds `z3.exe`.
  Batch-file extensions are skipped because the solver is launched directly.

- **`reason --profile owl-dl` no longer reports `consistent: true` when the
  tableau omits an axiom** (#356). When the graph uses an unmodelled construct
  and no clash was proved, the headline is `null`; a proved clash remains
  `false`. docs/reasoning.md now says to read `consistent` together with
  `complete` and `constructs_not_modelled` (#368).

- **The bundled SQLite is 3.54.1, and the minimum Rust is 1.89**
  (RUSTSEC-2026-0459, CVE-2026-119375, published 30 Oct 2026). SQLite before
  3.54.0 can return uninitialised page-cache memory when it opens a database
  together with a `-wal` file whose page size differs from the database's.
  The binary bundled SQLite 3.46.0 through rusqlite 0.32 and libsqlite3-sys
  0.30.1. rusqlite moves to 0.41.1, the first release whose libsqlite3-sys
  (0.39.1) bundles a patched SQLite. rusqlite 0.41 requires Rust 1.89, so
  `rust-version`, the `msrv` CI job, the README and CONTRIBUTING move from
  1.88 to 1.89. The only SQLite file this crate opens is its own state
  database in the data directory (`src/state.rs`).

- **`cargo audit` passes again on main.** Besides RUSTSEC-2026-0459 above,
  the scheduled audit of 9 Nov 2026 failed on RUSTSEC-2026-0462: rmcp's
  Streamable HTTP clients before 3.9.0 buffer response bodies with no size
  limit. The flaw is in rmcp's client features, which this crate never
  enables; it runs rmcp as a server only. `.cargo/audit.toml` ignores the
  advisory and records that evidence, until rmcp moves to 3.9. The next
  entry makes that move, and the ignore is gone again.

- **rmcp moves from 1.4 to 3.9** (GHSA-9pj6-vhgr-3mwh, CVE-2026-63128, rated
  high; RUSTSEC-2026-0462). Before rmcp 2.0.0 the Streamable HTTP server
  added a session-table entry for every unauthenticated non-initialize POST
  and never removed it, so any client that could reach `serve-http` could
  grow its memory without limit. RustSec does not list that advisory, so
  `cargo audit` never reported it; Dependabot did. Moving to 3.9 also clears
  RUSTSEC-2026-0462, so `.cargo/audit.toml` no longer ignores it. Three
  behaviours change for `serve-http`:
  - `/mcp` refuses a POST body over 4 MiB with 413, where rmcp 1.4 had no
    limit. Inline Turtle to `onto_load`, `onto_validate` or `onto_align`
    counts. `[http] max_request_body_bytes` or
    `OPEN_ONTOLOGIES_HTTP_MAX_REQUEST_BODY_BYTES` raises it; `/api` keeps
    axum's 2 MB default.
  - The server advertises protocol revisions up to 2025-11-25 and refuses
    2026-07-28 with -32022 and the supported list, so a client falls back to
    `initialize`. 2026-07-28 has no sessions, and rmcp would build a new
    server for every request, losing the active ontology and the lineage
    session each time (see `supported_protocol_versions` in
    `src/server.rs`). rmcp 1.4 knew no revision past 2025-06-18, so no
    client loses anything it had.
  - `server/discover`, which rmcp 3.9 knows as that revision's probe, now
    passes the stdio handshake guard to rmcp, which answers it and stays
    open for `initialize`. A probe without the 2026-07-28 `_meta` fields
    gets -32602 before or after `initialize`, where it got -32601.
  `[http] stateful_mode` keeps its name and sets rmcp's renamed
  `legacy_session_mode`.

- **zip moves from 9.0.4 to 9.0.5** (GHSA-m665-v7pm-7grj, CVE-2026-115905,
  rated critical). zip 9.0.4 and earlier read a different file name from the
  central directory than from the local header, so a crafted archive can
  extract to a path its listing does not show. zip reaches this crate only
  through calamine for XLSX ingest, which reads entries through `ZipArchive`
  and never extracts to disk. The change is to Cargo.lock alone.

- **Parquet ingest no longer runs through thrift 0.17** (RUSTSEC-2026-0435,
  unbounded allocation in thrift's binary protocol `read_bytes`, published 2
  Nov 2026). `ingest` and the clinical tools read user-supplied `.parquet`
  files, and parquet 54 decoded their metadata with that thrift. `arrow` and
  `parquet` move from 54 to 60.1.0, whose parquet has no thrift dependency at
  all; the code compiled unchanged and every parquet test passes.

- **XLSX ingest reads with calamine 0.38, and `cargo audit` no longer finds
  zip 4.6.1 or calamine 0.30.** calamine 0.30 required zip 4, and zip 4.6.1
  carries four advisories patched only in zip 9, RUSTSEC-2026-0367, 0368, 0369
  and 0429, which `.cargo/audit.toml` ignored; the last reached the advisory
  database on 2 Nov 2026. All four are in `ZipArchive::extract` or
  `ZipStreamReader::extract`, which calamine never calls. calamine 0.37 and
  later require zip 9, and the four ignores are gone. RUSTSEC-2026-0436, a
  panic and unbounded allocation in calamine's CFB parser on a malformed
  compound file, failed the scheduled audit of main on 3 Nov 2026 and is
  patched in 0.38.0. The CFB parser reads XLS files and VBA projects, and
  ingest opens only XLSX and never reads a VBA project, but the audit fails
  on the lockfile whatever the call sites, and 0.38.0 is the release. No call
  site changed. 0.38.0 also reads an XLSX package whose workbook part is not
  `xl/workbook.xml`, by following `_rels/.rels`, and decodes every `_xHHHH_`
  escape, surrogate pairs included, where 0.37 decoded `_x00HH_` alone.
  Measured on calamine 0.37.0 against 0.30, on 28 workbooks of ordinary content (the four
  committed fixtures, and 24 built to cover every cell type, 32 built-in and
  44 custom number formats in both date systems, rich, phonetic and inline
  strings, offset and sparse layouts, formulas and Strict OOXML), the rows
  `parse_xlsx_file` returns, the header order and the datatypes `onto_induce`
  infers are identical. On 37 workbooks built to isolate the changes in
  calamine's changelog, and in three of 63 LibreOffice 26.2 re-saves, cells
  that calamine 0.30 read wrongly now read as the workbook says. An empty
  shared string, `<si/>` or one holding only a phonetic run, no longer moves
  every later shared string onto the wrong cell. An empty `<v/>` in a
  shared-string, boolean or untyped cell is empty, where the first two read
  the first shared string and `true`, so none of them makes its row the header
  any more. A boolean `FALSE` is false. Excel's `_x00HH_` escapes are decoded,
  so the `_x000D_` Excel writes for a carriage return is one. A custom number
  format is tested for dates after its entities are decoded, so
  `"Week of "d mmm yyyy` formats a date, and a `*` fill takes the next
  character literally, so `0*s` formats a number. The East Asian built-in
  formats 27 to 36 and 50 to 58 are dates, and a 1904 workbook that prefixes
  its SpreadsheetML elements is read in the 1904 system. Rich text after a
  plain run, CDATA, and an inline string after a redundant `<v>` are read, and
  a worksheet outside `xl/worksheets/`, or bound under a prefix other than
  `r:`, opens. Text follows XML and Excel: a literal CR LF reads as LF, while
  `&#13;` stays a carriage return, and a `<t>` without `xml:space="preserve"`
  loses its leading and trailing ASCII whitespace, which can change a header
  name. Two malformed inputs are now refused: a boolean cell whose value is
  not `0`, `1`, `true` or `false`, and a package with no `_rels/.rels`. A
  shared-string index past the end of the table is an error where it was a
  panic. Three malformed cells changed the other way: a `<v>` placed after an
  inline string, against the schema's order, or holding a digit as a character
  reference, now reads as empty, and an `<is/>` with no `<t>` is an empty
  string, as `<is><t/></is>` already was. `tests/ingest_xlsx_cell_test.rs`
  holds five of the corrections, and each of its tests fails on calamine 0.30.

- **Releases publish every Lean checker the lakefile builds.** Five of the
  ten were never published: `oo-matcert` and `oo-folmodel`, which the engine
  runs itself, and `oo-dlmodel`, `oo-refute` and `oo-dlrefute`, which check
  what it writes. A user of a release binary could not get those verdicts.
  The release now reads the list from `lean/lakefile.toml` and fails if a
  declared checker was not built. The checkers are built from the tagged tree
  with no cache: v2.1.0's were restored from another workflow's cache and
  attested as if the release had built them.

- **The Windows binary no longer needs the Visual C++ Redistributable.** The
  MSVC runtime is linked statically (`.cargo/config.toml`), and the release
  checks the exe's imports. GitHub's Windows images carry the redistributable,
  so the missing `VCRUNTIME140.dll` only ever showed on a user's machine.

- **The ghcr image is pushed after its GitHub release exists, and `:latest`
  only moves forward.** The Docker workflow pushed on the tag in parallel with
  the release and waited for nothing, so a failed release still moved
  `:latest`. The release now builds the image from the tagged tree with no
  cache, runs it, checks the version it reports, and pushes it. A backport tag
  no longer becomes the GitHub "Latest" release or `:latest`, and a tag with a
  SemVer pre-release is published as a pre-release.

- **A tag can no longer publish an incomplete release.** The
  x86_64-apple-darwin leg ran on GitHub's macos-14 image, retired on 2 Nov
  2026; it now runs on macos-15, still cross-compiled, and each macOS binary
  must keep its minimum macOS version (10.12 and 11.0). A build leg that
  uploaded nothing, a missing CHANGELOG section, a `Cargo.lock` that does not
  match `Cargo.toml`, or an asset that changed between assembly and upload now
  fails the release instead of publishing without it or with an empty body.
  Every pull request that changes how the release is built runs all of it as a
  dry run, except the two jobs that publish and the CI gate in front of them.

- **`open-ontologies-lite` releases check their version and the wheel.** The
  tag, `pyproject.toml`, `__version__` and the built wheel must agree, and the
  wheel PyPI will receive is installed into a clean environment and imported
  before it is published.

- **A release publishes only a commit CI has passed.** v2.0.1 was tagged on a
  branch CI does not run on and shipped on 28 Sep 2026 with no CI run at all,
  and `open-ontologies-lite` 0.4.0 was on PyPI a minute before CI started on
  its commit. Both release workflows now look up the required checks in CI's
  run for the push of the tagged commit to `main`, wait up to 90 minutes for
  any still running, and publish nothing if one failed or never ran there. A
  pull request's run does not count, because it tests the pull request merged
  with `main` and not the commit, so tag the commit once it is on `main`.

- **The Linux binary still runs on glibc 2.35 (Ubuntu 22.04).** It was built
  on GitHub's ubuntu-22.04 image, which is retired on 17 Apr 2027. It is now
  built inside an `ubuntu:22.04` container pinned by digest, and the release
  fails if the binary would need a newer glibc than 2.35.

- **The MCP server manifest and the Claude Code plugin manifest carry the
  release version, and a tag either disagrees with is refused.**
  `.mcp/server.json` said 0.1.9 and named the `:0.1.9` image at every release
  from v0.1.10 to v2.1.0, and `.claude-plugin/plugin.json` said 0.1.0 at every
  release, although Claude Code does not update an installed plugin until that
  version changes. Both now carry the release version, and
  `scripts/check-release-version.sh` refuses a tag that their `version` fields
  or the image tag disagree with, as it already did for `Cargo.toml`. The
  release dry run makes the same check on a pull request that changes either
  file, and `server.json`'s description now fits the 100 characters the
  registry schema allows. The README says the ghcr image is linux/amd64 only,
  and that Apple silicon runs it under emulation with
  `docker run --platform linux/amd64`. It also says which feature-gated tools
  the release binaries and the image carry, where it said they had none: the
  binaries have the `embeddings` and `plugins` tools, and the image has those
  and the two that need `postgres` or `duckdb`.

- **CI fails only for the change under test.** All Linux jobs run on
  ubuntu-24.04 rather than ubuntu-latest, which moves to Ubuntu 26.04 by 19
  Nov 2026 under all four required checks. A failing Windows leg no longer
  cancels the required Linux leg. elan is installed from a release asset
  checked against its SHA-256, not by piping a script from elan's `master`
  branch into `sh`, and z3 is pinned by version and digest like cvc5 rather
  than taken from apt. Every download in the `lean` job is retried and bounded,
  and picosat is cached so its university server is only contacted on a cold
  cache. An ETXTBSY race between script writes and forks is closed in the
  library's unit tests and in `pack_certificate_test`. The `plugins` feature,
  which ships in every release, is now tested. The Docker workflow no longer
  exports a 1.1 GB build cache per run into the 10 GB Actions cache that the
  required checks depend on. Every action runs on Node 24, and builds use
  `--locked`. A lockfile update clears three `cargo audit` warnings (tokio,
  event-listener, chacha20), and an ignore entry that matched nothing is gone.

- **Every push to `main` gets its own CI run.** Pushes shared one
  concurrency group, and with `cancel-in-progress` off GitHub still lets a
  newer run displace one that is waiting, so the middle of three quick pushes
  never ran and a release tag on it would wait for checks that never come.
  Each push to `main` now has a group of its own commit.

- **A new compiler, a new Python package or a newly published advisory no
  longer turns a required check red by arriving.** The required checks, the
  release, the benchmark, the daily audit and the Docker builder compile with
  Rust 1.99.1, not with whatever stable is newest on the day.
  `scripts/check-toolchain-pins.sh`, run in the required Linux build, fails a
  bump that misses one of them, and a weekly canary lints and tests on stable and beta to show when the pin can
  move. The required Python check installs the versions pinned in
  `python/constraints-ci.txt`, and a second leg, not required, runs Python
  3.14 on whatever PyPI holds. `cargo audit` fails a pull request, and now a
  push to `main`, only on an advisory that change brings in; the daily audit
  of `main` and Dependabot alerts report one published against a dependency
  `main` already has. Only `main` saves the Rust build cache, so a pull
  request no longer evicts the entries the required checks restore.

- **`Cargo.toml` declares the Rust floor, 1.88** (`rust-version`), the oldest
  Rust the locked dependencies build with. A job that is not required checks
  the default and release features on 1.88.0, and `cargo update` now prefers
  dependency versions that still build on it. The optional `turbovec` feature
  needs 1.89.

- **`lean/` builds with no deprecation warnings.** The 24 deprecated `String`
  calls that Lean 4.33.1 warned about now use the functions they unfolded to,
  and the ten checkers give the same answers as before on 12,552 test inputs.

- **Studio's lockfiles have no `npm audit` findings.**
  `studio/package-lock.json` had 21, three of them critical. Updates inside the
  declared ranges cleared 11, and the other 10 came from vitest and
  `@vitest/coverage-v8` 2.1.9, which move to 5.0.5. The agent sidecar's own
  lockfile had four, and updates inside its ranges clear them. Studio's tests
  now need Node.js 22.12 or later, not 23 or 25, and `studio/README.md` and
  `docs/windows.md` say so where they said 18+ and 20+.

- **`reason --profile owl-dl` says `consistent: null` when the search that
  would decide it did not finish** (#355). The headline was `tbox &&
  abox.consistent`, and both default to consistent when their search runs
  out, so an inconsistent knowledge base whose ABox phase hit the clock or
  the node cap printed a definite `"consistent": true` beside `complete:
  false` and `abox.undecided: true`. `consistent` is now `false` when either
  phase proves a clash, `null` when the TBox consistency test or the ABox
  check ran out without one, and `true` only when both finished.
  `tbox_consistent` and `abox.consistent` follow the same rule. The TBox
  consistency test had the same fold one level up and was never counted as a
  phase that ran out: it is now listed as `consistency` in
  `budget_exhausted_in`, it makes `search_finished` false, and `budget.note`
  names the clock or cap that stopped it. A run whose search finished reports
  exactly what it did before, `complete: false` over unmodelled constructs
  included. The human rendering prints `consistent: undetermined`.

- **`defects` reads disjointness stated by `owl:AllDisjointClasses` and
  `owl:disjointUnionOf`** (#353). `disjoint_with_ancestor` and
  `inherited_disjoint` matched `owl:disjointWith` only, so a class made
  unsatisfiable the OWL 2 way was not reported while the owl-dl tableau found
  it. Every pair of members of either list now counts as declared disjoint in
  both checks. On the issue's example `defects` now reports `A` as well as
  `D`, the same two classes the tableau finds. `repair` still reads pairwise
  `owl:disjointWith` only and counts the n-ary axioms under
  `scope.not_considered`, and its descriptions no longer say its fragment is
  exactly the one `defects` judges.

- **A `reason` line in `batch` honours `--phase-timeout-ms` and
  `--classify-timeout-ms`** (#352). Both flags were accepted and dropped, so
  the run used the configured budgets and reported those in its `budget`
  block, with nothing to say the flags had been ignored. A local batch now
  applies them to that line and puts the previous budgets back afterwards, so
  later lines run at the budgets the batch started with. A missing or
  non-numeric value is an error naming the flag. A batch the daemon runs
  refuses either flag, as the one-shot `reason` already was refused, because
  one request may not move the budgets of every other client.

- **`lint` no longer reports `missing_comment` on a class documented with
  `skos:definition`, `obo:IAO_0000115` or `dcterms:description`** (#354).
  The rule read `rdfs:comment` alone, so an ontology documented in the SKOS or
  OBO Foundry convention got a warning on every class and the classes with no
  documentation at all were lost in it. Any of the four properties now counts.
  The rule ID is unchanged, so existing feedback suppressions still apply, and
  the message names all four.

- **`--human` renders each command's result by the command's name, so `diff`
  counts the triples it found and an undetermined `shacl` run says so**
  (#350, #345). The one-shot CLI called a renderer that picked a rendering by
  which keys the JSON carried, and four commands printed a wrong answer rather
  than an unformatted one. `diff` read its numeric counts as arrays and printed
  `+0 -0` for any two files. An undetermined `shacl` run, exit 2, printed "No
  violations found." because its empty `violations` matched the `enforce`
  branch. `validate` printed class, property and individual counts it never
  computed, as zeros, and `monitor` printed itself as server status. A
  CONSTRUCT query printed "Triples: 0" over the triples it built. Eighteen of
  55 offline invocations, `defects` among them, printed raw JSON. The CLI now
  passes its subcommand path (`diff`, `daemon status`) and
  `output::renderer_for` maps each name to its own renderer. Verdict commands
  lead with the verdict (`conforms: true | false | undetermined`), `defects`
  prints one line per defect or `No defects (N kinds checked).`, `drift`
  reports terms, velocity and likely renames, and `plan`, `align`,
  `vocab-check`, `reason` and `lineage` are rendered with their verdict and
  counts first. A name with no renderer prints its JSON under a line saying no
  human rendering exists for it, and is never matched by shape. `batch
  --human` now renders each result by the command its envelope names when it
  runs locally, as it already did through a daemon. Exit codes are unchanged.
  A test in `src/main.rs` walks the clap command tree and fails for any
  subcommand with no renderer registered.

- **SPARQL arithmetic associates to the left** (#349). `8-3-2` answered 7 and
  `7/20*1000` answered 0.00035, because the pinned Oxigraph 0.5.9 parsed a
  chain of `+`/`-` or `*`/`/` to the right, where the SPARQL 1.1 grammar makes
  both left-associative. Every query, SHACL-SPARQL constraint, monitor watcher
  and rule that computed a ratio, a percentage or a difference of more than two
  operands without parentheses got a wrong number and no error. Upstream fixed
  the parser in oxigraph/oxigraph#1974, released in 0.5.12, and the fork pin
  now sits on 0.5.13 (rev `37db8e15`, branch `oo/lexical-forms-0.5.13`), which
  also brings upstream's other 0.5.10 to 0.5.13 fixes. `8-3-2` is 3,
  `7/20*1000` is 350 and `6/20*0.8/1.0*100` is 24, through
  `GraphStore::sparql_select` and `open-ontologies query` alike
  (`tests/sparql_arithmetic_associativity_test.rs`, which failed on the old
  pin with 7, 0.00035 and 37.5). `open-ontologies-lite` required
  `pyoxigraph>=0.5`, which admits releases with the same defect (0.5.0 and
  0.5.11 measured at 7 and 0.00035), so its floor is now 0.5.12.

- **`STR()` and `DATATYPE()` read a literal as written, and `sh:datatype`
  decides the twelve integer-derived types and `xsd:dateTimeStamp`** (#343).
  #335 made the store keep literals as written, but the SPARQL evaluator still
  read a known-datatype literal by value before either function saw it, so
  `STR("4.0"^^xsd:decimal)` was `"4"`, `sh:pattern "\.0$"` reported a lone
  `"4.0"^^xsd:decimal`, and `DATATYPE()` answered `xsd:integer` for the twelve
  integer-derived types and `xsd:dateTime` for `xsd:dateTimeStamp`. The engine
  could not tell a conforming value from one of the base type, so
  `datatype_is_indistinguishable_in_store` refused every constraint naming one
  of the thirteen and the verdict was null. The fork pin now carries upstream
  1392252f (STR) and the DATATYPE commit of oxigraph/oxigraph#2010, ported to
  0.5.13 because neither is on the 0.5 branch, so both functions read the term
  as written, whether stored or written in the query. The refusal is deleted
  at all eight sites (`sh:datatype` on property and node shapes, `sh:or` over
  values and over property-shape members, `sh:not`, `sh:qualifiedValueShape`,
  and both nested `sh:node` forms). `DATATYPE()` settles the IRI and not the
  lexical form, and the evaluator parses each of the twelve as an unbounded
  `xsd:integer`, so `"300"^^xsd:byte` would have passed: `datatype_conforms`
  now also tests their lexical spaces as regexes, the bounded ones digit by
  digit up to the 64-bit limits, and `xsd:dateTimeStamp` as an `xsd:dateTime`
  with a required timezone. W3C SHACL: `core/property/datatype-ill-formed`
  (`"300"^^xsd:byte`, `"c"^^xsd:byte` and `"55"^^xsd:integer` against
  `sh:datatype xsd:byte`) moves from UNDETERMINED to PASS in both columns, so
  the gated column is PASS 62 (was 61) and the full-tuple column PASS 54 (was
  53), FAIL unchanged at 15 and 23, and nothing else moves. Tests:
  `tests/shacl_derived_datatype_test.rs` (renamed from
  `shacl_datatype_indistinguishable_test.rs`, every refusal turned into a
  decision in both directions, plus every bound of every bounded type),
  `tests/datatype_preservation_test.rs` (DATATYPE reports all eighteen
  datatypes of its document, stored and unstored), and
  `inside_a_query_a_literal_is_read_as_written`, which replaces
  `inside_a_query_a_known_datatype_literal_is_still_read_by_value`.

- **An impossible date violates `sh:datatype`, at every site that asks the
  datatype question** (#348, engine defect E1 in decision 0018).
  `"2026-02-31"^^xsd:date` and `"1900-02-29"^^xsd:date` used to conform,
  because the `xsd:date` and `xsd:dateTime` lexical tests were regexes that
  counted digits. The calendar is now in the regex `datatype_conforms`
  splices: days per month by month, and 29 February only in a leap year,
  which a regex can decide exactly because divisibility by 4, 100 and 400
  depends only on a year's last four digits (2000 is a leap year, 1900 and
  2100 are not, and a year of any length is read the same way).
  `xsd:dateTime` also ranges its hour, minute, second and timezone, with
  `24:00:00` allowed only with every other field zero. Because the test is in
  the one expression, `sh:or` members, `sh:not`, `sh:qualifiedValueShape` and
  nested `sh:node` give the same answer as the direct constraint: a valid
  29 February 2024 is accepted at all eight sites, and under `sh:not`
  `"2026-02-31"^^xsd:date` conforms because it is not a date. Negative years
  and the year `0000` are declined exactly where the Lean evaluator declines
  them, and a declined form still conforms. The expression is checked against
  an arithmetic calendar, itself checked against `chrono`, over 94,308 forms,
  and every site over 2,772 forms; the W3C SHACL baseline does not move, and
  the Rust and Lean evaluators report the same focus nodes on every calendar
  fixture. The 24-hour forms are judged as written too: with the Oxigraph pin
  on 0.5.13 and its STR fix (#343), `"2026-01-01T24:00:01"^^xsd:dateTime`
  reaches the expression as written instead of rolled over to
  `2026-01-02T00:00:01`, so it is reported here as `oo-shacl` reports it, and
  of the 24-hour forms only `24:00:00` with every other field zero conforms.

- **MCP `onto_lint` and `onto_diff`, and CLI `diff`, read RDF/XML and
  relative-IRI Turtle** (#317, @vishalhabib99). They passed the raw file to
  the Turtle parser, so an RDF/XML `.owl` file failed with "Invalid IRI code
  point" and `<#Dog> a owl:Class .` failed with "No scheme found in an
  absolute IRI", while CLI `lint`, `onto_load` and `onto_validate` accepted
  the same files. They now read through `GraphStore::read_as_turtle`, as CLI
  `lint` does. A diff resolves both files against the old file's location, so
  `<#Dog>` is one IRI in both versions and adding a class reports `added: 1,
  removed: 0`, not every triple. A file CLI `diff` cannot read is reported as
  JSON naming it (`Cannot read <path>: …`), as `onto_diff` does.

- **One-shot CLI commands honour `[reasoner]` and the rest of
  `<data-dir>/config.toml`** (#339). `setup()` loaded the file and kept only
  `[storage]`. `runtime::init_from_config` ran only in `serve`, `serve-http`
  and `serve-unix`. So `reason --profile owl-dl` always ran with a 10 000 ms
  phase budget and a 180 000 ms ceiling, whatever the file said. Its `budget`
  block then reported those defaults as the configuration. `setup()` now calls
  `init_from_config` with the config it already loads. That function only
  stores atomics, and it overwrites them, so it loads no model and can safely
  run again. The same change applies `[cache]`, `[feedback]`, `[repo]`,
  `[imports]`, `[webhook]` and `[language]` to one-shot commands and `batch`.
  The servers already applied them. MEASURED with
  `tests/cli_reasoner_config_test.rs`: on main 9e73d951, a config of
  `tableaux_test_timeout_ms = 200` reported `phase_timeout_ms: 10000`. It now
  reports 200. A proxied run is unchanged, because `daemon start` passes
  `<data-dir>/config.toml` to `serve-http`. Measured on this branch, a
  proxied run reported 200 and 60 000 from the file. One committed artifact
  showed the bug: `docs/assets/hqdm/owl-dl.json` named
  `tableaux_test_timeout_ms = 120000` in its `source` while its `budget` block
  reported 10000 and 180000. Rerun with the fix, the same command reports
  120000 and 900000 and every verdict field is unchanged (39 unsatisfiable,
  none undetermined), so only the `budget` block was replaced.

- **The subsumption sweep stops at its phase budget, and `binding_bound`
  reports the clock that actually stopped the run** (#340). The sweep checked
  only the run's `classify_timeout_ms` ceiling before building each pair's
  tableau, so once its own phase deadline had passed every remaining pair
  still built a tableau that returned `Unknown` from its first step. A class
  whose satisfiability test ran out has no model to read and stood for a pair
  against every satisfiable class, and all `k x n` of those pairs were
  materialised. On the issue's 6,000-class ontology with a 200 ms phase
  budget (release build), the subsumption phase took 5,042 ms over 27.45M
  pairs. The sweep and the satisfiability phase now check the deadline they
  hand their tableaux (the phase budget folded under the ceiling). After it
  passes they build no further tableau, and those tableaux could only have
  returned `Unknown`, so no verdict changes. A class with no model is
  now a row with a count, not a list of pairs: its pairs are generated while
  the budget lasts, and whatever is not reached is counted as undetermined in
  bulk. Same ontology, same budget, three runs: 203 to 213 ms, 806 to 1,038
  tableaux built, and 29.2M to 30.8M pairs reported in the new
  `subsumption_agent.pairs_not_reached` and in `undetermined`, with no
  subsumption reported and `complete: false`. At a 10,000 ms budget the number
  of pairs decided is unchanged within run-to-run spread. `pairs_tested` now
  counts tableaux actually built, and the new `pairs_scheduled` is tested
  plus not reached. `budget.binding_bound` used to repeat what the settings
  predicted. It now names the clock that stopped a cut-short phase
  (`"global"`, `"phase"`, or `"none"`), and the prediction moves to the new
  `budget.configured_bound`. The note says which phases each clock stopped,
  and it no longer claims that the ceiling "cannot" fire, since that was
  arithmetic about the tableaux and not about the run.

- **The store gives a literal back as it was written** (#335; the store fix
  is oxigraph/oxigraph#2010 by Fabio Rovai, backported onto the pinned fork
  as rev 6409fa1c). Oxigraph 0.5.9 stored every literal of an XSD datatype it
  could value-encode by value and gave it back in canonical form:
  `"4.0"^^xsd:decimal` came back as `"4"`, `"1"^^xsd:boolean` as `"true"`,
  `"5"^^xsd:int` as `"5"^^xsd:integer`, and `"4.0"` and `"4"` loaded as one
  triple. The pinned store value-encodes a literal only when decoding gives it
  back as written. So `sh:value` and a literal focus node now carry the term as
  written (W3C `core/node/maxExclusive-001` and `minExclusive-001` match their
  expected reports: report match 49 to 51 of 56; gated column 61 and full-tuple
  column 53 unchanged, baseline byte-identical), a load-then-serialise round
  trip no longer rewrites literals, and `asserted.tsv` carries literals as
  written. NOT fixed, because the SPARQL evaluator (`spareval`) is unpatched:
  inside a query `STR("4.0"^^xsd:decimal)` is still `"4"` and
  `DATATYPE("5"^^xsd:int)` still `xsd:integer`, so `sh:pattern "\.0$"` still
  reports `"4.0"^^xsd:decimal`, and `sh:datatype` naming one of the twelve
  integer-derived types or `xsd:dateTimeStamp` is still recorded as not
  evaluated (measured over every XSD datatype; pinned in
  `tests/datatype_preservation_test.rs` and
  `inside_a_query_a_known_datatype_literal_is_still_read_by_value`).

- **A projection-entailment goal written with a literal is asked as written**
  (consequence of #335). Goals are still round-tripped through a store, but the
  store no longer respells `"01"^^xsd:integer` as `"1"`, so a goal `"01"` asked
  of a source that says `"1"` is `ungrounded_in_source`, where it used to come
  back `preserved_asserted`. One value, two terms, which is what the checker
  has always done.

- **A `sh:datatype` skipped for an integer-derived type or `xsd:dateTimeStamp`
  names the real cause.** The skip reason said the store does not preserve the
  datatype; since #335 it does, and what cannot report it is `DATATYPE()` in the
  SPARQL evaluator. The reason now says so (`... so DATATYPE() cannot tell a
  value carrying it from one carrying that type ...`). The set of datatypes and
  every verdict are unchanged, by measurement on the new pin.

- **A datatype the store cannot tell apart is refused inside `sh:or`,
  `sh:not` and `sh:qualifiedValueShape`, as it already was on its own.** The
  store widens xsd:int, xsd:nonNegativeInteger and the other integer-derived
  types (and xsd:dateTimeStamp) to the type they derive from, and the direct
  `sh:datatype` constraint refuses to decide them. A member naming one did
  not: `sh:or` and a qualified minimum reported every conforming value, and
  `sh:not [ sh:datatype xsd:nonNegativeInteger ]` returned `conforms: true`
  over values of exactly that type. Each now records the constraint in
  `skipped_constraints` with the direct path's reason and suppresses the
  verdict. W3C columns unchanged (61, 53).

- **`sh:node` to a shape whose own `sh:datatype` the store cannot tell apart
  is refused rather than answered.** The shape compiler refused such a
  datatype on a property inside the referenced shape and not on the shape
  itself, so every value the store had widened was reported. The `sh:node` is
  now recorded as not evaluated. W3C columns unchanged.

- **A node-level `sh:or` result carries the node shape's `sh:severity`.** It
  was written `"Violation"` whatever the shape declared, and the RDF report
  followed it with `sh:resultSeverity sh:Violation`; it now uses the declared
  term, through the same `severity_name` as every other path (#334). W3C
  columns unchanged.

- **A custom `sh:severity` keeps its namespace in the JSON report** (#334).
  Every path set `severity` to the text after the last `#` of the declared
  IRI, and every reader takes a bare name as `sh:`, so W3C
  `core/misc/severity-002`'s `ex:MySeverity` read back as `sh:MySeverity`
  (one in a slash namespace survived whole only because it has no `#`).
  `sh:Violation`, `sh:Warning` and `sh:Info` are still `"Violation"`,
  `"Warning"` and `"Info"`; any IRI outside the SHACL namespace is now written
  whole, on node-shape, property-shape, qualified and `sh:sparql` results. The
  RDF report already wrote the declared term. W3C full-tuple column 52 to 53
  PASS; gated column unchanged at 61.

- **A value that is not a well-typed literal of D no longer satisfies a
  `sh:datatype D` test anywhere in the SHACL engine** (#333). The test was
  spliced as `DATATYPE(?v) = <D>`, a SPARQL type error for an IRI or blank
  node, and FILTER drops a row whose test errors: an IRI value under `sh:or`
  over datatypes matched no alternative and was never reported, and an IRI
  passed a property shape's `sh:datatype` and a datatype nested under
  `sh:node` or a node-level `sh:or`. Separately, the `sh:or`, `sh:not`,
  `sh:qualifiedValueShape` and `sh:node` member tests lacked the lexical check
  the direct constraints had, so `"none"^^xsd:boolean` counted as an
  xsd:boolean. One helper, `datatype_conforms`, is now spliced at all eight
  sites and cannot error. W3C `core/property/or-datatypes-001` reports 3 of 3
  violations where it reported 1: full-tuple column 51 to 52 PASS, report
  match 48 to 49 of 56, gated column unchanged at 61.

- **`batch` runs `defects`** (#336). It had no arm, so `batch` answered
  `{"error":"unknown batch command: 'defects'"}`, and so did the CLI `defects`
  whenever a daemon was up, since the CLI proxies it there. `defects [path]
  [--limit N]` checks the file alone, or the batch's own store when no path is
  given. The proxy coverage test now lists `defects`. The local CLI `defects`
  checked its file inside the main store, so under persistent storage it
  judged the file together with whatever the store held and left the file's
  triples behind in it; it now uses a store of its own, as the proxied form
  does. No other MCP-only check (`onto_dlp_boundary`, `onto_dl_check`) is a CLI
  command, so none is proxied and none was given a batch arm.

- **`diff` and `drift` no longer hang on a symmetric blank-node graph** (#293).
  Both canonicalised blank nodes through oxrdf's RDFC-1.0, which sets no limit
  on `hash_n_degree_quads` calls, so the cost was factorial: a 7-node
  blank-node clique took 17 to 23 seconds to diff against itself and an 8-node
  clique was still running when killed at 120 seconds. They now use the
  repository's own `canon` module, the same Recommendation gated on the W3C
  suite and bounded by its 4000-call budget; Pizza gets the same canonical
  labels as before. When either snapshot exhausts the budget, both are cut to
  the triples that mention no blank node and the report says so: `exact:
  false`, `approximate_reason`, and the omitted counts (`omitted_old`/
  `omitted_new` for diff, `omitted_v1`/`omitted_v2` for drift). `kgcl_json`
  carries the flag; the `kgcl` CNL format cannot, so it refuses an
  approximate drift and names the formats that can. Every report now carries
  `exact`, true on ordinary input. `canon` itself built all k! neighbour
  permutations before its first budget check, so two identical 11-leaf
  blank-node stars cost 10 s and 1.78 GB to refuse; permutations are now
  generated lazily in the same order, and the same input takes 0.04 s and
  17 MB.

- **Lint and enforce feedback can no longer waive an error, and never drop an
  issue without a record** (#325, reported by @noahgift). After
  `suppress_threshold` dismissals (default 3) an issue was removed whatever its
  severity, leaving only `suppressed_count`, so the orchestrator that loops
  until enforce is clean could dismiss an error three times and read
  "0 violations, 1 suppressed" with no rule, entity or severity anywhere. An
  `error` is now never suppressed or downgraded (a dismissed one stays in
  `issues`/`violations` at `error` and carries `dismissals`); a warning or info
  that reaches the threshold moves to a new `suppressed[]` list with `rule`,
  `entity`, `original_severity`, `dismissals` and `message`. `issue_count`,
  `compliance` and `suppressed_count` are computed as before.
  `tests/feedback_suppression_test.rs` holds it for both tools.

- **A malformed SHACL count bound no longer turns a shape into a no-op** (#321,
  reported by @noahgift). `sh:minCount` fell back to 0 and `sh:maxCount` to
  `u64::MAX` when the bound did not parse, and a bad `sh:qualifiedMinCount` /
  `sh:qualifiedMaxCount` skipped the row in silence, so `sh:minCount "one"` or
  `sh:maxCount -1` over a node with no value returned `conforms: true`. All
  four now go to `skipped_constraints` with the reason, which makes the verdict
  `conforms: null`, as `sh:minLength` already did. The bound must be a
  non-negative `xsd:integer` literal: the datatype is checked because the
  store renders Turtle `1.0` as `"1"^^xsd:decimal`. The verified path
  (`verified: true`) refuses the same bounds before running `oo-shacl`, whose
  `readNat` declined "one" and -1 but evaluated `1.0` as 1. `onto_shacl_check`
  reports every ill-formed count or length literal as `ill_formed_literal`
  with its reason. `tests/shacl_count_bound_test.rs` holds it.

- **`onto_classify_el` is an EL classifier now, and says when its table is not
  complete** (reported by @noahgift in #324). It ran the OWL-RL-ext rules
  under a header saying they were "sufficient for the EL fragment" and returned
  "the full classification table". RL derives through a left-hand conjunction
  or existential only for an individual, so `A ⊑ B, A ⊑ C, B ⊓ C ⊑ D` came back
  without `A ⊑ D`, as did an existential reached through a conjunctive filler,
  a domain, a range or a transitive role (MEASURED: all five missing before,
  all five returned after). The issue's second example,
  `A ⊑ ∃r.B, B ⊑ C, ∃r.C ⊑ D`, was already returned, through `scm-svf1`. The
  read-back also stopped at 100,000 rows with no field to say so: a 460-class
  chain (105,570 pairs) came back as 100,000 after about 420 s; it now
  returns all 105,570 in 5.6 s (both debug builds). The tool now normalises the axioms the tableau's
  parser reads and saturates them with the EL completion rules (CR1-CR4,
  ⊥-propagation, role hierarchy, transitive roles, ranges compiled into
  fillers). The report gains `complete` (true only inside EL with nothing set
  aside), `incompleteness`, `consistent`, `truncated` (no cap remains, always
  false) and `unsatisfiable`; outside EL the RL rules are still unioned in.
  `tests/classify_el_differential_test.rs` checks it against the `owl-dl`
  tableau on 120 generated EL TBoxes (no disagreement; dropping the range
  rule makes it report 6) and against HermiT's
  Pizza classification (every reported pair entailed).

- **The W3C SHACL conformance harness can say no, field by field, and
  ratchets a second, full-tuple column** (reported by @noahgift in #319). It
  compared `sh:conforms` and the set of (focus, source shape, component) and
  collapsed every blank-node source shape to `_:`, so two different property
  shapes compared equal, and nothing showed the comparison could reject
  anything. Blank property shapes are now keyed by parent node shape plus
  `sh:path` (the gated column stays at 61 of 120 PASS). A second column,
  ratcheted on its own in `tests/w3c_shacl_baseline.json`, compares the
  multiset of (focus, path, value, source shape, component, severity) with
  paths compared structurally: 12 of 120 PASS, 48 of the gap being `sh:value`,
  which the engine does not emit (#318). Severity went into the new column and
  not the gated one because it drops the gated column from 61 to 60: the
  engine keeps only the local name of a custom `sh:severity`
  (`core/misc/severity-002`). The header's reason for ignoring severity, that
  the engine did not read `sh:severity`, had been false since #206 and is gone.
  A planted control mutates one PASS case's expected report in each of the six
  fields and requires each copy to be rejected by name.

- **`tools/shacl_differential.py` can no longer go green on nothing**
  (reported by @noahgift in #320). It exited 0 on everything but a FALSE_CLEAN,
  including no cases, no pyshacl and no comparisons, and the CI job's
  case-studies corpus yields 4 pairs that all come back UNDETERMINED. It now
  exits 2 (NOT MEASURED) for a missing or unpinned oracle, a missing engine,
  empty discovery, fewer pairs run than discovered, or no pair compared; plants
  a must-agree control and four mutated copies of pyshacl's report on every run
  and exits 1 if any is misclassified; keys results on (focus, path, severity,
  source shape, component) instead of (focus, path); records pyshacl, rdflib,
  the engine binary's sha256 and every input's sha256; and with `--w3c`
  arbitrates each disagreement against the W3C expected report. CI pins
  pyshacl 0.40.1 and rdflib 7.6.0 and runs the corpus and the W3C suite
  together: 117 pairs, 73 compared, 0 blocking, with 12 W3C-confirmed
  FALSE_CLEANs reported as KNOWN because the conformance ratchet already
  holds each as FAIL. `tools/fol_differential.py`
  (every goal undetermined) and `tools/horn_differential.py` (every case not
  run) had the same exit-0-on-nothing and now exit 2.

- **Default-path SHACL results now carry the value node** (#318, reported by
  @noahgift). The `sh:class`, `sh:datatype`, `sh:nodeKind`, `sh:pattern`,
  `sh:in`, `sh:or`, `sh:not`, length and range queries selected the offending
  value and dropped it, so `value` appeared only on `sh:sparql` results. It is
  now on every result whose query binds it, and on node-shape results as the
  focus node.

## [2.1.0] - 2026-10-23

### Fixed

- **`shacl`, `enforce`, `unpack` and `monitor` exit non-zero on a failing
  verdict** (#323, reported by @noahgift). They printed `conforms: false`, an
  error-severity violation, `certificate_refused` or a blocking watcher and
  exited 0, so `open-ontologies shacl shapes.ttl || exit 1` passed on the data
  it exists to catch. Codes are 0 pass, 1 fail, 2 not determined (`conforms:
  null`, or no checker re-ran the certificate), and each command's `--help`
  lists them. `plan` and `drift` now exit 1 on an error, as `lint` does.
- Preserve carriage returns and CRLF text when importing dataframe rows into the Python engine.
- Report non-object JSON from a configured Python certificate checker as unchecked instead of raising an attribute error.
- Preserve RDF literal datatypes when comparing Python KGCL graph changes, while retaining lexical label and annotation values.
- Python: keep anonymous blank-node identities stable when diffing identical RDF text in `OntologyEngine.diff` and `kgcl_diff`; identical inputs remain parsed and validated.
- Python: serialize RDF triple-term values in SELECT, CONSTRUCT and DESCRIBE query results instead of raising `AttributeError`; ordinary scalar values remain unchanged.
- Python: accept reported blank-node graph names when selecting asserted graphs for Horn reasoning; preserve ordinary graph-name forms and inferred-graph refusal.
- **A module that skipped at collection did not fail the strict Python leg.**
  The entry that added `python/tests/conftest.py` says collection-time skips
  "are caught too, through `pytest_collectreport`". They were seen and not
  failed: the hook rewrote `report.outcome`, and that never reached the exit
  status. MEASURED on pytest 9.0.3 and 9.1.1, under `OO_REQUIRE_FIXTURES=1`,
  with one passing test and one module that skips at collection:
  `1 passed, 1 skipped`, exit 0. Four files in the strict leg skip that way —
  `test_shacl.py`, `test_shacl_vacuous.py`, `test_align.py` and
  `test_vocab_check.py` — so the leg stayed green if their extras went missing.
  The hook now records the skip, and `pytest_sessionfinish` fails the run.
  `python/tests/test_conftest_collection_skip.py` holds it, with a control run
  without the variable.

- **`owl-dl` classifies Pizza exactly as HermiT does, and says when it is not
  complete.** On the canonical `pizza.owl` it returned no subsumptions and 143
  undetermined classes; it now returns HermiT 1.4.3's 500 subsumptions and its
  two unsatisfiable classes, none wrong. The changes, each measured against
  HermiT: absorption of non-atomic left-hand sides (domains, `∀r⁻` rules,
  binary rules), dependency-directed backjumping, subsumers read off each
  class's satisfiability model instead of one tableau per pair of classes,
  `owl:disjointWith` absorbed as `A ⊓ B ⊑ ⊥` (disjointness with `owl:Thing`
  never fired before), anywhere blocking, and parsing of `owl:AllDisjointClasses`,
  `owl:disjointUnionOf` and `owl:equivalentProperty`, which were skipped in
  silence. Over 120 ORE 2015 files across the `el`, `dl` and `pure_dl` tracks
  there is no wrong subsumption and no wrong unsatisfiability claim.
- An unrecognised restriction such as `owl:hasSelf` was read as `⊤`, so
  `Narcissist ≡ ∃loves.Self` made every class a subclass of `Narcissist`. It
  is now an opaque name, which is sound in both positions.
- A subsumption test that ran out of budget was dropped as if refuted, and the
  run still reported `complete: true`; it is now counted in
  `subsumption_agent.undetermined` and named in `budget_exhausted_in`.
- `complete` now requires that every axiom was modelled. Each `owl-dl` run
  reports `search_finished` and `constructs_not_modelled`, which now include
  `owl:hasSelf`, property disjointness, `owl:AllDifferent` and restrictions on
  datatype properties.
- **`align` reads SKOS.** It read `owl:Class` only, so a pure SKOS taxonomy
  produced zero candidates and said nothing about why. A `skos:Concept` is now
  aligned with its preferred, alternative and hidden labels, its
  `skos:broader`/`skos:broaderTransitive` parents, and its `skos:definition`
  shown to the reviewer. An entity that is also an `owl:Class` is read as
  before.
- **A perfect name no longer caps at 0.85, and agreement no longer costs
  confidence.** The weighted sum now averages over the signals that carry
  evidence for the pair (`informative_signals`, `evidence_coverage`), and a
  structural signal counts as support when the two sides share a feature the
  other can name. The old fusion is `--scoring legacy` and reproduces the
  published OAEI Anatomy figure byte for byte; the new default scores F1 0.833
  there at the equivalent threshold. The default auto-apply threshold is 0.95
  under the new scoring (0.85 under legacy), the same strictness on each scale.
- **Ties are reported, never dropped.** A row stable matching kept over an
  equally scored one names the loser under `tied_with`, is marked `ambiguous`,
  and goes to review instead of into the graph. `--cardinality many-to-one`
  keeps several source terms on one coarser target.
- **`crosswalk-certify` compares only what can be compared.** An ancestor with
  no counterpart through the mapping, on either side, is a coverage gap named
  on the row and no longer downgrades it; a SKOS scheme's hierarchy is its
  `skos:broader` closure, so the check can now fail on SKOS input; a row with
  nothing to compare is `not_refuted_nothing_compared` rather than upheld; and
  the SSSOM predicate column never strengthens a claim.
- Encode literal percent characters in mapped IRI components while preserving valid percent escapes.
- Render native SELECT rows as tables with `--human`, including empty results, while preserving JSON output and standard SPARQL binding rendering.
- Reject truncated XML data documents instead of reporting an incomplete prefix as a successful ingestion.
- Recognize explicitly declared OWL properties in Python statistics and structural lint, without counting property declarations as individuals.
- Launch explicitly selected and environment-configured certificate checkers by their verified location, including paths relative to the current directory.
- Preserve zero and false RDF literal values and focus nodes in Python SHACL violation reports instead of rendering them as missing fields.
- Report Python SHACL coverage for property and untyped targeted shapes, using the same inferred graph as validation so actual violations are not replaced by an unmatched-target verdict.
- Keep Python alignment labels and query counts consistent when HNSW insertion rejects a full index or an invalid numeric vector.
- Keep the last active ontology intact when parsing a replacement source, cache, or refresh fails; publish successful replacements in one graph transaction.
- Bound wildcard repository filtering to pattern/filename pairs so repeated stars cannot stall `onto_repo_list`.
- Sanitize quotes and ASCII control bytes in mapped IRI components so valid structured data does not fail RDF ingestion.
- Scope deterministic synthetic row identifiers to the original source stem,
  preserving distinct subjects across sheets and class overrides. Encode source
  names losslessly; identical stems require distinct base IRIs.
- Keep original Turtle error line numbers when applying a local document base.
- Load crosswalk Parquet string columns with either Utf8 or LargeUtf8 offsets, including mixed schemas, so valid rows are not silently discarded.

### Added

- **`crosswalk-probe`** (CLI subcommand and batch verb): carry a crosswalk's
  subsumptions into the target and report the clashes they add. Witness
  individuals make a TBox-only taxonomy able to clash; clashes the target has
  on its own are reported apart. Exits 1 on a contradiction.

### Added

- **OWL 2 functional syntax loads, whatever the file is called.** `src/ofn.rs`
  reads OFN into exactly the triples the W3C "OWL 2 Mapping to RDF Graphs"
  assigns it, and every path that reads a file reaches it: `load`, `validate`,
  `convert`, `lint`, `batch`, `onto_load` with its compile cache,
  `onto_validate` and `onto_convert`. A document is OFN when its first token is
  `Prefix(` or `Ontology(`, so the ORE 2015 reasoner-competition corpus, 1,920
  OFN files published as `.owl` that all died in the RDF/XML parser, now loads,
  and `.ofn` is accepted by name. A construct the reader does not translate
  fails the whole document by name, count and first line, never a silent drop.
  SWRL `DLSafeRule`s become the `swrl:` vocabulary `onto_rules_import` already
  reads. Checked against OWL API 4.5.29 on 93 ORE files across the `dl`, `el`
  and `pure_dl` tracks: all 93 agree once seven documented OWL API habits are
  undone, and none of the seven is a defect in either reader.

- **A named profile hands a client one job's worth of the tool surface** (#263).
  A client aligning two vocabularies has no use for most of what this server
  registers, and every tool it has no use for is one more chance to call the
  wrong one. Nine profiles, selected with `--tool-profile`, with
  `OPEN_ONTOLOGIES_TOOL_PROFILE`, or with `profile` under `[tools]`, in that
  order of precedence. The profile narrows first and the older allow/deny axis
  narrows what is left, so neither can widen the other and naming a tool in
  `--tools-allow` that the profile dropped does not bring it back. The default
  does not move: no profile means every tool this build can serve. An unknown
  name refuses to start rather than falling back to the full surface, because
  publishing the whole catalogue to a deployment that asked for one job's worth
  of it, silently, because someone mistyped a flag, is worth declining to boot
  over. Three counters are reported rather than one, since `remove_unavailable`
  strips feature-gated tools before the operator filter and a single counter
  would report the Cargo feature set as something the profile withheld:
  `compiled_in`, `servable_in_this_build` and `exposed`. Coverage is a gate, not
  a claim: every registered tool must belong to some profile and no profile may
  name a tool that does not exist, both measured from the router, so the next
  tool added carries a failing test until its author files it.

- **Each step of a claimed reasoning trace is labelled** (#264). `onto_trace_label`
  and the `trace-label` verb take a trace in `oo-trace/1`, which is the line a
  `derivations.tsv` from `onto_reason` already carries, so a certificate this
  engine wrote is itself a valid trace. Each step is labelled `entailed` when a
  Lean checker accepted a certificate concluding it, `not_entailed` when a rule
  head could conclude that shape and the graph still does not support it, or
  `outside_the_fragment` when no rule in the table could ever derive it. The
  last two are never merged, exactly as `onto_dlp_boundary` never merges them,
  because they send a reader to different places. Two answers travel per step
  and are also never merged: a step whose reasoning is valid over triples the
  graph does not hold reads `locally_sound_but_premises_not_in_the_store`, which
  is a step reasoning from premises it invented. A supplied rule table earns
  `entailed_under_supplied_rules` and the qualification survives into the family
  word, so a consumer filtering on the family cannot collect conclusions that
  hold only in models satisfying rules nobody checked. `not_entailed` is bounded
  by a table implementing 29 of OWL 2 RL's 78 rules over an open world and the
  report says so, so it never means false.

### Fixed

- XML ingest preserves CDATA and text split by comments or CDATA boundaries,
  and rejects undecodable entities rather than loading a silently empty value.
  Whitespace normalization applies once to the completed field.
- Explicit ingest formats are honored by the local CLI and the MCP ingest/map
  tools rather than silently falling back to filename detection. Omitted formats
  retain extension detection, and unsupported explicit formats return an error.
- Read extraction-scaffold metadata and mapping-generator declarations from
  every loaded graph, so TriG and N-Quads retain the same discovered classes,
  properties, typed extraction checks, and prompt fields as Turtle schemas.
- Materialize documented row-number identifiers in batch and MCP induction
  when no input column identifies the rows. Choose an unused internal field so
  existing `__row` data remains a property instead of merging different rows.

- Render XLSX numeric calendar cells as ISO dateTime values instead of Excel
  serial numbers, respecting the workbook's 1900 or 1904 calendar. Duration
  cells retain their existing representation; calendar cells do not distinguish
  date-only values from midnight dateTimes.
- Parquet ingest formats each non-primitive cell with Arrow's value formatter,
  preserving date and decimal lexical values instead of embedding a debug dump
  of the complete column in every row. Formatting errors fail the import.
- Preserve XLSX header and Parquet schema order during induction so the first
  filled, unique column remains the identifier candidate, as it is for CSV.
- Compare canonical blank node identities in ontology diffs, so unchanged
  anonymous restrictions do not appear as added and removed triples. Anonymous
  structure remains visible when it changes; canonical IDs can shift under edits.

- Validate relative RDF references against the local document base, matching
  loading, conversion, and linting. Encode local file URLs so RDF files under paths with
  spaces, percent signs, or fragment characters resolve relative references
  correctly; explicit Turtle and XML bases retain priority.
- Keep competency-question result excerpts within the existing 800-byte budget
  at a UTF-8 character boundary, so long multilingual descriptions return the
  normal report instead of failing during formatting.
- Treat Unicode strings as strings during the dateTime probe, including mixed
  product names such as `Tシャツ半袖綿素材`, so one-sheet induction can complete
  without slicing through a character. Existing ASCII dateTime checks are retained.
- Emit lowercase RDF lexical values for already-admitted Boolean words in
  declared boolean mappings, including spreadsheet-style case and surrounding
  whitespace, so loaded values compare as booleans. String content and datatype
  inference retain their existing behavior.
- Decode extraction-scaffold annotation literals to their lexical text, so
  language-tagged and escaped class labels, comments, and property labels retain
  their intended prompt fields and label-keyed type checks.
- Save ontology versions as N-Quads and restore their stored format, preserving
  named graphs and repeated facts in separate contexts. Legacy N-Triples
  snapshots remain readable.
- Calculate alignment evaluation metrics and reported sizes from the same
  deduplicated alignment sets as TP/FP/FN, so repeated entries do not lower the
  score of an otherwise identical alignment.


- **The embedding model is loaded once per process rather than once per HTTP
  session** (#262). The HTTP arm hands the same server constructor to
  `StreamableHttpService::new` as a per-session factory, so everything that
  constructor built, every connecting session built again: a tract optimize
  pass over a 470 MB ONNX graph, a second resident copy of that graph, and a
  sha256 over the same file for the configuration fingerprint. Session count
  multiplied both the latency and the resident memory, and nothing about any of
  it can legitimately differ between two sessions handed the same
  configuration. The provider is now built once behind a process-level cache
  and cloned into each session as an `Arc`. Measured on this repository's own
  debug build with the real multilingual MiniLM model, three sessions went from
  43.6 s, 36.5 s and 32.8 s to 46.4 s, 8 ms and 12 ms, and peak resident memory
  for the three went from 2.84 GiB to 1.26 GiB. Sharing is safe because nothing
  in the provider is per-session state: `TextEmbedderProvider` takes `&self`
  down to `SimplePlan::run` and `Tokenizer::encode`, and the OpenAI arm keeps
  its only interior mutability in an atomic. The fingerprint is cached in the
  same value and taken at the same instant as the model, because a shared model
  with a per-session fingerprint would stamp a replaced file's identity onto
  vectors the old resident model produced, which is the corruption the
  fingerprint exists to catch. `embed_fingerprint::fingerprint` itself stays
  uncached, since a direct caller is asking what is on disk now. The cache is
  keyed by the resolved configuration rather than held in one process-wide
  cell, so a second server configured for a different model is not handed the
  first one's. The load stays eager: it is what lets the fingerprint and the
  model be read at one instant, and the vector store needs the fingerprint
  before `load_from_db` runs. The vector store itself is deliberately not
  shared, because `onto_embed` and `onto_hnsw_build` mutate it and one store
  across all sessions would change what the server does rather than what it
  costs. Behaviour is otherwise unchanged: the same log line per session, the
  same `Ok(None)` when the model files are absent, and no effect at all on a
  build without the `embeddings` feature.

- **`onto_temporal_conflicts` no longer files a withdrawn assertion as a live
  contradiction partner** (#128). The tool takes no `as_of` and read the
  validity map after the lineage pass, so a retracted graph carried its
  retractors, but the pair classification never looked at them: a graph a
  `temporal:retracts` link had withdrawn was compared on its valid period
  like any live one, and the disjointness pair it belonged to landed in
  `contradictions` or in `non_overlapping`, history reported as news, while
  `onto_temporal_snapshot` at any `as_of` from the retraction on filed the
  same graph under `retracted`. Same shape as the two defects fixed before
  it: an empty period was a contradiction partner before #118, and a
  correction was one before #109. The rule those two applied applies here,
  an asserted fact about standing pre-empts the period comparison. Such a
  pair now lands in `retracted`, with `retracted_count`, present only when
  non-empty like `corrections`; each row keeps the subject, types, periods
  and graphs every bucket carries and names the withdrawn side, the graph
  that retracts it and the `recordedAt` that was recorded, in the snapshot's
  own row shape. The pair moves, it does not leave: dropping the retracted
  graph from the comparison would make `contradiction_count` smaller for a
  reason the output never states. Retraction is checked before supersession,
  the snapshot's order, so a graph both superseded and retracted is retracted
  in both tools. With no `as_of` no instant on the recorded axis is asked
  about, so "retracted" here means a retraction is RECORDED, whenever it
  was: one recorded after every period in the store withdraws, and an
  undated retractor withdraws full stop, as it does at every `as_of` the
  snapshot is given. That is a different question from the snapshot's, and
  the `note` says so next to the count. Four tests pin the four decisions,
  the first of them the issue's own example, which answered
  `contradiction_count: 1` before this change. `semantics_version` stays
  `temporal/2`: a store that writes no `retracts` link answers exactly as it
  did. Found and analysed on #128 by nicolas-geysse, who also framed the four
  decisions this takes.

## [2.0.1] - 2026-09-28

### Fixed

- **A request sent before `initialize` no longer ends the MCP server** (#260).
  rmcp's handshake reads messages itself until it sees `initialize`, answers a
  pre-initialize `ping` and turns away everything else
  (rmcp-1.4.0/src/service/server.rs:191 and :200), so `serve` returned
  `ExpectedInitializeRequest`, `main.rs:1867` propagated it with `?`, and the
  client read the exit as EOF while waiting on its own `initialize`. One line
  was enough: a client whose first message was
  `{"jsonrpc":"2.0","id":1,"method":"server/discover","params":{}}` never got
  as far as the handshake. That same request one message later is answered
  -32601 by rmcp's default `on_custom_request` and costs nothing, so arrival
  order was the whole difference between a reply and a dead process. The stdio
  transport is now wrapped: a pre-initialize request is answered with a
  JSON-RPC error, -32601 for an unknown method so the reply matches what the
  post-handshake path already returns and -32600 for a known MCP method sent
  out of order, and a pre-initialize notification is dropped. Nothing changes
  after `initialize`. Measured on both rmcp versions in the registry, 1.4.0 and
  1.8.0: unguarded, both reject the reported byte sequence; guarded, both
  complete the handshake, so the version bump was not the fix it looked like.

## [2.0.0] - 2026-09-22

A major number because the engine now answers three questions it could not
answer before, and because every checker it ships can say which binary it is.

### Added

- **A crosswalk's match type is checked, not asserted.** `crosswalk-certify`
  reasons over each side alone, translates the entailed ancestors through the
  mapping itself, and reports the tightest SKOS predicate the evidence supports.
  An `exactMatch` the entailments do not support comes back downgraded with the
  reason. Output is valid SSSOM with extra columns, so existing tooling reads it
  unchanged.
- **What cannot map is named.** A source term with no row, and an ancestor with
  no image in the target, both travel in the same file. That second case is the
  one that disappears from every crosswalk export today.
- **A contradiction probe.** The translated claims are carried into the target
  and reasoned over. A clash means the target denies what the mapping carried
  in, which is a disagreement and not a granularity gap.
- **Modules that reason alone, with k-of-n promotion.** Each module keeps its
  own store, so two contexts may disagree without either becoming inconsistent.
  A fact earns "true everywhere" when k of n modules entail it independently.
  The report states that agreement is a count and not a proof.
- **A numeric certificate.** `oo-matcert` recomputes a matrix product from the
  definition and discharges `MatCert.mul_of_check`. Integers only, in core Lean,
  under the no-dependency rule. Freivalds is offered as an O(n²) opinion with
  its bound printed, and the floating-point path reports a tolerance and names
  no theorem, because a proof over the reals says nothing about IEEE-754.
- **Every checker names the binary that is running** (#204). `--version` and a
  `checker` block carrying the name, the Lean toolchain and the SHA-256 of the
  file the process is running from, matchable against the release `SHASUMS.txt`.
- **The certified token says which artefact was accepted** (#164). It carries
  the digest of the inputs the accepting run was handed, and is no longer `Copy`.
- **The verified SHACL evaluator is reachable from the command line** (#203).
- **The SHACL compiler names what it ignores** (#206), instead of discarding
  `sh:severity` and `sh:message` in silence.
- **Ten clash fixtures with near-miss twins** (#160), so every detector is
  exercised by a graph written to trip it and a control that must stay clean.

### Changed

- The release refuses a tag that does not carry the version it claims, and
  refuses to publish a binary whose `status` disagrees with its tag. Eleven
  historical tags did not, including v1.6.0, which reports 1.5.0.
- The try page uses the palette of the figures beside it.
- The front-page graph uses the width of its panel, and no two labels overlap.

### Fixed

- `Cargo.toml` said 1.5.0 under the v1.6.0 tag (#248).
- Two tests raced over shared files; one wrote a script while a sibling forked,
  which Linux answers with `ETXTBSY`.
- The HQDM panel heading overlapped the right column in browsers whose fonts
  render wider than Chrome's.


## [1.6.0] - 2026-09-21

### Added
- **The release ships the checkers.** `oo-cert`, `oo-horn`, the first-order resolution checker and
  `oo-lrat` are built for `x86_64-unknown-linux-gnu` and published as release assets, with their
  digests in `SHASUMS.txt` and build provenance attested alongside the engine. Until now the
  release carried the engine and not the thing that checks it, so "hand the reviewer a proof they
  can check" required that reviewer to install elan and build Lean first.
- **The hosted demo runs the whole loop.** `web/try` induces an ontology from a sheet, then lets a
  visitor add one line to it, reasons, writes a certificate, has `oo-cert` accept it, and then
  forges one conclusion and hands the same checker the same premises. Measured on the bundled
  `staff.csv`: one `rdfs:subClassOf` gives 14 derivations, `oo-cert` exits 0 with
  `OOCert.certificate_sound`, and the forged copy exits 1 naming `rdfs9`.


## [1.5.0] - 2026-09-20

1.4.0 and 1.4.1 were tagged without a section of their own; their entries are among the ones
below, which cover everything since 1.3.0. New in this tag:

### Added
- **One sheet in, one ontology out.** `onto_induce` (and `induce` in batch) reads one data sheet
  and induces an OWL class with typed properties, a SHACL shape the rows satisfy by construction,
  and a loading mapping, with a sentence of evidence per induced statement. Cardinality is a shape
  and never `owl:FunctionalProperty`; observed ranges are reported, never constrained; numbered
  columns are one multi-valued property. The row loader now mints a cell outside its datatype's
  lexical space as a plain string, so an ill-typed literal cannot slip past `sh:datatype`. (#233)
- **`web/try/`, the "try it here" page**: one function running the pinned release binary in batch
  mode; drop a sheet, read the evidence, edit a cell, re-check. (#233)
- **A verified first-order resolution calculus, `lean/Fo`, and `oo-resolution`.** `onto_fol_prove`
  sends OWL 2 RL ontologies to the prover as clauses, translates Vampire's refutation into the
  certificate format and has it checked: the ninth verdict word `refutation_certified` rests on
  `Fo.unsat_of_check`. (#224, #225, #226, #227; decision 0005, second addendum)
- **A verified LRAT checker, `lean/Lrat` and `oo-lrat`**, so a SAT solver's `unsat` is a proof and
  not an opinion; picosat traces are translated to LRAT. (#222)
- **`mu`, the tenth verdict word.** A goal that puts in class position a term the ontology never
  uses as a class is returned unasked before any prover runs, with the term, its position and what
  the file does call it. (#232)
- **The checker names the theorem.** A `Certified` token carries the theorem the checker printed,
  never the caller's guess. (#220)
- **HQDM audited, both shipped renderings**, drawn side by side with the evidence recomputed by a
  test; the second panel intersects this engine's undetermined set with HermiT's list. (#219, #230)
- **The front-page figure reads its prover run** and has a sixth beat for the unasked question. (#229)

### Changed
- **SHACL: a node shape's own value constraints are evaluated** against the focus node for all four
  target forms (W3C core suite: pass 35 → 61, fail 17 → 15). (#231)
- CI installs `hnswlib` with `--no-cache` and `HNSWLIB_NO_NATIVE=1`; the cross-runner built-wheel
  cache was the source of the `python` job's SIGILL. (#223)
- Windows: the fake checker used by the verdict tests survives cmd.exe's quoting. (#220)


### Added
- **A module carries a theorem; a slice carries a measurement.** `onto_module_extract` computes a
  syntactic locality module over a signature: `⊥`, `⊤` or the iterated `⊥⊤*`, the standard OWL API
  algorithm. Unlike `onto_segment_retrieve`, whose loss then has to be measured by
  `onto_closure_diff`, a locality module CANNOT lose an entailment over its signature, and the
  difference is a theorem rather than a metric (Cuenca Grau, Horrocks, Kazakov and Sattler, JAIR 31,
  2008). That theorem is CITED and is not machine-checked, nothing under `lean/` being about
  locality, so the report names a paper and never a Lean theorem, and
  `the_module_report_never_names_a_lean_theorem` asserts that over the serialised report. What can
  be checked is the consequence: `verify_out_dir` reasons the ontology and the module to a fixpoint
  through the existing closure diff and reports every conclusion over the signature the module does
  not reach, which must be none. Measured on `benchmark/reference/pizza-reference.owl`: 238 of 1,345
  axioms and 510 of 2,332 triples, nothing unclassified, and zero of the 2,583 differences lost
  over the signature. The locality test is written per
  axiom type and an axiom that cannot be classified is INCLUDED rather than dropped, since any `M'`
  with `M ⊆ M' ⊆ O` keeps the coverage property; the kinds and counts are in the payload so a small
  module and an unreadable one cannot render the same. The negative test is the one that matters:
  a naive slice keeping every triple that MENTIONS a signature term is five triples against the
  module's four and has lost `Cat ⊑ LivingThing`, because the chain runs through an axiom that
  mentions neither signature term. Running the verification found two places where the OWL 2 direct
  semantics and this engine's rule table disagree, both now resolved towards the rule table, and one
  of them (`X rdf:type owl:Thing`, a tautology the table does not regenerate) was not predicted.
- **`onto_conservative_check`, and the same check inside `onto_plan`.** Does adding these axioms
  change anything the ontology already said, over the names it already used? It is
  `closure_diff` run in the extension direction: source `base ∪ extension`, projection `base`, and
  the difference restricted to the old signature, with the rule and the premises the base lacked
  already attached by the existing code. A non-conservative extension is a FINDING and never an
  error, and every plan now carries a `conservativity` block that either has the answer or says it
  did not look, because a missing block and a clean block read the same to a dashboard. This is the
  only part of a plan that is about MEANING: one `rdfs:domain` triple retypes every existing
  individual of that property while adding no class, removing nothing, and scoring `low` risk.
  THE FRAGMENT IS NAMED IN THE PAYLOAD. What is computed is conservativity with respect to the Horn
  rule table the engine evaluates. It is not deductive conservativity in a description logic
  (ExpTime-complete for `EL`, 2ExpTime-complete for `ALC`, undecidable for `ALCQIO`) and not model
  conservativity (undecidable already for `EL`), so the verdict field is `conservativity_verdict`
  with four words, the boolean beside it is `conservative_under_rule_table` and is null when
  undecided, and there is deliberately no field called `conservative`. See decision 0011.
- `projection_entailment::skolemise_with_prefix`, so two graphs that are about to be merged can be
  skolemised without `_:b0` on both sides becoming one IRI naming two different existentials.
  `skolemise` is unchanged for every existing caller.
### Fixed
- **Reasoning and SHACL read every graph, so a bi-temporal store was judged over a state that
  never existed (#108).** `Reasoner::run` read the store through `GraphStore::all_triples`, which
  iterates every quad and drops the graph name, and `ShaclValidator::validate` read it through
  `sparql_select_union`, which makes the default graph the union of every graph. Neither had an
  argument that could change it. On the module's own example — `:HEK293` adherent until
  2026-05-01 in `:g1`, suspension from 2026-05-01 in `:g2`, two half-open periods that MEET and
  share no instant — `onto_temporal_conflicts` filed a correction and reported zero
  contradictions, while `onto_reason` reported a `cax-dw` disjointness clash and `onto_shacl`
  reported a `sh:maxCount` violation. Both verdicts were about a moment that never occurred.

  This is the failure mode a certificate cannot catch, and that is why it was worth the size of
  the change. Run with `certificate_dir`, the clash above wrote a `refutation.tsv` that `oo-refute
  check` ACCEPTS: a machine-checked `unsatisfiable_under_disjointness` over two versions that
  never coexisted. The certificate is not wrong. `OOCert.certificate_sound` quantifies over the
  triples in `asserted.tsv`, they were all in the store, every derivation followed, and the Lean
  checker is telling the truth. `asserted.tsv` was the wrong graph, and no checker in this
  project can see that far.

  Three things changed. **The scope is a value.** `crate::graph::ReadScope` says which graphs a
  run may read; `GraphStore::triples_in_scope` and `sparql_select_scoped` read exactly those and
  no others, by dataset selection rather than by copying, so cross-graph joins keep working and a
  scoped run costs no extra memory. The named-graph restriction is applied to a query's available
  named graphs as well as to its default graph, so a `sh:sparql` constraint cannot name its way
  back out. **The scope is refused rather than guessed.** `onto_reason` and `onto_shacl` take
  `valid_at`, `as_of` and `all_versions`; over a store that describes its named graphs with the
  temporal vocabulary, a run with none of them is refused with a message naming the way out. A
  store that uses no temporal vocabulary is unaffected under every request and answers exactly as
  it did at 1.3.0. **This is a behaviour change for a bi-temporal store**: a call that used to
  return a verdict now returns an error until the caller says which question it is asking.
  **The scope is evidence.** Every report carries `scope`, and every certificate directory now
  also gets `scope.tsv` (`oo-scope/1`), one line per graph read and one per graph deliberately
  not read. No Lean checker reads it; it is a record a person or a script can check against the
  store, and its value is that the selection is no longer invisible.

  Four decisions the issue asked for, taken and visible in the manifest: membership is exactly the
  snapshot's `in_scope` set; the default graph is in wholesale, because it holds the schema (and
  therefore, admitted rather than hidden, the validity metadata lands in the reasoner's closure —
  `docs/trusted-computing-base.md` item 13); a graph holding this engine's own materialised
  inferences is dropped and the drop is recorded, which closes the across-run inference leak of
  TCB item 5 for scoped runs; and NO run over a versioned store MATERIALISES, scoped or
  `all_versions`, and it says so rather than dropping the flag. There is nowhere in such a store
  that a conclusion can be written without becoming an axiom of every snapshot: the default graph
  is in scope at every instant because it is timeless, and so is an inference graph carrying no
  validity description. A snapshot's conclusions held at one instant and would be read at all of
  them; an `all_versions` closure was drawn from a state that held at no instant, and writing that
  in is this same leak arriving through the exit rather than the entrance. The CLI and the batch
  runner make any invocation carrying a scope argument a dry run; over MCP, pass
  `materialize: false`. A snapshot
  that selects no graph returns `conforms: null` with its own reason instead of conforming
  vacuously. A temporal description written into a named graph, where `Temporal::validities` cannot
  read it, is refused rather than silently treated as an undescribed and therefore timeless store.
  Scoped runs are not available for `owl-dl`, whose tableaux path still reads
  `GraphStore::all_triples`, and asking for one is refused rather than ignored.
  `onto_extend` chains both tools, takes no scope arguments of its own, and inherits the refusal:
  over a versioned store it returns the error rather than a pipeline report, and the snapshot has
  to be run through the two tools directly. `onto_reason_incremental` has no snapshot form either
  — it reads the union through `sparql_select_union` and materialises into the default graph —
  and is refused over a versioned store unless `all_versions: true` says the union was meant;
  leaving it ungated would have made the gate on `onto_reason` a suggestion.
  `tests/temporal_scope_test.rs` holds the reproduction and every gate.
- **A front-page claim was gated by a test that ran nowhere, and now runs in CI.** `README.md`
  reported that the cross-kernel differential "reports zero divergent rows", and
  `tests/cross_kernel_differential_test.rs` does require exactly that and fails on any row at
  all. No workflow ran it. Its `skip()` wants lake AND Poly/ML: the `build` job has neither, so
  it skipped there, and the `lean` job, which has lake, invoked the file from no leg. A skipped
  test reports `ok`. `docs/ci-gates.md` listed this under "What is still open" and decision 0008
  carried a "Not run in CI" bullet, so it was known, written down, and unable to fail.

  What CI installs is NOT Isabelle, and the old reasoning that it would have to be is what kept
  this open. `isabelle/driver/oo_horn_generated.ML` is committed, so the missing piece was a
  compiler for it: Isabelle publishes Poly/ML as a 39 MB component, pinned here by SHA-256,
  cached, and the same 5.9.2-2 build that generated that file, so CI and the developer machine
  run one compiler and not two. Not `apt-get install polyml`, which was checked rather than
  assumed because `prover9` having no apt candidate on noble broke this job once already: Ubuntu
  noble carries 5.7.1 and ships `/usr/bin/poly` and `libpolymain.a` with no `libpolyml.a`, so
  there is nothing to link against, and both `poly_dir()` and `build_native.sh` now say so by
  name rather than failing in the linker. `isabelle/build_native.sh` was macOS-only, looking for
  `libgmp.dylib` and an app bundle under `/Applications`; it now takes `POLYDIR`, finds gmp in
  either shape or as the bundled versioned copy, adds `-lpthread -lm -ldl` on Linux only because
  macOS has no libdl to pass, and prints the linker's stderr on failure instead of discarding it.

- **The `build` job could not fail on a failing test, and this branch proved it by accident.**
  `cargo test -- --nocapture 2>&1 | tee cargo-test.log` in a `run:` block is `bash -e` without
  `pipefail`, so the step's exit status was `tee`'s. The first CI run of this work carried a test
  that failed: the Linux leg printed `test result: FAILED. 2 passed; 1 failed` in its own log and
  reported SUCCESS, while the Windows leg, whose default shell keeps cargo's exit code, failed on
  the same test. The job that runs the whole suite on two platforms was not a gate on one of them.
  `shell: bash` and `set -o pipefail`, which is what the skip-counter step below it already does
  and for the same reason.

- **A skip in CI is now a failure even in a file no job invokes.** `common::skip_unless` already
  panicked under `OO_REQUIRE_FIXTURES=1` and twenty legs already set it, so no second variable is
  added: a second name for an existing mechanism is a second thing to forget. What that mechanism
  cannot see is a test file that runs nowhere, which is what this defect was.
  `tests/ci_gate_coverage_test.rs` requires every `tests/*.rs` with a skip path to be strict in
  some workflow or on a written exception list with its reason, refuses an exception for a file
  that no longer skips or that is strict after all, holds `docs/ci-gates.md`'s table against what
  the workflows actually say, and fails on any test printing the `SKIPPED_FIXTURE:` marker by hand
  rather than through the helper. Five files are excepted, each because CI deliberately does not
  carry what they need. It does NOT make every file strict: a contributor without Poly/ML must
  still be able to run `cargo test` and get a pass, and can.

- **The corpus figures in the documents are derived rather than typed.** Three documents quoted
  this corpus and none of them had measured the tree they were committed to. The 47-of-1,718 and
  the zero that replaced it were measured on the shallow corpus; the 54-of-2,075 was measured on a
  branch cut before the binding fix. The two were authored eleven minutes apart and merged
  separately, so the combination nobody ran was the deep corpus under the fixed checker, which is
  the combination the README asserted a result for. Measured now, in CI: **2,075 certificates, 402
  accepted by both, 1,134 rejected by both, 539 unparseable on both, and ZERO divergent**, with 332
  rows carrying a binding decision 0008 refuses and both kernels refusing every one. The shape of
  the shallow result repeats exactly: 1,080 plus 54 is 1,134, and the accepted and unparseable
  counts did not move. `the_corpus_exercises_prefix_visibility_at_depth` now formats the corpus
  size, its depth, its fan-out and its prefix-visibility count out of the measurement and fails if
  `README.md` or `docs/reasoning-systems-inventory.md` says anything else, so a growing corpus
  fails until the prose is corrected and a correction that reaches one document out of two fails
  as well. `isabelle/README.md`'s per-bucket counts are deleted rather than corrected: that file
  already said the numbers belong in the test output, three sections before writing them out.

### Changed
- **A certified verdict is now unconstructible without the evidence, so laundering one is a
  compile error rather than a test failure.** The discipline that `model_checked` requires
  `checker_exit == 0`, that `preserved_checked` requires an accepted `oo-cert` run, and that
  `checked` requires a zero exit code off a Lean binary, used to be carried by comments saying
  "the ONE place this word is produced" and by tests that walked a serialised report looking for
  a checked word with nothing behind it. Those tests were right and they still run. They were
  also incomplete by construction: a new module that formatted `"model_checked"` in a new place
  passed every one of them until somebody noticed and pointed a guard at it. `src/verdict.rs`
  now holds the whole certified vocabulary. `Certified` has a private field and no constructor,
  `CheckerRun` has private fields and one constructor that SPAWNS the checker and reads its exit
  status, and `CheckerRun::accepted` is the only function in the crate that returns a `Certified`
  and returns `None` on any non-zero exit. Every certified variant carries one:
  `FolVerdict::ModelChecked`, `GoalVerdict::PreservedChecked`,
  `GoalVerdict::PreservedUnderSuppliedRulesChecked`, `ClosureVerdict::Checked`,
  `Warrant::Checked`, `CheckerStatus::Accepted` and `OwlReading`. The theorem name travels
  inside the token rather than beside it, so `OOCert.certificate_sound`,
  `OOCert.horn_certificate_sound` and `Fol.satisfiable_of_check` are unspeakable on a path that
  did not run a checker either. Six `compile_fail` doctests run under `cargo test` and fail if
  any of that stops being true; the induced error is E0451, "field `theorem` of struct
  `Certified` is private". None of these types implements `Deserialize`, because parsing
  `"preserved_checked"` out of somebody else's JSON is not the same act as earning it and a
  derive would be a public constructor for the certified state; reports are read back as
  `serde_json::Value`, which is what every caller already did. The WIRE FORMAT is unchanged:
  `Serialize` is hand-written to emit the same bare string the derive emitted, verified
  byte-for-byte against a binary built from the previous commit over `preserve`, `fol-model`,
  `closure-diff`, `reason`, `reason --rules`, `rules-import` and three MCP `tools/call`
  responses.
- **The MCP server no longer advertises eight tools it cannot serve.** `onto_plugin_list`,
  `onto_plugin_call`, `onto_embed`, `onto_hnsw_build`, `onto_search`, `onto_similarity`,
  `onto_import_schema` and `onto_sql_ingest` each have a body that is
  `#[cfg(not(feature = ...))] { return "Compiled without X feature" }`, so on a default build
  every call to one of them fails for every input. They were listed in `tools/list` anyway: a
  client read a description about embeddings or a Postgres URL, called the tool, and got an
  error that had nothing to do with what it asked. `toolfilter::remove_unavailable` now drops
  their routes before the operator's own filter and independently of its mode, so a default
  build advertises 106 of the 114 registered tools and says which eight are missing and which
  Cargo feature brings each one back. The server's instructions string used to state two
  hand-typed totals, 114 and 112, neither of which was the number the router advertised, and to
  promise that the eight WERE advertised; it is formatted from `tool_router.list_all()` now, so
  there is no literal left to go stale.

- **The bridge to the specification was prose. It is a theorem.** `lean/OOCert/Conforming.lean`
  formalises an OWL 2 RDF-Based interpretation in core Lean as `OOCert.Interpretation`: the parts
  of RBS Table 5.1, with `IR` as the carrier type so that the table's `IP ⊆ IR`, `IC ⊆ IR`,
  `ICEXT(x) ⊆ IR` and `IEXT(x) ⊆ IR × IR` hold by typing, plus `IS`, `IL`, the blank-node
  assignment of RDF 1.1 Semantics section 5.1, and `ICEXT` and `IC` as definitions per section 9.
  Truth is section 5's clause with its `I(p) is in IP` conjunct, stated as the specification
  states it. `OOCert.Conforming` collects thirty fields, twenty-nine of them a quoted cell and the
  thirtieth Table 5.1's `IR ≠ ∅`: Table 5.8 in both directions, Tables 5.9, 5.12 and 5.13 forward only, Table 5.6's
  three restriction rows with the outer `if-then` and the consequent equality, the typing rows of
  Tables 5.2 and 5.3, Tables 5.4 and 5.5 forward, and five axiomatic triples.
  `OOCert.Conforming.toW3C` proves that every such interpretation carries `W3C` at full strength,
  `OOCert.Conforming.toW3CModel` carries that to `W3CModel` including proving that every `Chain G`
  list is a semantic sequence in the specification's sense, and
  `OOCert.certificate_conforming_sound` is the sentence `certificate_w3c_sound`'s docstring says
  of itself that it is not: a checked certificate's conclusions hold in every conforming
  interpretation of the asserted graph. Its statement mentions no structure of this repository's
  invention.
  **The five `IP` memberships the old bridge assumed are discharged, not moved.** Each is a field
  asserting one axiomatic triple whose own predicate is the wanted term, so the truth clause hands
  the fact back as the triple's first conjunct: `rdf:type rdf:type rdf:Property .`,
  `rdfs:Datatype rdfs:subClassOf rdfs:Class .`,
  `rdfs:isDefinedBy rdfs:subPropertyOf rdfs:seeAlso .`,
  `rdf:type rdfs:domain rdfs:Resource .` and `rdf:type rdfs:range rdfs:Class .`. Taking them at all
  is licensed by RBS Definition 4.2, RBS section 4.2 and RDF 1.1 section 9, quoted in the file.
  **One of the five was previously sourced to the wrong triple.** `W3C.lean`'s table gave
  `I(rdfs:range) ∈ IP` the source `rdfs:range rdfs:domain rdf:Property .` "whose truth puts its own
  predicate in `IP`"; that triple's predicate is `rdfs:domain`, so its truth gives
  `I(rdfs:domain) ∈ IP` and reaching `rdfs:range` from it needs a further step the entry omits. The
  fact is true and the route was wrong; the correction is recorded at both files rather than
  applied silently.
  `lean/OOCert/ConformingWitness.lean` exhibits a two-element interpretation satisfying every one
  of those conditions, every RDF axiom of RDF 1.1 section 8 and every RDFS axiomatic triple of
  section 9 (fifty-four, checked by `decide`), and three identity rows of RBS Table 5.2 that
  `W3CWitness.lean`'s `live` records itself as violating. Table 5.8 is alive there in both
  directions and CONSTRAINING: `IEXT(I(rdfs:subClassOf))` holds three of four possible pairs, the
  missing one excluded by the forward direction and one of the present ones forced by the backward
  direction, both checked. The eleven OWL-vocabulary extensions are empty there and
  `two_dead_fields` says so as a theorem; `two_violates_these_known_rows` records the Table 5.2 row
  it breaks. The file also carries one non-entailment and one entailment (`rdfs9` at an instance),
  so `ConformingEntails` is neither empty nor everything.
  **What is still not a theorem**, stated at the top of the file rather than at the bottom: that
  `Conforming`'s field list is a SUBSET of the Recommendation's conditions. A subset is the safe
  direction, which is why it is allowed, and a reader checks it cell by cell. One modelling
  decision does NOT run in the safe direction and is named at its field: `IL` is total, following
  RBS section 4.2's wording rather than RDF 1.1 section 5's, so interpretations in which a literal
  fails to denote are outside the claim; closing that needs a term-occurrence lemma about
  `checkStep` that nobody has written. One reading is load-bearing and flagged: RBS Table 5.4 at
  `n = 0`, which `Rules.lean`'s `takeChain` and `Semantics.lean`'s `Model.int` already depend on.
  `Conditions`, `Interp`, `Model`, `Entails` and `certificate_sound` are untouched, and
  `Conforming.lean` pins all twenty-three fields of `Conditions` and all five of `Model` with
  `#guard_msgs` on their constructors, so a change to any of them breaks the build.
- **A binding is data, and a certificate that admits two readings is refused.** Running the
  Lean checker in `lean/OOCert/Horn.lean` and the independent Isabelle/HOL one in `isabelle/`
  over 1,718 certificates found 47 rows where the two disagreed, always in the same direction
  and always from one cause: Isabelle validated the binding list as a data structure and Lean
  did not. Neither checker was unsound, because Lean's acceptances held in Lean's own theorem:
  `EntailsR` quantifies over every total substitution. So the defect was in the FORMAT, which
  said nothing about a repeated binding key or an incomplete binding. `checkHornStep` now
  requires the binding to have distinct keys and to cover every variable the cited rule
  mentions, body and head, and the divergence is 47 rows to 0: 349 accepted by both and 465
  unparseable on both are unchanged, and the 47 moved into rejected-by-both, 857 to 904. The
  corpus test now requires both kernels to refuse each of the 286 rows carrying a malformed
  binding, so the analysis that used to excuse a disagreement is a gate that can fail. The
  refusals are strictness with
  no soundness content: `horn_certificate_sound`, `horn_certificate_sound_fo` and
  `SatRuleFO.to_SatRule` are unchanged in statement and in axiom footprint, and the new material
  adds no axiom to either, being free of the `Classical.choice` that `horn_certificate_sound`
  uses. What the checks buy is stated as `OOCert.wellFormed_determines_instantiation` instead,
  and it is existence AND uniqueness, one half per refusal. Read the binding as a set of demands,
  "this variable is that term", one per written pair: distinct keys make those demands
  SATISFIABLE, and coverage makes every substitution satisfying them instantiate the rule the
  SAME WAY. So the certificate has one meaning rather than one per checker. The existence half is
  why a repeated key is refused rather than resolved by a normative tie-break: two demands on one
  variable are met by no total substitution at all, so first-wins and last-wins are not two
  readings of such a certificate but two ways of discarding half of it
  (`no_substitution_extends_a_duplicate_key`). **A binding for a variable the rule
  never mentions is still accepted.** No Isabelle theory is touched, because it was written from the
  W3C sources without reading the Lean and is worth nothing once it is edited to agree.
  `reason --rules` structurally cannot emit either refused shape, and
  `no_emitted_binding_is_one_the_format_now_refuses` checks that against the bytes. See
  [decision 0008](docs/decisions/0008-a-binding-is-data-and-evidence-admits-one-reading.md).
  This does NOT make a conclusion writable RDF: binding `z` to the bare term `z` is required and
  still accepted, and `the_refusal_costs_no_certificate_anybody_meant` pins that boundary rather
  than letting it be assumed away.

### Added
- **A prover's refutation is read back and re-checked, and it is still an oracle opinion.**
  `src/tstp.rs` parses the TSTP derivation Vampire or E prints, and `fol-prove` /
  `onto_fol_prove` / a second column in `tools/fol_differential.py` report on it. Three things
  are established and each costs more than the last. **The prover refuted OUR problem**: every
  leaf is matched against the emitted problem file by the name its own `file('…', NAME)`
  annotation gives, by the PARSED formula, and by the ROLE, so a prover pointed at a stale file,
  a file edited since under the same names, or one whose conjecture was presented as an axiom is
  caught. **The derivation is a well-founded DAG ending in `$false`**: every parent resolves, no
  name is used twice, the relation is acyclic, and nodes the empty clause does not depend on are
  counted and excluded. **Some steps are recomputed**: binary resolution, subsumption resolution
  in its three spellings (whose conclusion IS the binary resolvent, because the side clause's
  remainder is contained in the main clause's), factoring, duplicate literal removal, flattening,
  trivial inequality removal, equality resolution, and the negation of the conjecture, each
  replayed with a syntactic unifier with an occurs check and compared up to a bijective renaming
  of variables. **Everything else is named and counted as unchecked with a reason**:
  clausification, Skolemisation, AVATAR splitting, every SAT-solver step, and every step of E's
  whose premise is an inline inference record and so carries no formula. Eight verdict words,
  and **an unchecked step prevents the strongest one**, which is
  `refutation_fully_replayed` and is still NOT `unsatisfiable`: the calculus's soundness is
  machine-checked nowhere in `lean/` and the replayer is ordinary Rust. A step whose rule IS
  implemented and still does not reconstruct gets its own word,
  `refutation_step_not_reconstructed`, because filing it under "unchecked" would let a forged
  step hide behind a rule name and filing it under "rejected" would accuse someone else's prover
  on this module's word alone. Measured over FOAF, 181 claimed entailments, one problem each:
  Vampire 5.1.0 refuted all 181 with 1279 of 3314 steps replayed, E 3.2.5 refuted all 181 with
  181 of 4644, all 534 leaves matched on both sides, nothing rejected. The order-of-magnitude gap
  is structural: Vampire attaches a conclusion to every inference, E nests inference records that
  carry none. Negative tests take a genuine Vampire refutation apart one mutation at a time — a
  changed leaf, a leaf naming a formula the problem lacks, a conjecture relabelled as an axiom, a
  dangling parent, a cycle, a duplicated name, a resolvent that is not the resolvent, a forged
  negated conjecture, a resolution needing a cyclic binding — and each must be caught by the field
  meant to catch it. See the addendum to
  [decision 0005](docs/decisions/0005-a-prover-is-an-oracle-and-a-translation-is-a-theorem.md).
- **`--atp vampire` has actually been run.** `docs/first-order-export.md` said the Vampire branch
  of the prover detection had never executed because Vampire was not installed. It is installed,
  it has been run over FOAF, and the argument vector gained `--proof tptp`, without which
  `--mode casc` prints a display format rather than a TSTP derivation. E's gained
  `--proof-object` for the same reason.
- **The MCP server's own tool count had gone stale in a second place.** Its instructions string
  states the total twice and the second copy said 112 while the rest of the repository said 114.
  No shape in `readme_claims_test.rs` covered that phrasing, so neither of its two tests noticed.
  Both now do.
- **A conclusion can name the axioms responsible for it, and a derived triple carries an
  algebraic expression over the asserted ones.** Two tools, `onto_justify` and
  `onto_provenance`, over one substrate that already existed and that nothing read back.
  `derivations.tsv` is a derivation DAG, but it records ONE step per inferred triple, the first
  the fixpoint reached, which is right for a checker that re-derives and wrong for an explainer:
  a triple derived two independent ways has two justifications and the file shows one. So
  `Reasoner::derivation_graph` captures every applicable ground rule instance instead, opt-in,
  at the cost of one branch per candidate triple on a run that did not ask for it.
  `onto_justify` returns the MINIMAL sets of asserted triples responsible for a triple or for a
  clash, and it keeps three claims apart under three words. SUFFICIENCY is re-run and, with
  `certificate_dir`, machine-checkable: each justification gets a certified run over exactly its
  own triples, so `lake exe oo-cert` verifies under `OOCert.certificate_sound` that the
  conclusion follows from that subset. MINIMALITY is re-run without each element and is covered
  by NO theorem. COMPLETENESS of the list is Reiter's hitting-set tree, bounded by
  `max_justifications` and `max_oracle_calls`, with `truncated` naming the bound that fired, and
  complete only for a monotone oracle: the engine's restriction and list vocabulary is read into
  maps keyed by the node, so a node with two values for a functional position contributes one and
  a justification can be MISSED there. None can be falsely reported, because each is re-run.
  `candidate` CHECKS a set instead of searching for one, and a superset of a justification comes
  back `not_a_justification_not_minimal` with the useless triples named. For a clash the verdict
  explained is `clash_found_by_this_engine` and never the checker's
  `unsatisfiable_under_disjointness`. `onto_provenance` evaluates six semirings over the same
  DAG: `boolean`, `why`, `lineage`, `counting`, `tropical` (min-plus) and `trust` (max-min, and
  the choice is named rather than left to be guessed). Recursion is reported rather than hidden:
  `counting` diverges on a cycle, so round k counts proof trees of height at most k,
  `depth_bound` rides beside the number, `value_is_exact` is false unless the iteration
  stabilised on its own, and `cycle_in_support` names a triple on the cycle. Convergence is never
  one word covering unrelated reasons, since `why`, `tropical` and `trust` converge by absorption
  while `boolean` and `lineage` converge because their value lattices are finite. A negative
  weight is refused for min-plus and a weight above 1.0 for max-min, each because it breaks the
  semiring rather than because it is unusual; the second was found by a test that expected 5.0
  and got 1.0. `why` truncation keeps the SMALLEST monomials, which is what keeps the survivors
  an antichain, and a truncated run withdraws the claim that they are minimal supports. 35 tests
  in `tests/justify_test.rs` and `tests/provenance_test.rs`, every fixture small enough that the
  answer is known on paper. See
  [decision 0009](docs/decisions/0016-a-conclusion-names-the-axioms-responsible-for-it.md) and
  docs/explanation.md.
- **Common Logic has three dialects and this engine emitted one, so `fol --format cgif` writes a
  second.** ISO/IEC 24707 defines CLIF, CGIF and XCL, and ISO/IEC 21838-1 clause 4.3 names all
  three as qualifying; emitting CLIF and calling the result Common Logic support was a partial
  claim nothing said out loud. `onto_fol_export` now takes `cgif` as a fifth serialiser over the
  SAME translation, so the file is not a second reading of the ontology. What is emitted is **core
  CGIF** (Annex B.2, not the extended B.3 syntax: no type labels, no `@every`, no `[If: … [Then:
  …]]`), in the sub-dialects clause 7.1.1 names: compact (no sequence markers, which clause 6.5
  says is what takes Common Logic past first order), unstructured and single domain, plus no `#?`
  type label and no actor. The encoding is the standard's own — `[]` is truth and `~[]` is falsity
  (B.2.5, B.2.8), conjunction is juxtaposition with no operator (B.2.6), an equation is a
  coreference concept `[: ?X0 ?X1]` because CGIF has no `=`, and implication, disjunction and the
  universal are B.3.5's and B.3.7's own rewrites into core. Every binder is given a context of its
  own, because `trAx` reuses variable indices between an axiom's antecedent and its consequent and
  B.2.10 forbids two defining labels with one name in one context; renumbering was not available,
  since `owl-lean` uses named variables precisely so that freshness is a proof obligation.
  **Conformance here is pinned by our own checker and not by an independent parser, and the two
  are not called the same thing.** The CLIF claims in `docs/first-order-export.md` rest on two
  external parsers disagreeing with us in recorded ways; no installable CGIF parser exists, so the
  CGIF claims rest on a lexer, parser and syntax checker transcribed from Annex B's EBNF in
  `tests/fol_cgif_export_test.rs`, plus a round trip of every sentence back to the `Form` it came
  from, exact up to the two rewrites core CGIF forces. A comment that would close itself early is
  REFUSED with the clause and the reason rather than rewritten, which is the rule
  `UnwritableSymbol` already follows; that path is reachable and an earlier draft of the CGIF
  header tripped it on every run. XCL is still not emitted and the report says so in
  `common_logic_dialects_not_emitted`.
- **`onto_dlp_boundary`: which of YOUR axioms the rule table can actually see.** `onto_rules_import`
  already polices the Description Logic Programs boundary on the way IN, refusing a non-Horn SWRL
  or RIF construct by name and count. Nothing policed the other direction: a user could load an
  ontology, reason, and receive a certificate the Lean checker accepts, with nothing anywhere
  saying how much of the TBox the rules ever read. The certificate is sound about the fragment the
  rules could see and silent about the rest, which is the same assurance-laundering shape with the
  loss moved from the rule table to the ontology. The new tool classifies every schema axiom and
  **keeps two failures apart that a single "not covered" bucket would destroy**: an axiom
  `outside_the_fragment` is not Horn and no implementation effort changes that (disjunction in the
  consequent, existential in the head, cardinality restriction, negation in the antecedent, each
  listed per axiom with the reason), while an axiom `inside_the_fragment_but_a_rule_is_not_implemented`
  IS Horn, has an OWL 2 RL rule, and is invisible only because this engine does not run it —
  `owl:hasKey` (`prp-key`) and `owl:propertyChainAxiom` (`prp-spo2`) are the two that bite. One is
  a rewrite of the ontology and the other a patch to `src/reason.rs`, and merging them tells the
  reader to do the wrong thing. An axiom that splits soundly is `partially_inside`, and the
  asymmetry is checked: a conjunction splits in a consequent and NOT in an antecedent, because
  dropping a conjunct from a rule body makes it fire more often, which is unsound rather than
  weaker. Where the abstract DLP line and OWL 2 RL's differ the difference is named rather than
  smoothed over: `owl:ReflexiveProperty` is a Horn clause OWL 2 RL excludes as an axiom form, and
  it carries `horn_but_outside_owl2_rl`. The figure six other files state as "29 of OWL 2 RL's 78
  rules" is now DERIVED rather than typed: `reason::RULES_EVALUATED` is the 29, a test greps
  `src/reason.rs` for its own `emit` calls and fails if the two disagree, and the 78-rule
  transcription is cross-checked against the independently written list of seventeen
  false-concluding rules already in that file — a list that said SIXTEEN until it was checked
  against the W3C source. Every triple in the store lands in an axiom bucket or in a counted
  `not_classified` one.

- **The cross-kernel corpus was one step deep, and now goes to nineteen.**
  `tests/cross_kernel_differential_test.rs` ran the Lean and the Isabelle
  checker over 1,718 certificates, and exactly ONE of the 61 base certificates
  contained a step citing an earlier step's conclusion. Strict prefix
  visibility — a step may cite only what came strictly before it and never
  itself — is the property the whole induction rests on, and it was
  differentially exercised by a single two-step fixture. Measured before:
  60 base certificates at depth 0, one at depth 1, maximum fan-out 1, 123 rows
  in the whole corpus touching the discipline at all.

  `deep_cases` now generates chains and fans from a subclass ladder — 2, 4, 8
  and 20 steps, plus a 6-step chain fanning to 8 and a flat fan of 12 — and six
  mutations that a flat certificate cannot express join the corpus:
  `move_step_before_its_premise`, `swap_a_step_with_its_producer`,
  `truncate_chain_in_the_middle`, `two_steps_cite_each_other`,
  `a_deep_step_cites_itself` and `a_step_cites_a_later_conclusion`. Measured
  after: 2,075 certificates, base depths 0:61 1:5 3:1 6:1 7:1 19:1, maximum
  fan-out 12, and 484 rows exercising the discipline (258 resting on it to be
  accepted, 226 that it must reject). Depth is the longest chain of citations,
  so an n-step chain reports n-1. The two kernels returned the same answer on
  2,021 of the 2,075 and parted company on 54: every one of those is the D1
  duplicate-key divergence that was already pinned, none is new in kind, and
  NONE is unexplained. **That count was measured on this branch, which was cut
  before the binding fix above landed, and it is history rather than a
  description: on the merged tree the figure is ZERO, and the 54 moved into
  rejected-by-both exactly as the 47 did. See the Fixed section at the top.**
  Depth found no fresh disagreement, which is a result
  about the two formalisations rather than a null one, because the property
  their inductions are built on had until now barely been shown data that could
  violate it. `the_corpus_exercises_prefix_visibility_at_depth` prints the
  distribution and holds a floor under it, and does not need either proof
  assistant, because the shape of the corpus is a fact about the files.

  Two adversarial certificates no generator produces are committed under
  `tests/fixtures/horn/deep/`. Both instantiate `rdfs9` PERFECTLY — every
  variable bound, no repeated key, body matching premises, head matching
  conclusion — so the only thing wrong with either is the order.
  `self_support_cert.tsv` is a step whose sole unasserted premise is its own
  conclusion. `mutual_cert.tsv` is two steps each citing the other, deriving a
  type assertion for an individual the graph never types; it ships with a
  control that adds ONE triple and turns the same certificate into an accepted
  derivation with the absolute verdict. A checker resolving premises against
  "every conclusion in the file" rather than "every conclusion before this one"
  accepts both, and having accepted them derives anything at all.

  Growing the corpus makes the published counts stale, and three documents quote
  them. `README.md` and `docs/reasoning-systems-inventory.md` are corrected here
  from "47 of 1,718" to "54 of 2,075", both figures re-measured rather than
  inferred: the pre-change file was checked out and run to reproduce 1,718 and
  47 before the new one was run. `isabelle/README.md` carries the same numbers
  in more detail — "1,718 certificates: 61 base, 1,291 mutated, 366 fuzzed.
  Both kernels accept 349, reject 857, and refuse 465 as unparseable.
  Forty-seven rows disagree" — and is LEFT STALE here, because this work was
  done under an instruction not to touch `isabelle/`. The current figures for
  that paragraph are 2,075: 70 base, 1,585 mutated, 420 fuzzed; accept 402,
  reject 1,080, refuse 539; 54 rows disagree, all D1. No test guards any of
  these numbers, which is why one copy was left behind. Pinning the total is the
  wrong guard — it moves whenever anyone adds a Turtle file to one of the ten
  directories `source_graphs` reads, which is the reason
  `tests/reason_rl_coverage_test.rs` refuses to pin its own corpus total. The
  right one is the shape `readme_claims_test.rs` already uses for the tool count:
  assert the copies agree WITH EACH OTHER, so a half-finished correction fails
  rather than a growing corpus. That is not added here, because it would fail on
  the copy this work was not allowed to touch.
- **Seven rules fired nowhere, and now have one fixture each.**
  `tools/horn_differential.py` reported that 20 of the 27 rules in the built-in
  table fire somewhere in the repository's own RDF and seven never do:
  `prp-inv2`, `eq-sym`, `cls-avf`, `cls-hv1`, `cls-hv2`, `scm-svf2` and
  `scm-avf2`. The differential therefore compared the Rust and Python engines on
  those seven zero times. `tests/fixtures/horn-coverage/` holds one Turtle file
  per silent rule, each the smallest graph that makes exactly that rule fire —
  one derivation, credited to that rule, nothing else — with the W3C rule, its
  table (OWL 2 Profiles §4.3 Tables 4, 5, 6 and 9) and the expected derivation
  in a comment at the top of the file. All seven fire, all seven agree across
  both engines, and `oo-horn` accepts every certificate.

  They are TEST DATA and are kept out of the corpus: `discover()` excludes the
  directory, `test_the_coverage_fixtures_are_not_part_of_the_corpus` asserts
  that it does, and the report prints TWO figures that are never added — 20 of
  27 on real ontologies, 27 of 27 once graphs written for the purpose are
  included — naming on every run the rules covered only by a fixture. A fixture
  that fires nothing, or that fires more than its rule, fails the run rather
  than quietly leaving the rule uncovered.

  No rule turned out to be unreachable. That was the interesting possible
  outcome, since a rule no graph can fire is a defect in the engine rather than
  a gap in the corpus, and the tool was built to fail loudly on it; it did not
  fire. The full run of 15 September 2026 — 291 single documents, 203,825
  asserted triples, 24 bundles, 322 compared cases, 1,021 seconds — reports
  `rules_never_fired: []`. Each fixture derives exactly one triple, credited to
  its own rule, identical on both engines, certificate accepted. One pair is
  worth naming, because it is the pair a transcription would get wrong and
  nothing would have noticed: `scm-svf2` concludes
  `?c1 rdfs:subClassOf ?c2` and `scm-avf2` concludes `?c2 rdfs:subClassOf ?c1`,
  the reverse, because universal quantification is antitone in the property.
  The engine derives `:R1 rdfs:subClassOf :R2` from the first fixture and
  `:R2 rdfs:subClassOf :R1` from the second, which is the standard's direction
  in both cases and was, until these fixtures existed, checked by nothing.

  Deciding that no eighth fixture was needed surfaced something that was not on
  the list, and it is recorded rather than fixed. `scm-avf1` needed no fixture
  because the Horn differential credits it on the corpus, while
  `tests/reason_rl_coverage_test.rs` asserts that it fires ZERO times across the
  same corpus, and both assertions pass. They measure different rule sets: the
  differential drives `reason --rules tests/fixtures/horn/builtin_rules.tsv`,
  the 27-row supplied table, and that test drives the `owl-rl-ext` PROFILE.
  Measured on `benchmark/reference/pizza-reference.owl` on 15 September 2026,
  the two part company on more than one rule — profile 357 `rdfs11`, 101
  `scm-svf1`, 0 `scm-avf1`; table 387, 102 and 1 — and the profile additionally
  fires `cls-int2` and `cls-oo`, which the table does not contain. Nothing here
  says which is right. What it does say is that "fires somewhere in the corpus"
  is two different claims in this repository depending on which rule set is
  meant, and neither document that quotes a coverage figure said which. The
  comment beside that assertion now does.

- **The Rust/Python differential is not design-independent, and now says so on
  every run.** The agent that built `tools/horn_differential.py` reported that
  the two engines share an algorithm and that the Python's comments cite the
  Rust by line, and asked that the clean sweep never be quoted as "two
  independent reasoners agree" without that sentence attached. A request is not
  a mechanism, so it is now structural: `INDEPENDENCE_CAVEAT` prints next to the
  agreement count on every run, success or failure, and rides along in the
  `--json` output. Agreement between the two engines is strong evidence against
  a TRANSCRIPTION slip and close to no evidence against a SHARED MISREADING of a
  W3C rule, which both would implement and agree on for ever; the independent
  leg is the Lean checker.

  Five sentences that implied more independence than exists were corrected:
  the tool's own "two independent implementations of the same specification";
  `python/README.md`'s "Because this engine and the Rust one are independent
  implementations of one specification"; `horn/reason.py`'s "A second,
  completely independent reasoner written in Python";
  `python/tests/test_horn_differential.py`'s title line "Three independent
  implementations over one corpus" and its "three separate implementations of
  one specification", which the first sweep missed because it searched the two
  READMEs and the module and not the older of the two differential test files;
  and `README.md`'s paragraph on the second engine, which mentioned neither the
  differential nor its limit. `docs/lean-certificates.md` gains the caveat and
  the rule-coverage split as two Known limitations. Overstating this is the same
  defect as overstating a proof. Nothing in the CHANGELOG had to be corrected:
  the three-way differential had never been written up here, which is why the
  overstatement lived in docstrings and READMEs instead.

  **The evidence for the caveat had itself gone stale.** The stated reason the
  two engines are not independent is that the Python cites `src/reason.rs` BY
  LINE, and all three of those citations pointed about 700 lines short:
  `src/reason.rs:1449` for `graph.all_triples()`, which is at 651 and 2170, and
  `src/reason.rs:1513` for `all.sort_unstable()`, which is at 2240. The Rust file
  had grown underneath the comments. A stale line number is worse than none,
  because a reader who follows it lands on unrelated code and concludes the claim
  was invented. The three are corrected to 2170, 2170 and 2240, and
  `test_the_python_engine_cites_the_rust_by_a_line_that_still_says_what_it_claims`
  now resolves every such citation in `python/` against the current file and
  fails when a line stops containing the token it names. A citation written in a
  shape the test cannot read fails too, rather than going quietly unguarded.

- **Fourteen arms of the OWL 2 RL soundness proof were assumed, and are now
  derived.** A second formalisation in Isabelle/HOL, written from the W3C
  specifications with the Lean deliberately unread, found that fourteen arms
  across twelve of the twenty-nine rules were sound because a field of
  `Conditions` said the rule holds. Twelve of those arms are stated by no cell
  of any specification table: `scm-eqc1` and `scm-eqp1` with two conclusions
  each, `scm-svf1`, `scm-svf2`, `scm-avf1`, `scm-avf2`, `scm-dom1`, `scm-dom2`,
  `scm-rng1`, `scm-rng2`. The other two, `rdfs5` and `rdfs11`, were licensed by
  RDF 1.1 Semantics but redundant once the stronger cell is present. For those
  arms the machine-checked content was close to nothing, while the proofs passed
  and the axiom footprints were clean.

  `lean/OOCert/W3C.lean` now states the OWL 2 RDF-Based Semantics conditions at
  full strength, one field per table row with the cell quoted above it, and
  derives all fourteen. `OOCert.W3CModel.toModel` and every one of the twelve
  derivation theorems depend on no axiom at all. `OOCert.W3CEntails.of_entails`
  proves that everything `Entails` already gave is true in every `W3CModel`, and
  `OOCert.certificate_w3c_sound` restates the checker's verdict over that class.

  **That is not the sentence "true in every conforming interpretation" and this
  entry does not claim it is.** Two things separate them, both recorded in the
  Lean file itself. Reading a conforming interpretation as a Lean `Interp` is a
  bridge written in prose, because core Lean has nothing to quantify over on the
  specification's side; and the bridge assumes five `IP` memberships that are
  cells of no table the file quotes, taken instead from the RDF and RDFS
  axiomatic-triple tables of RDF 1.1 Semantics sections 8 and 9.
  `W3CModel` is also strictly weaker than conformance, because `W3C` omits every
  table row no rule consumes.

  `Conditions`, `Interp`, `Entails` and `certificate_sound` are untouched and
  `certificate_sound` keeps its exact axiom footprint, because strengthening
  `Conditions` in place would have shrunk the model class and weakened the
  headline theorem with every proof still passing. The cell that makes the
  twelve derivable is Table 5.8's connective, which carries `rowspan="4"` in the
  specification's HTML and therefore states an `iff` where RDFS alone gives only
  `if-then`. It was re-fetched from the raw HTML and not from a rendering: a
  markdown conversion of that table drops the `rowspan` and shows `if`, which
  would make the result unprovable and the mistake invisible.

- **A live, non-degenerate model of those conditions, with its liveness compiled
  into the build.** `lean/OOCert/W3CWitness.lean` builds a thirty-five-element
  interpretation meeting the quoted cells of Tables 5.2, 5.3, 5.6, 5.8, 5.9,
  5.12 and 5.13, with every condition settled by the kernel's `decide`. A
  soundness theorem over a degenerate model class would prove less than the
  assumption it replaced while looking better, so three theorems pin what the
  model actually does. `live_is_live`: `IC` is not the carrier, one class
  extension is the whole carrier, another is a proper subset witnessed on both
  sides, the filler extension is non-empty and proper,
  `ICEXT(owl:Restriction)` is a proper subset of `IC`, and `IEXT(p1)` is
  non-empty and a proper subset of `IEXT(p2)`. `live_exercises_every_arm`: all
  fourteen derivations fire at concrete instances of this model, which is
  stronger than any field having something in its extension.
  `live_fires_every_field`: a satisfied antecedent for every one of the
  twenty-one fields of `W3C`, so no condition holds for want of anything to
  check. `dom_bwd` and `rng_bwd` are discharged over real pairs rather than
  vacuously.

  **The first version of this model was vacuous exactly where its conditions
  bite, and the rebuild is recorded rather than quietly substituted.** It had
  seventeen elements, `IEXT(p1)` and `ICEXT(Y)` were both empty, nine of the
  twenty-one fields held because nothing was in the extension their antecedent
  reads, and six of the fourteen arms rested entirely on those nine. Worse, the
  refutation the file exists to deliver was vacuous at its own load-bearing
  premise: `avfPremises` asserts `p1 rdfs:subPropertyOf p2`, which held only
  because `IEXT(p1)` was empty, and that emptiness was written into the liveness
  gate as though it were a feature.

  **It took two rebuilds and the second corrected a claim about the
  specification, not just about the model.** The first rebuild, at twenty-six
  elements, left five fields still holding for want of anything to check:
  `same_fwd`, `sym_fwd`, `trp_fwd`, `inv_fwd` and `hv_eq`. The note beside them
  said four of the five were a budget problem and that the fifth, `owl:sameAs`,
  "cannot be exercised by any model at all because the specification makes that
  relation the diagonal". The premise is right and the conclusion does not
  follow. RBS Table 5.9 row 1 is an `iff` whose right-hand side is `a₁ = a₂` over
  unscoped variables, which the specification's conventions section reads as
  ranging over IR, and RBS section 4.2 defines IR as "the universe of I, i.e., a
  nonempty set", so a conforming interpretation's `owl:sameAs` extension is the
  whole NON-EMPTY diagonal. The
  model had it EMPTY, which no conforming interpretation does, and reported that
  as a fact about the specification rather than a hole in the model. All five are
  now exercised, `live_fires_every_field` pins that, and the residual limit is
  one theorem about every interpretation rather than a list about this one:
  `sameAs_has_no_off_diagonal_instance` says the condition can never be exercised
  at `a ≠ b`. A second consequence of the same two cells meeting is recorded as
  `sameAs_diagonal_needs_an_off_diagonal_subproperty`: a model that gives
  `owl:sameAs` the diagonal cannot also have `IEXT(rdfs:subPropertyOf)` be the
  diagonal, so a countermodel needs two distinct properties one below the other.
  Both quotes were re-read in the raw HTML of the Recommendation on 15 September
  2026.

- **The second kernel's non-vacuity witness had the same defect and now has the
  same treatment.** `isabelle/OO_NonVacuity.thy`'s `M3` was presented as "THE REAL
  WITNESS" for all twenty-six conditions of `owl_rl_interp`. FIFTEEN of them held
  in it only because the extension their antecedent reads is EMPTY: every
  `owl:*` IRI it does not use denotes one junk element, so `c_sameAs_fwd`,
  `c_eqc_fwd`, `c_eqp_fwd`, `c_inv_fwd`, `c_sym_fwd`, `c_trp_fwd`, `c_svf`,
  `c_avf`, `c_hv`, `c_restr_IC`, `c_svf_typ`, `c_avf_typ`, `c_onp_typ`,
  `c_dom_fwd` and `c_rng_fwd` were each discharged by a bare `by simp` off that
  emptiness. `M3_leaves_these_extensions_empty` now states that limit as a
  theorem instead of leaving it to be discovered, and `M3` itself is unchanged.

  `M4` is the witness that exercises them: thirty-four elements, `owl_rl_interp`
  and `wf_interp`, kernel proofs only, no `sorry`, no `oops`, and no `eval`, which
  in Isabelle is the counterpart of the banned `native_decide`.
  `M4_every_condition_has_a_live_antecedent` exhibits a satisfied antecedent for
  each of the twenty-six, and `M4_exercises_every_derivation` applies each of the
  fourteen derived monotonicity and subsumption lemmas of `OO_Builtin_Sound.thy`
  at named elements of `M4`, which is the direct counterpart of the Lean's
  `live_exercises_every_arm` and the same gate. `M4_is_live`,
  `M4_is_bridge_coherent` and `M4_avf2_really_is_antitone` pin the rest.
  `sameAs_is_exercised_only_on_the_diagonal` is the same residual limit the Lean
  states, proved over an arbitrary interpretation rather than about this one. The
  oracle audit in `OO_Audit.thy` now covers all of it: thirty-nine theorems, empty
  oracle set, and a second block that fails the build if an `eval`-proved lemma
  ever stops reporting one, so the gate is proved able to fail.

  Two specification citations were corrected against the raw HTML while doing it,
  and both had been repeated in the Lean. IR is defined in RBS section 4.2,
  Vocabulary Interpretations, not 4.4. And Table 5.2 gives `owl:Restriction`,
  `owl:SymmetricProperty` and `owl:TransitiveProperty` a row each whose second
  column is `∈ IC`; both witnesses keep all three out of `IC` and say so, where a
  draft had claimed the last two have no row in that table at all.

- **Two more English claims turned into theorems, one of which was wrong.**
  `Witness.lean` asserted in prose that `saturated` also satisfies the new
  specification conditions. It does, and `saturated_meets_the_w3c_conditions`
  now proves it, which matters only because it shows how little that is worth:
  a model in which every relation is total distinguishes no condition from any
  other. The claim does **not** extend from the conditions to the models, and
  `saturated_is_not_a_w3c_model_of_an_empty_enumeration` proves the gap on the
  one-triple graph `E owl:oneOf rdf:nil`. Table 5.5's equality forces an empty
  enumeration to denote the empty class, and `saturated` makes every class the
  whole universe. `Conditions.oneOf` carries only the `⊇` half and so models the
  same graph without complaint, which is the cost of that omission stated as a
  pair of theorems rather than as a remark.

### Fixed
- **`src/server.rs` disagreed with itself about the tool count, and the gate that exists to catch
  that covered four of the five places it is written.** The MCP instructions string said "MCP
  server with 114 tools" and, one sentence later, "All 112 tools are advertised in a default
  build". `total_claims` in `tests/readme_claims_test.rs` covered the first and no shape covered
  the second, so the file contradicted itself while the suite stayed green. The fifth shape is now
  in `no_stale_tool_count_survives_anywhere`.
- **`docs/first-order-export.md` said nobody here had read ISO/IEC 24707:2018, and the reason it
  gave for that was wrong too.** The page said downloading it "needs a free ISO account, which is
  an owner action". It does not: 24707:2018 is in ISO's *Publicly Available Standards* list behind
  a click-through licence and no account at all. It has now been read (sha256
  `e920b0c43a932e1ad0e2c76d3501f56e2b11ee5547265b14aeb69a5866eae5e3`), which retires two hedges
  the page carried. A.4.2's exactly-conformant sentence is in the second edition VERBATIM, so the
  CLIF claim no longer needs its first-edition caveat, and the sentence saying nothing was claimed
  about the second edition is gone rather than left standing. The 2007 first edition is no longer
  in the PAS list, so the URL Sowa and Wikipedia cite now fails. Neither part of ISO/IEC 21838 has
  been read and every claim sourced to those is still scoped to the text actually read.

- **Four claims the certificate layer made and had not earned, withdrawn rather
  than edited away.** (1) Soundness here does **not** carry over to the OWL 2
  Direct Semantics read through triples; nobody verified it, and it is false as
  written for the twelve arms that need Table 5.8's backward direction. (2) The
  W3C tables do **not** read a list off the graph. The sequence notation
  quantifies over `IEXT(I(rdf:first))` and `IEXT(I(rdf:rest))`, and the
  specification says explicitly that no semantic constraint enforces well-formed
  sequence structures. `Chain` is still right, for the opposite reason to the one
  given: it fires on fewer lists, so the model class stays larger. (3)
  `an_unlisted_individual_is_not_entailed` was nominated as the check that the
  `⊆` half of `owl:oneOf` was really left out, and it cannot detect that half's
  absence: its witness already satisfies the full equality and passes unchanged
  either way. That omission is undetected by anything in this repository. (4)
  Non-entailment never transferred outward: a `¬ Entails`, a `¬ Unsat` or an
  exhibited `Model` is a statement about this layer's model class unless
  something restates it over `W3CModel`. `docs/decisions/0002` carries a dated
  correction.

- **A quote that was not a quote.** The RDF 1.1 truth clause cited in the new
  bridge argument was the RDF 1.0 (2004) wording. RDF 1.1 replaced the
  definedness phrasing with an explicit `I(p) is in IP` conjunct, which makes the
  argument stronger, not weaker. Corrected against the raw HTML, with the
  substitution recorded in the file.

- `docs/lean-certificates.md` said the semantics was "the RDF-based reading of
  the twenty rules' vocabulary". There are twenty-nine rule ids, as
  `tests/certificate_boundary_proptest.rs` has asserted since it landed.

- **The limitation claim above was itself overstated, and four adversarial
  reviews of this branch took it apart. The corrections are here because the
  overstatement shipped in five places.**

  (1) **"Every conforming countermodel has to be a hand-built finite structure"
  was false, and the argument for it was logically inverted.** It ran: a Herbrand
  witness with no `rdf:type` triple has `IC` empty, so Table 5.8's backward
  direction forces `rdfs:subClassOf` and `rdfs:subPropertyOf` triples the witness
  lacks. An empty `IC` makes `sc_bwd` *vacuous*: its antecedents are
  `I.IC a → I.IC b → …` and they have no instances. `sp_bwd`, `dom_bwd` and
  `rng_bwd` are guarded by `IP`, which is a free parameter of `W3C` and not a
  field of `Interp`, so the refuter chooses it. Four of the seven results listed
  as open transfer with their witness graphs unchanged, on
  `IP := fun _ => False`: `an_unlisted_individual_is_not_w3c_entailed`,
  `membership_in_one_member_is_not_w3c_enough`, `Mixed.lean`'s
  `mix_not_absolutely_w3c_entailed`, and `not_everything_is_w3c_entailed`, which
  was already proved in the same file that listed it as open. The three that do
  not transfer, and a fourth nothing had listed at all
  (`and_the_old_verdict_does_not_notice`), now carry the field that fails as a
  `decide`-checked theorem: `svf_witness_misses_the_restriction_typing`,
  `feed_closure_misses_the_class_typing` and
  `graze_closure_misses_the_class_typing`.

  **Those three theorems were true and they were about the wrong thing, and they
  are gone.** Each said the HERBRAND witness is not a `W3CModel`, which is a
  reason to build a different structure rather than a reason the result is out of
  reach. Three finite structures were built and all three results transfer:
  `the_old_svf_derivation_is_not_w3c_entailed` on an eighteen-element model of
  `svfPremises` whose `ICEXT(C)` is empty; `feed_is_not_w3c_refuted` and
  `the_old_verdict_does_not_notice_over_w3c` on one thirteen-element carrier with
  a single row switched, the row being `ICEXT(Herbivore)`, which is empty over
  `feed` and `{leo}` over `graze`. `feed`'s result is stated as `¬ W3CUnsat`,
  which is STRONGER than `¬ Unsat` rather than weaker, because `Unsat` is a
  universal negative over the model class; `w3cUnsat_of_unsat` records the easy
  direction, that a refutation rules out the conforming interpretations too.
  ALL NINE `¬ Entails` and `¬ Unsat` statements in the repository are now over
  `W3CModel`, and `Semantics.lean` carries the complete table. The two `¬ EntailsR` results
  are about a rule-relative relation with no `W3CModel` counterpart, nothing is
  claimed about them, and that is said rather than left to inference. The obstruction about `Der` and strictly
  negative occurrences survives, and says only that there is no general *closure
  operator* taking any graph to a `W3CModel`, which is not what it was used
  for.

  `mix_not_absolutely_w3c_entailed` is the one that matters commercially. It is
  the machine-checked basis for a run reporting `entailed_under_supplied_rules`
  rather than `entailed`, and that sentence is now about the specification's
  conditions rather than about this layer's own.

  (2) **"Each now carries its obstruction at the point of the assumption" was
  false.** `Mixed.lean`, `Refute.lean` and `RefuteWitness.lean` were byte-identical
  to the versions that predate `W3C.lean`, and `mix_not_absolutely_entailed` sat
  in an unchanged file with no caveat while `Semantics.lean` said otherwise. All
  three now carry their own status at the theorem, `Mixed.lean` as a discharge and
  the other two as a checked obstruction.

  (3) **The bridge understated what it assumes, while claiming superiority over
  the second kernel on exactly that point.** `W3C.lean` said the Isabelle needs
  three axiomatic-triple consequences for the same table "while this file needs
  none, because `Interp.sat` has no `IP` conjunct". Dropping that conjunct moves
  the obligation into the bridge rather than removing it, and the bridge needs
  five: `I(rdf:type)`, `I(rdfs:subClassOf)`, `I(rdfs:subPropertyOf)`,
  `I(rdfs:domain)` and `I(rdfs:range)` in `IP`, the first for every field whose
  conclusion mentions `cext` and the rest for the four backward fields. All five
  are listed in the file with their axiomatic triples, re-read in the raw HTML of
  <https://www.w3.org/TR/rdf11-mt/> on 15 September 2026. On this point the second
  kernel was ahead and the claim was backwards.

  (4) **The `W3CEntails.of_entails` sentence.** This changelog said it proves
  everything `Entails` gave is true in every conforming interpretation, while the
  Lean file's own docstring says that is not yet the sentence. The Lean is right;
  the entry above now says what the theorem says.

### Added
- **The refutation checker has a producer.** `lean/OOCert/Refute.lean` has
  checked refutations since it landed and nothing in `src/` could write one: a
  checker with no producer, which is the same shape of defect as a gate that
  cannot fail. `reason --certificate DIR` (and `onto_reason` with
  `certificate_dir`) now looks for a contradiction in the closure the fixpoint
  reached and writes `refutation.tsv` beside `asserted.tsv` and
  `derivations.tsv`, in the `oo-refute/1` format, with the minimal derivation
  prefix that reached the clash. `lake exe oo-refute check` accepts it and
  `oo-refute guard` refuses the derivation certificate over the same graph,
  which is what `OOCert.a_certificate_adds_nothing_when_the_graph_is_refuted`
  says to do.
- **Ten of the seventeen OWL 2 RL rules that conclude `false` are detected, and
  exactly one is certifiable.** `cax-dw`, `cls-com`, `cls-nothing2`,
  `cls-maxc1`, `eq-diff1`, `prp-irp`, `prp-asyp`, `prp-pdw`, `prp-npa1` and
  `prp-npa2` are looked for after the fixpoint. Only `cax-dw` gets a refutation
  file, because `OOCert.RefuteConditions` carries a semantic condition for that
  rule alone and `oo-refute` refuses a refutation naming any other with exit 2.
  The other nine report `clash_found_by_this_engine` and write nothing, and the
  seven not looked for at all (`cax-adc`, `prp-adp`, `eq-diff2`, `eq-diff3`,
  `cls-maxqc1`, `cls-maxqc2`, `dt-not-type`) are listed in the response with the
  reason, so a clean run is never read as a consistency result.
- **The two verdicts are kept apart by a test.** `clash_found_by_this_engine` is
  the engine's word and `unsatisfiable_under_disjointness` is what `oo-refute`
  prints for an ACCEPTED refutation.
  `tests/lean_refutation_producer_test.rs::the_engine_never_states_the_checkers_verdict`
  walks every string in the response and fails if the engine ever states the
  checker's verdict or names its soundness theorem, on the pattern
  `a_user_rule_never_earns_the_absolute_verdict` set for the Horn layer.
  `a_consistent_ontology_is_not_refuted` is the test that matters most: no
  refutation is produced for a consistent ontology and a hand-written one over
  it is rejected.
- **The limit is stated and computed, not papered over.** `cax-dw` needs an
  INDIVIDUAL in two disjoint classes, so a TBox unsatisfiable with no individual
  asserted is invisible to the rule-based route.
  `the_tbox_only_case_is_invisible_here_and_the_tableau_sees_it` runs one
  ontology through both paths: `owl-rl` finds nothing and `owl-dl` reports the
  unsatisfiable class. No refutation is emitted from the tableau, and the
  obstruction is written down: `oo-refute/1` can express one contradiction,
  `cax-dw`, over triples the forward-chaining prefix can reach, and a clash
  reached through `∃`/`∀` expansion or a cardinality bound has no form in it.
  Widening that is a change to `lean/`.
- **The trusted computing base of the certificate layer is written down and
  property-tested.** `docs/trusted-computing-base.md` enumerates, as twenty-nine
  checkable properties, everything `lean/` assumes about the Rust: that
  `asserted.tsv` is the graph the engine reasoned over with nothing dropped and
  nothing added, that every emitted step is a step the engine took, that the
  interner round-trips, that the rule table the certificate is checked against
  is the table that was evaluated, and that no term can carry the field or
  record separator of a format that has no escaping layer of its own.
  `tests/certificate_boundary_proptest.rs` property-tests them with generators
  built to forge a derivation step: literals holding tabs, newlines, carriage
  returns, quotes and backslashes, a literal spelled exactly like an IRI, a
  literal spelled exactly like a whole extra TSV line, combining characters
  against their precomposed form, percent-encoded separators inside IRIs, the
  empty graph. `proptest` is a DEV-dependency; the shipped binary's dependency
  surface is unchanged. Three Kani harnesses in `src/reason.rs` (`make verify`)
  prove the serialisation properties over every byte pattern at a fixed term
  length rather than over a sample; the bound is stated on each harness, along
  with the two formulations that made CBMC measure the wrong function. A fourth,
  over `parse_pat`, does NOT terminate (no verdict at 14 minutes and 9.5GB,
  because `anyhow`'s error formatting is flattened whether or not the refusal
  paths are reachable); it is excluded from `make verify`, carries its
  measurements, and the property is sampled instead. The first property-test run
  found the `rdfs7` defect below, and measuring its reach found the `cls-avf`
  one.
- **The SAT/SMT family, and the asymmetry that makes it worth building.** A
  refutation cannot be replayed in core Lean, so decision 0005 rules a prover's
  verdict an oracle opinion for ever. A MODEL is the opposite: a finite object,
  decidable to check, and `lean/Fol/` holds a verified evaluator for it. So the
  SATISFIABILITY direction is CERTIFIED while the refutation direction stays an
  oracle, and the two never share a word.

  `fol --format smtlib|ladr` are a third and fourth printer over the same
  `FolProblem` the TPTP and CLIF printers walk, never a second translation;
  every run also writes `problem.tsv`, the format `oo-folmodel` reads, with a
  digest the Lean recomputes. `fol-model` (also `onto_fol_model` and batch
  `fol-model`) drives the whole loop: export, run Z3 or Mace4, read the
  structure back, hand it to the verified checker, and report five fields that
  are never collapsed — `solver_verdict`, `encoding`, `checker_exit`, `verdict`
  and `owl_reading`. Only `model_checked` rests on a theorem
  (`Fol.satisfiable_of_check`), and it requires `checker_exit: 0`. An exhausted
  BOUNDED search is `no_model_up_to_size_k` and is not unsatisfiability:
  `∀x∃y (r(x,y) ∧ x≠y)` is unsat at carrier 1 and sat at carrier 2.
  `unsatisfiable_oracle` may come only from a run with no cardinality
  constraint. With a goal, a checked countermodel carries
  `not_entailed_under_unproved_translation` — `Fol.not_entails_of_check`, the
  sentence no prover can produce, weakened by the two things this layer does
  not prove.

  A solver answering `sat` whose model the checker REJECTS is a STOP_THE_LINE
  disagreement with its own block, counted in the summary and exiting non-zero,
  the way `tools/shacl_differential.py` treats a FALSE_CLEAN. It is never
  `rejected` as though the ontology were at fault and never `model_checked`.

  Mace4 is here because the dead toolchain has a live half: Prover9's
  refutations are uncheckable, and Mace4 is a finite model finder whose output
  is exactly what this layer certifies. Its symbols are MANGLED, because LADR
  reads a name beginning with `u`, `v`, `w`, `x`, `y` or `z` as a VARIABLE —
  measured on LADR 2009-11A, `p0(w0). -p0(k0).` is echoed as `p0(x).` and the
  run reports `exit (exhausted)` with no error at all.

### Fixed
- **An assertion on a punned entity was dropped from the first-order export
  SILENTLY, and the report said the axiom set was not weakened.** OWL 2 DL lets
  one IRI be a class and an individual at once; `OwlLean/Syntax.lean` does not,
  so the assertion is correctly outside the fragment — but
  `count_out_of_fragment` knew six named OWL constructs and nothing about
  punning, so `exports_a_weaker_axiom_set` was `false` over an export that was
  weaker than the graph. Found by the new model-certificate pipeline, which
  returned machine-checked countermodels for five of the nine triples the
  OWL-RL reasoner derives on
  `case-studies/blast-furnace-ironmaking/blast-furnace-ontology.ttl`, where
  `bf:Hanging` is an `owl:Class` that also carries `bf:hasSeverity
  bf:HighSeverity`. Now counted as `assertion on a punned entity` with its
  reason; the reading itself is unchanged.
- **A stop-the-line disagreement did not fail a `batch` run.** `src/batch.rs`
  decided the exit code from the presence of an `"error"` key, and a
  stop-the-line is not an error: the command ran and answered. Batch is the
  mode every tool in `tools/` uses, so in the one place the gate has to bite it
  did not. It now also reads the `stop_the_line` count, keyed on the field
  rather than on the command name.

### Added
- **Entailment preservation under graph projection, because coverage is the
  wrong measure and looks like assurance.** `src/projection_entailment.rs`
  (CLI `preserve`, MCP `graph_projection_entailment_check`) takes the claims an
  answer rests on and reports, for each one, whether the retrieved slice entails
  it exactly when the source does, with a sub-certificate the Lean checker
  accepts for every claim it preserves. `src/closure_diff.rs` (CLI
  `closure-diff`, MCP `onto_closure_diff`) is the goal-free form, for auditing a
  retrieval strategy rather than one answer, and reuses the same certificate
  index, checker runner, subset precondition, skolemiser and differential, so
  there is one place in the crate where each verdict word is produced. No new
  Lean was written: `OOCert.certificate_sound` covers the sub-certificates
  unchanged, and `OOCert.horn_certificate_sound` covers a run over a supplied
  Horn table, which earns
  `preserved_under_supplied_rules_checked` and never the plain word.
  Four outcomes are kept apart, because a lossy retriever and a hallucinating
  generator have opposite fixes: `preserved_*`, `lost_under_profile_unchecked`,
  `ungrounded_in_source` (NEITHER graph derives the claim) and
  `projection_only`. Measured on `benchmark/reference/pizza-reference.owl`, a
  file this repository ships: the whole ontology minus one `rdfs:subClassOf`
  triple scores `aggregate_coverage_ratio: 1.0` with `ok: true` while the
  conclusion the answer rests on is gone, and a three-triple slice scores
  0.00128 and preserves every claim with a checked certificate. Both are tests.
  See [decision 0007](docs/decisions/0007-a-slice-preserves-a-conclusion-or-it-does-not.md)
  and [docs/projection-entailment.md](docs/projection-entailment.md).
- **A monotonicity differential that runs on every call and is a defect
  detector for the engine, not for the retrieval.** OWL RL is monotone and a
  projection is a subset, so anything the projection entails and the source does
  not is a soundness bug in this engine. It is reported at `STOP_THE_LINE` with
  exit 2, and it is DISARMED, loudly and with its own reason, whenever its
  antecedent fails: the projection is not a subset (computed every run, never
  inferred from provenance), blank nodes could not be matched, or either run
  stopped at the iteration cap instead of a fixpoint. A green
  `violations: []` under a disarmed gate means "we did not look", so the two can
  never render the same. Run for real over the shipped corpus
  (`tests/projection_monotonicity_corpus_test.rs`): 275 ontologies swept, the
  gate ARMED on all 275, every source certificate accepted by `oo-cert`, and
  **no violations found**.
- `tests/gate_demonstration_test.rs`, which feeds every gate in this work the
  input built to trip it, PRINTS what the tool said, and asserts the same
  thing. A gate that cannot fail is decoration, and a gate whose failure nobody
  has read is close to it. Run it with `--nocapture`; a CI leg does.
- `Reasoner::run_full` reports `fixpoint_reached`, matching `run_horn`. A run
  that stopped at `reasoner_max_iterations` has a closure that is a LOWER BOUND,
  and until now a truncated closure was indistinguishable from a complete one,
  which is what would have made a correct engine look unsound to any consumer
  comparing two closures.
- `GraphStore::graph_store`, `graph_triples`, `named_graph_iris`,
  `materialised_inference_count`, `all_quads`, `parse_triples_ordered` and
  `canonicalise_triples`. The first copies a named graph into a fresh store's
  default graph BY MODEL TERM, which is the only route by which a slice can be a
  subset of its source in the strong sense, blank nodes included.

### Fixed
- **`onto_segment_retrieve` emitted slices that do not parse, which broke the
  pairing it advertises.** Every term was wrapped in angle brackets
  unconditionally, so a blank-node `owl:Restriction` superclass came out as
  `<_:b0>`, which is not a legal IRI. Since issue #93 `load_turtle` collects all
  or nothing, so one restriction superclass made the ENTIRE slice unreadable and
  `graph_projection_lossy_check` then reported `projection_parses: false` with
  `aggregate_coverage_ratio: 0.0` and no diagnosis. Measured on
  `benchmark/ontoaxiom/data/ontoaxiom/ontologies/pizza.ttl` and
  `benchmark/reference/pizza-reference.owl`, which is to say on essentially
  every OWL ontology here. Blank nodes are now written bare, and the
  angle-bracket trim no longer eats the closing bracket of a typed literal's
  datatype IRI.
- **`check_projection_loss` reported `ok: true` on a projection holding MORE
  than the source.** `coverage_ratio` clamps with `.min()`, so a seed whose
  slice carries triples the source does not read exactly 1.0 with empty dropped
  lists: a hallucinating retriever, or a slice of a different graph, scored a
  clean bill of health on the one input that should stop a pipeline. The clamp
  stays, because an unclamped "ratio" above 1.0 is not a ratio; the surplus is
  now named in `seeds_with_surplus` and `ok` requires it to be empty.
- `docs/lean-certificates.md` said the certified corpus was 122 files. Counted
  on 14 September 2026 under the test's own filter it is 290 tracked RDF files,
  21,256,445 bytes.
- The advertised tool count was stale before this change and is now measured.
  `src/server.rs` carried 110 distinct `#[tool(name = ...)]` macros while the
  README, the docs and the server's own instructions said 109: `onto_fol_export`
  landed without the count moving. With the two added here it is 112, counted
  from the source rather than incremented. The narrative comment in
  `src/graph.rs` about the removed store mutex no longer names a number, since
  what it is about is the lock and not the tool count.

### Changed
- **`coverage_ratio` is demoted, not deleted.** `ProjectionLossReport` gains
  `is_a_warrant: false` and a `warning` field carrying the sentence in the
  payload rather than only in the docs, so a renderer that walks the data still
  emits it, and the `graph_projection_lossy_check` tool description now carries
  it too, because a tool description is the text an agent reads when choosing
  and that is where the trap was living unlabelled. The number is neither
  necessary nor sufficient for entailment preservation and it moves the wrong
  way, rising as the projection grows, so a retriever tuned on it learns to
  fetch more rather than the right thing.

- **First-order export, over the translation a machine-checked adequacy theorem
  is about.** `fol --out DIR --format tptp|clif` (also `onto_fol_export` and
  batch `fol`) writes the loaded ontology as TPTP FOF or as ISO/IEC 24707
  Common Logic, and with `--goals FILE` one problem per conjecture, so an
  ontology can be handed to E, Vampire or any other first-order prover. The
  translation in `src/tptp.rs` transcribes `OwlLean/Translation.lean` from the
  sibling `owl-lean` project, whose `OwlLean.adequacy` is machine-checked with
  no `sorry`, no Mathlib and axioms `propext`, `Classical.choice`,
  `Quot.sound`. Everyone else's OWL-to-FOL exporter is validated empirically
  (FOWL, over 168 ChEBI modules) or proved on paper (Hets); LATIN's
  `OWL2toFOL.elf` has its cardinality constructors and `objectPropertyChain`
  commented out, and those are used by 37.2% and 45.9% of constrained real
  ontologies. The background axioms and the individual typing axioms the
  theorem requires are emitted, the freshness side condition is enforced at
  every call site rather than assumed, and both have machine-checked
  countermodels in `OwlLean/Refutations.lean` showing what goes wrong without
  them. **The correspondence between the Rust and the Lean is pinned by
  `tests/fol_translation_correspondence_test.rs` and is NOT itself proved**,
  which is stated in the module docs, in the JSON report and in the header of
  every emitted file. Constructs outside the fragment are named in the output
  with counts and reasons through `exports_a_weaker_axiom_set` and
  `constructs_not_exported`, the shape the description-logic layer already uses
  for `certifies_a_weaker_axiom_set`. CLIF is a second serialiser over the one
  translation, never a second translation, and is restricted to the
  first-order-equivalent fragment of Common Logic: no sequence markers, fixed
  arity, no quantification into a predicate position. See
  docs/first-order-export.md and decision 0005.
- **The CLIF export is gated against leaving the exactly semantically
  conformant subdialect.** ISO/IEC 24707 first edition A.4.2 says the
  subdialect using neither numerals nor quoted strings is exactly semantically
  conformant, so staying inside it makes CLIF entailment and Common Logic
  entailment coincide and the adequacy theorem needs no qualification at the
  CLIF end. `clif_stays_in_the_exactly_conformant_subdialect` walks every
  emitted sentence and fails on a bare decimal or a single-quoted string. The
  scope is stated exactly: no numerals and no quoted strings IN SENTENCE
  POSITIONS, with comment annotations the named exception.
- **`tools/fol_differential.py`, an ATP as a differential oracle and never as
  an authority.** It reasons with a certificate, exports one problem per
  claimed entailment from a separate unreasoned store, and asks E or Vampire.
  A conclusion the engine derives and the prover refutes is
  `CLAIMED_NOT_ENTAILED` and exits 1; a prover that gives up is
  `UNDETERMINED` and is never read as agreement. **An ATP verdict is an oracle
  opinion, exactly like pyshacl's in `tools/shacl_differential.py`**: a
  superposition refutation cannot be checked without a verified first-order
  calculus with unification, which does not exist in core Lean, so a
  disagreement is a bug in one of the two and the tool says so rather than
  adjudicating. With no prover installed it skips loudly with the install line,
  and `FOL_DIFF_REQUIRE_ATP=1` turns that skip into a failure. Run against E
  3.2.5 over FOAF it reported 58 disagreements on first use, all of them
  defects in the new export layer, listed under Fixed below.
- **SWRL and RIF Core front ends, so the logic-programming family is covered in
  fact and not only in architecture.** `lean/OOCert/Horn.lean` proves one
  soundness theorem good for every rule table at once and decision 0003 names
  RIF Core, Datalog and SWRL as the reason, but nothing in the repository could
  produce a rule table from a standard rule syntax: the only format anything
  read was `rules.tsv`, an internal encoding, and grep found no mention of SWRL
  or RIF outside that decision record. `rules-import --from swrl|rif`
  (`onto_rules_import` over MCP, `rules-import` in batch) closes that. SWRL is
  read out of a loaded RDF graph through the `swrl:Imp` encoding, reusing the
  one `rdf:first`/`rdf:rest` reader `src/tableaux.rs` already had for
  `owl:intersectionOf`; RIF Core is read out of its normative XML syntax.
  Datalog is deliberately not offered as a front end, because it has no single
  standard concrete syntax and a Datalog program over triples IS a `rules.tsv`
  table.

  **Only a fragment of each language is a Horn table over triple patterns, and
  the exact fragment is in docs/rule-syntax-front-ends.md and in every
  response.** SWRL built-in atoms, `swrl:SameIndividualAtom`,
  `swrl:DifferentIndividualsAtom`, `swrl:DataRangeAtom`, anonymous class
  expressions and an empty head are refused; RIF `Equal`, `External`, `Expr`,
  `rif:local` constants, `List` terms, `Or`/`Neg`/`Naf`, an existential
  conclusion, an `Atom` of arity 0 or 3+, `rif:Import` and the presentation
  syntax are refused. Every refusal is NAMED AND COUNTED, and by default one
  refusal fails the whole import with no table written: a rule set that quietly
  lost half its rules still reaches a fixpoint and its certificate still checks
  green, which is a sound proof about a rule set nobody wrote.
  `--allow-partial` imports the rest and flags the result
  `certifies_a_weaker_rule_set`, the name the DL model-certificate block
  already uses for the same idea.

  Every rule a front end emits is named `swrl/…` or `rif/…` and no built-in
  rule is, so an imported table can never render identically to the built-in
  one and can never earn the absolute verdict. It always lands on
  `entailed_under_supplied_rules` under `OOCert.horn_certificate_sound`.
  `tests/rule_syntax_frontend_test.rs` runs a real rules file in each syntax
  through the engine into `lake exe oo-horn check` and asserts the verdict it
  gets back; `no_front_end_can_name_a_rule_the_way_a_built_in_is_named` pins
  the naming with no Lean present, and `a_partial_import_can_never_be_silent`
  pins that no combination of arguments writes a table with a refusal recorded
  and the weaker-rule-set flag false.

- **Derivation certificates, checked by a proved-sound Lean checker.**
  `reason --certificate DIR` (also `onto_reason`'s `certificate_dir` and batch
  `reason --certificate`) writes `asserted.tsv` and `derivations.tsv`: every
  inferred triple with the rule that produced it and the premises the rule
  read, in a fixed order per rule. `lean/` holds a checker for that format
  whose soundness is a machine-checked theorem, `OOCert.certificate_sound`,
  with its axioms pinned by `#guard_msgs` so that a `sorry` fails the build: a
  certificate it accepts contains only triples entailed by the asserted graph
  under the RDF-based semantics of the twenty rules' vocabulary. Core Lean, no
  Mathlib, no dependencies. A new CI job builds the proofs, certifies every
  RDF file the repository ships, and appends forged lines the checker must
  reject. `owl-dl` refuses the flag rather than pretending it has a rule
  trace. See docs/lean-certificates.md and decision 0002.

### Fixed
- **An ASSERTED role edge skipped its `rdfs:domain` and `rdfs:range`, so an
  inconsistent ABox was reported consistent.** Domain and range are deliberately
  not GCIs: as `∃p.⊤ ⊑ D` and `⊤ ⊑ ∀p.R` they put a disjunction on every node,
  and hqdm.owl alone carries 525 of them, so they are held as role metadata and
  applied when an edge is created. Two places create an edge and only one
  consulted that metadata. `Tableau::create_successor` applied it; the ABox
  builder wrote asserted role assertions, and the inverse back-edges it
  materialises for them, straight into the edge map. Every other role-sensitive
  rule reads edges through `successors()` and so was unaffected, which is why
  exactly these two constraints were weaker on an asserted edge than on a
  generated one. The consequence was a false clean: an ontology whose only
  contradiction is that an asserted edge forces its subject into a class
  disjoint from one it already carries came back `consistent: true` with
  `undecided: false`, the strongest answer the checker can give. Both paths now
  go through one `Tableau::add_role_edge` primitive. It also applies the
  constraints stated on the role's INVERSE, which NEITHER path applied before:
  `a r b` entails `b r⁻ a`, so `r⁻`'s domain binds `b` and its range binds `a`,
  and a symmetric role is its own inverse and rides the same clause. Found by
  the model-certificate layer, which had been refusing to certify these
  completion graphs because they are not models of the range axiom;
  `tests/dl_model_certificate_test.rs` pinned the defect and now pins the
  repair.
- **GCIs did not reach an individual named only as the object of a role
  assertion.** The ABox builder gives the GCIs to every typed individual and
  `create_successor` gives them to every generated successor, but an IRI that
  appears only as an edge's object got a bare node carrying nothing but its own
  nominal. A GCI holds of every element of the domain, so that node was a hole
  the check could not see into, and an ABox whose only contradiction landed
  there was reported consistent. Same shape as the domain/range split, found in
  the sweep for it.
- **A rule concluding a triple with a non-IRI PREDICATE left the store half
  materialised, with no certificate, and reported failure.** `rdfs7` reads
  `s sub o` and `sub rdfs:subPropertyOf super` and concludes `s super o`, and
  nothing required `super` to be an IRI. `:p rdfs:subPropertyOf [ owl:inverseOf
  :q ]` is enough, and that is exactly what the OWL 2 mapping to RDF produces
  for `SubObjectPropertyOf(:p ObjectInverseOf(:q))`, so an ordinary OWL
  ontology made `reason` fail with `Parser error: The predicate of a triple must
  be an IRI`. The failure was not clean: `GraphStore::load_ntriples` streams,
  inserting each quad as it parses it, so the batch failed PARTWAY. Measured on
  one fixture over three consecutive runs of identical input, 40, 9 and 24 of
  40 good inferences stayed in the store, the number being hash iteration order,
  and `run_full` then returned the error and never wrote the certificate. The
  store was left holding uncertified inferences while the caller was told the
  run had failed. In `--dry-run` the materialiser never ran, so the certificate
  WAS written, containing a conclusion no RDF serialiser can express; the Lean
  checker holds terms as opaque strings and accepts it. Reachable from `rdfs7`,
  `prp-inv1`, `prp-inv2` and `cls-hv1`, each of which takes its conclusion's
  predicate from an object position where RDF permits a blank node or a literal.
  Found by the new property tests at case 115, shrunk to two triples.
- **`cls-avf` could still conclude a triple with a LITERAL subject.** The same
  defect one position over, found while measuring the reach of the one above.
  `cls-avf` derives `y rdf:type c` from `x rdf:type ∀P.c` and `x P y`, so an
  `owl:allValuesFrom` restriction on a property with a literal value derived
  `"x" rdf:type :D` and broke the materialiser the same way. The subject case
  was found on 30 August 2026 and guarded at `prp-symp`, `prp-inv1`, `prp-inv2`
  and `eq-sym`; `cls-avf` was not among them, and this one needs no unusual
  modelling at all. Both positions are now decided in ONE place,
  `writable_triple`, shared with `run_horn`, which was the only path that
  already refused either: a refused conclusion is not materialised, not
  certified and not available as a premise, and the run reports
  `skipped_unserialisable` with examples. `tests/reason_unwritable_predicate_test.rs`
  pins every reachable rule, and pins that `prp-symp` and `prp-trp` are NOT
  reachable, because their property must already be the predicate of a stored
  triple and is therefore an IRI.
- **`owl:FunctionalProperty` and `owl:InverseFunctionalProperty` were
  completely inert, and the module documentation claimed both.** Functionality
  is encoded as the GCI `≤1 R.⊤` and inverse-functionality as `≤1 R⁻.⊤`. Two
  things then cancelled each other out: `add_label` returns early for
  `Concept::Top` and never stores it, and the ≤-rule counted matching
  successors with `labels.contains(&filler)`, which with `filler == ⊤` is false
  on every node that will ever exist. So the bound counted zero successors, could
  not be violated, and no merge ever fired. A functional property with two
  distinct fillers in disjoint classes came back `consistent: true` with
  `undecided: false`. The ≥- and ∃-rules used the same test and so also counted
  zero, manufacturing successors they already had. All three now go through one
  `node_satisfies`, which is where `⊤` is handled; `has_clash` had special-cased
  `⊤` for cardinality LABELS on one node all along, and only the
  successor-counting sites were missed. The ≤-rule also no longer marks a bound
  processed before it branches, which limited it to ONE merge per node: with
  three fillers under `≤1` a single merge leaves two and the branch was returned
  as a model of a constraint it visibly breaks. Termination is argued at the
  change and rests on the recursion depth, which increases by one on every merge
  and is hard-capped. Measured over a 20-ontology corpus this repair costs
  nothing: times within noise, node counts flat or lower (the ∃/≥ half stops
  building redundant successors), and not one verdict moved.
- **The role hierarchy was not closed under inverses, so a constraint on the
  inverse of a super-role never reached a sub-role's edge.** `r ⊑ s` entails
  `r⁻ ⊑ s⁻` — if `(x,y) ∈ r` then `(x,y) ∈ s`, so `(y,x) ∈ r⁻` implies
  `(y,x) ∈ s⁻` — and that was simply never computed. Each role's `rdfs:domain`
  and `rdfs:range` are folded over its transitive super-roles once and consulted
  per edge, so a domain stated on `s` already reached an `r` edge; a domain
  stated on `s⁻` did not, because `r⁻` was not known to be below `s⁻`. The
  closure is one pass, not a fixpoint: `inverse_roles` is an involution, so
  re-applying the rule to a pair it adds yields the pair it came from.
  Transitivity is still left to the existing downstream closure, which now runs
  over the enlarged relation. Because it is applied at parse time, the model
  certificate's `SubRole` axioms describe the same hierarchy the reasoner used.
- **An IRI that is never typed contributed no role assertions at all, which is
  a false clean now that asserted edges carry their domain and range.**
  Individuals were discovered by walking subjects that have an `rdf:type` and
  keeping the ones whose type is recognisable as a class, so a subject that is
  never typed — or is typed only by a vocabulary this reasoner does not treat as
  a class, a `skos:Concept` say — contributed neither its edges nor itself. An
  individual with two role assertions whose domains are disjoint classes is
  inconsistent on those two triples alone and the check never saw them. The
  object side of the same hole was already closed; this is the subject side, and
  the filter is narrow: IRIs only, never something already declared a class or a
  property, and only when the subject actually asserts a declared object
  property. `build_abox_tableau` now builds a node for BOTH endpoints of a role
  assertion, and "this ontology has no ABox" now means no role assertions
  either, in `check_abox` and in `certify_abox_consistent` alike, because those
  two guards must agree or the certificate layer declines to certify an ABox the
  reasoner decided.
- **`individuals_checked` undercounted by exactly the individuals the reasoner
  knew least about.** It was taken before the nodes for role-assertion endpoints
  were added. A node that carries labels, carries the GCIs and can clash has
  been checked whatever its `rdf:type` says, and reporting `0` also suppressed
  the entire `abox` block from the output. It is now one per node in the ABox
  tableau.
- **Every phase of a reasoning run shared one wall-clock deadline fixed when
  the reasoner was built.** The satisfiability sweep, the subsumption sweep and
  the ABox check all read one `Instant` computed in `DlReasoner::from_graph`, so
  whichever ran first spent the clock and the ABox check — which runs last, and
  is the one a user reads about their own data — reported `undecided` on an ABox
  it decides in microseconds. Honest rather than false, which is why it
  survived, but a loaded machine silently degraded an answer that was there. The
  reasoner now holds the budget as a DURATION and each phase opens its own. The
  number is unchanged and no cap was raised. A run that does not finish now also
  says WHICH phase ran out, in `budget_exhausted_in`, because the three draw on
  different settings and "incomplete" alone tells a reader nothing they can act
  on. Cost, measured: on the five corpus ontologies that exhaust the budget the
  wall clock goes from ~10s to 30-40s, since four tableau phases now each get the
  configured per-test budget instead of four sharing one already-expired instant.
  No verdict changed on any of the twenty.
- **`classify_timeout_ms` had never bounded a real run, and now bounds one or
  says it does not.** It defaults to 180 000 ms and its own documentation called
  it "the budget that actually bounds the run". Two separate reasons it was
  neither. AT THE SHIPPED SETTINGS IT COULD NOT FIRE: four phases —
  consistency, satisfiability, subsumption, ABox — each opened a
  `tableaux_test_timeout_ms` budget of 10 000 ms, and four times ten is forty,
  which is less than a hundred and eighty, so the ceiling was dead arithmetic.
  And it DID NOT COVER THE RUN: the setting was read inside `classify_parallel`
  and nowhere else, so the three phases around classification each opened a fresh
  budget outside it and a run could exceed its own ceiling by three further phase
  budgets. WITNESSED, not inferred: with `classify_timeout_ms` set to 1 ms over
  an 80-class ontology, the pre-fix engine reported
  `budget_exhausted_in: ["satisfiability", "subsumption"]` and no `abox` — the
  ABox check had opened a fresh 10 000 ms deadline after the ceiling was already
  spent. The explanation loop, the fifth phase, had no wall clock AT ALL —
  `Tableau::new_with_tracing` leaves `Budget::deadline` at `None` — and `run`
  performs one such tableau per unsatisfiable class, in a loop, straight after a
  classification that may have just been cut short for want of exactly that
  budget.
  The ceiling is now enforced over every phase, by intersecting it with each
  phase's own deadline rather than by minting a fifth budget beside them. That
  costs nothing measurable: a tableau already checks one deadline inside its
  expansion loop, and it is now handed the earlier of the two. Minting a deadline
  per TABLEAU is what would make 180 000 ms the bound that fires, and it is what
  took the corpus from 67s to over 600s with no verdict changing; it is still not
  done. That 67s is a number from an earlier session over a corpus nobody wrote
  down, kept as the reason a route was abandoned and flagged in the source as
  unreproducible, which is why `tests/reasoner_budget_corpus_bench.rs` now pins
  two corpora that ARE in the tree. What is done instead is the part that was missing, which is SAYING SO:
  every `owl-dl` run now carries a `budget` block naming both settings, the five
  phases, the worst case the phase budgets permit, which of the two bounds
  actually stops the run — `global`, `phase`, or `none` — and a sentence of prose
  saying why. A knob that reads as a safety limit may not enforce nothing; where
  it cannot be the binding one, the output says that in words rather than leaving
  a reader to do the arithmetic from two settings and a phase count.
  And the knob is now a knob. Neither budget appeared in `ReasonerConfig`, so
  neither could be set from `config.toml` at all — `apply_reasoner` wrote the
  depth cap, the node cap and the iteration cap and touched neither clock —
  while three comments in `src/tableaux.rs` referred to
  "`[reasoner] classify_timeout_ms`" as though it were a setting. The only way
  to move either was a setter that exists for tests: `set_tableaux_test_timeout_ms`
  was documented as "used by the CLI `--reason-timeout-ms` flag", and there is no
  such flag anywhere in `src/` — grep for it and the only hit is the sentence
  claiming it. Neither reasoner clock had a user-reachable setting of any kind,
  and both were documented as though they did. Worse than unreachable: `Config`
  does not deny unknown fields, so a user who wrote
  `[reasoner] classify_timeout_ms = 30000` got a clean parse, no warning and no
  effect — the setting was accepted and discarded. A ceiling nobody can lower is
  the strongest form of a limit that enforces nothing, and the note this now
  prints tells a reader to lower it. `[reasoner] classify_timeout_ms` and
  `[reasoner] tableaux_test_timeout_ms` are real keys; `0` means OFF for both,
  not "use the default", which is the opposite of the three caps beside them and
  is documented where they are declared.
  Corpus cost, measured with the new and reproducible
  `tests/reasoner_budget_corpus_bench.rs` over two corpora, THREE runs of each
  build alternating so they share the machine's load. Twenty case-study
  ontologies, none of which reaches a budget: 0.33 / 0.09 / 0.09s before,
  0.10 / 0.34 / 0.08s after. Ten from `benchmark/` that do, two of them
  exhausting one: 62.42 / 62.78 / 65.10s before, 63.75 / 62.62 / 64.55s after.
  Unchanged — the "after" range lies inside the "before" range, and two runs of
  the SAME build differ by more than the two builds do. One run of each would not
  have shown that, and the first pair taken did read as a one-second regression.
  It also has to be unchanged, because at the shipped settings the intersection
  produces the same instant the phase budget alone did. Pinned by
  `tests/reasoner_global_budget_test.rs`.
- **Definition realization skipped every individual without a named
  `rdf:type`.** `realize_definitions` iterated `individual_types`, so an
  individual with no `rdf:type` at all — named only by its own role assertions —
  and an individual typed ONLY by an anonymous class expression were never
  realized into a defined class, however completely they met the definition.
  `build_abox_tableau` has given both a node for some time, because `rdfs:domain`
  binds them and a disjointness axiom can refute them: the consistency check saw
  them and the realizer did not. A false NEGATIVE rather than a false clean,
  which is why it survived. Realization now runs over the same individual
  universe the ABox tableau is built from, so the two cannot drift, and a
  conjunct of an anonymous `rdf:type` discharges the definition conjunct it is
  spelled the same as, because `x : C ⊓ D` entails `x : C`. Widening the universe
  cannot widen what matches: `satisfies` declines everything outside its
  fragment, so an empty named-type set can only fail. Pinned by three tests in
  `tests/abox_realization_test.rs`, one of them a negative control.
- **The three-way differential skipped in CI, and the green tick said nothing
  about it.** The `python` job installed the `dev` extra and nothing else: no
  `cargo build`, so no Rust engine; no elan, so no `oo-horn`.
  `test_horn_three_way_differential.py` ran its own preflight, found neither of
  the two implementations it compares against this one, and skipped every test in
  the file. MEASURED on this tree with the engine hidden: `14 skipped`, exit 0.
  A gate that passes by not running, in the repository that exists to attack
  that. Three more files skipped for want of `pyshacl` and `hnswlib`, two extras
  the job did not install.

  Two things were missing and both are here. The job now BUILDS what the tests
  need — `leanprover/lean-action` on `lean/` for `oo-horn`, a release build of
  the engine, and the `shacl` and `align` extras — and `python/tests/conftest.py`
  makes `OO_REQUIRE_FIXTURES=1` mean on this side what `tests/common/mod.rs` has
  made it mean on the Rust side: a skip is a failure. The rule is GLOBAL rather
  than per-call-site, because in Python a skip needs no helper to write and a
  per-call-site rule would miss the next one; a skip that is deliberate rather
  than missing carries `@pytest.mark.oo_opt_in`, and there is exactly one, the
  twelve-minute full-corpus run. Collection-time skips are caught too, through
  `pytest_collectreport`, or the three `importorskip` files would have stayed
  exempt from a rule written only in `pytest_runtest_makereport`.

  Both directions measured, on this tree, same command: with the engine hidden,
  `4 failed, 1 skipped, 9 errors`, exit 1 — it can fail. With everything present,
  `67 passed, 1 skipped`, exit 0, and the one skip is the opt-in twelve-minute
  differential. Four Rust files in the same position — `certificate_boundary_proptest`,
  `reason_rl_coverage_test`, `rule_syntax_frontend_test`, `reason_horn_emit_test`
  — each call `common::skip_unless` on lake, and lake is installed in the `lean`
  job, but no leg there invoked them: so in the one job that could have run them
  they were not run, and in the job that ran them (`build`, with no lake) they
  skipped. They are now four strict legs in `lean`, and pass.
- **`docs/ci-gates.md`: which gates actually run, as a table.** Thirty-four test
  files in this repository can skip, twenty-five Rust and nine Python. For each,
  the table says what it needs, whether any job provides it, and whether the skip
  becomes a failure there. Nineteen Rust and eight Python files are strict; five
  Rust and one Python file skip wherever they run, and the reason is written down
  for each, with what closing it would cost; the twenty-fifth Rust file is the
  new corpus bench, `#[ignore]`d because it measures wall clock, which the table
  records as not run BY DESIGN rather than letting it read as an oversight.
  `claimcheck_pizza_bench.rs` was the
  one skip in the Rust suite invisible to BOTH halves of the convention: it
  printed a bare `SKIP:` that the `build` job's counter does not match and that
  `OO_REQUIRE_FIXTURES=1` could not promote. It goes through `skip_unless` now
  and still skips everywhere, which is now visible. The three commands that
  regenerate the three lists are at the bottom of the page, so the table can be
  re-derived rather than trusted.

### Known defects
- **`owl:AsymmetricProperty` is not modelled.** It is now DECLARED, in
  `unmodelled_constructs`, alongside `owl:ReflexiveProperty` and
  `owl:IrreflexiveProperty`. Asymmetry constrains a PAIR of edges rather than a
  node's concept membership, so SHIQ without nominals has no label that states
  it; modelling it needs an edge-level clash rule and its own termination
  argument. Before this it was in neither place — not implemented, and not
  declared — so an ontology using it got a clean verdict with no sign that a
  constraint had been dropped.
- **The CLIF export produced files that parse cleanly and yield NOTHING.**
  Every sentence was emitted as `(cl:comment '...' SENTENCE)`, the shape
  ISO/IEC 21838-2's BFO files use. Measured against both CLIF parsers that
  exist, that form is discarded: py-typedlogic returns an empty theory and
  Macleod has no production for it, and both do the same to BFO's own files. A
  file that is formally valid and practically empty is the assurance-laundering
  shape this project exists to attack, and it was in this project's own output.
  The default is now a standalone `(cl:comment '...')` phrase followed by a
  bare sentence, which py-typedlogic reads back at exactly the count the
  exporter reports (7, 161, 251, 107 and 705 sentences over five ontologies);
  `--clif-comments wrapped` keeps the old shape and the docs say what it costs.
- **CLIF comment strings were double-quoted, and quote style was bound to
  operator spelling so no flag combination could emit conforming CLIF.**
  ISO/IEC 24707 A.2.2.2 makes the single quote the string delimiter. The choice
  had been justified by matching the CLIF files ISO hosts for ISO/IEC 21838-2,
  and that corpus has been withdrawn by its own maintainers: BFO's release
  notes of 7 December 2025 say "Comment texts are surrounded by single, not
  double quotes". The ISO-hosted files carry 369 double-quoted `cl:comment`
  forms; BFO master carries 356 single-quoted and none double-quoted. Comment
  strings are now single-quoted in both dialects and the two settings are
  independent.
- **The CLIF text was unnamed.** All 227 COLORE texts are named, Macleod
  refuses an unnamed one with "Error in ontology: bad URI", and py-typedlogic
  otherwise reports the first comment as the theory's name. The text now
  carries the ontology's own `owl:Ontology` IRI where it declares one, written
  bare because Macleod's lexer has no double-quote token.
- **Two false claims in the first-order export docs.** They said a CLIF file in
  one dialect's spelling does not parse in the other's tools; py-typedlogic
  maps both spellings to identical results with identical sentence counts. They
  also implied Macleod reads the `colore` output; it reads neither, because it
  cannot lex an IRI in a symbol position at all. Both are corrected and the
  measurements are in docs/first-order-export.md.
- **A property characteristic overrode an explicit `owl:DatatypeProperty`
  declaration in the first-order export.** FOAF declares `foaf:msnChatID` as
  both `owl:DatatypeProperty` and `owl:InverseFunctionalProperty`, which OWL 2
  DL forbids and RDF-serialised vocabularies assert anyway. The characteristic
  won, so the property was exported as an object property throughout and every
  axiom about it used the wrong symbol. `OwlP2` is a disjoint sum, so `op:p`
  and `dp:p` are unrelated predicates and the difference is not cosmetic. The
  declaration now wins and a characteristic on a data property is dropped and
  named. Found by `tools/fol_differential.py` on its first real run.
- **The goal builder did not map `owl:Thing` and `owl:Nothing`, and did not
  consult the entity-kind classification.** A derived triple
  `X rdfs:subClassOf owl:Thing` became a subsumption under an atomic class
  symbol occurring in no axiom rather than under the translation's `top`, and a
  goal about a data property asked about `op:p` while the axioms spoke about
  `dp:p`. Fifty-two of FOAF's 181 claimed entailments came back as
  disagreements that were entirely this; the remaining six were the
  declaration-versus-characteristic defect above. Also found by the
  differential.
- **The differential exported from the store the reasoner had just materialised
  into**, so every conjecture was entailed by the theory already stating it and
  the run could not fail. A deliberately broken exporter still scored clean
  under it. The reasoner and the exporter now run against separate stores, the
  export loads the certificate's own `asserted.tsv` so the two see the same
  graph down to the blank node labels, and a triple-count mismatch aborts the
  run rather than reporting a differential that cannot fail.
- **The refutation layer counted the OWL 2 RL rules that conclude `false` as
  sixteen, and there are seventeen.** The missing one is `dt-not-type`, from
  Table 8 of OWL 2 Profiles, and the undercount reached a consumer: `oo-refute
  check` told a caller whose refutation was rejected that "fifteen other OWL 2
  RL clash rules have no condition in this checker", one fewer than the truth.
  `lean/OOCert/Refute.lean` now carries the full list with the W3C table each
  rule comes from, so the number can be re-counted rather than trusted, and it
  states the split the number hides: of the sixteen this checker does not
  implement, fifteen are expressible here and simply absent, while
  `dt-not-type` cannot be stated at all, because `OOCert.Semantics` has no
  datatype value space and says so. That is the same ground on which
  `src/reason.rs` keeps the whole `dt-*` family out of the engine, and the
  reason is now written where the count is instead of being inferable from
  another file. Prose and one report string only; no theorem changed, and the
  checker still implements exactly `cax-dw`.
- **`sh:sparql` ignored `sh:prefixes` and merged every `sh:declare` in the
  shapes graph into one prologue.** A prefix bound to two namespaces emitted
  two `PREFIX` lines, SPARQL took the last, and which one won was decided by
  store row order: the constraint pointing at the loser matched nothing and the
  run reported `conforms: true` with nothing in `skipped_constraints`. Two
  shapes files that were the same RDF graph could give opposite verdicts. A
  false clean, in the function the `#132` fix sits next to. Declarations are
  now scoped per constraint through `sh:prefixes`, `owl:imports*` and
  `sh:declare` as SHACL 5.2.1 says; a constraint that names no set keeps the
  permissive whole-graph merge, but an ambiguous merge is refused with a
  recorded reason rather than guessed.
- **`sh:deactivated true` was ignored on a `sh:sparql` constraint node.** The
  constraint ran, its rows were reported, and the run returned a confident
  `conforms: false` where SHACL 5.3 says there are no results. The predicate
  was already honoured on node shapes and property shapes. There was also no
  unimplemented-predicate complement over constraint nodes at all, so any other
  `sh:` predicate written there was invisible; there is one now.
- **Any `sh:select`, `sh:pattern` or `sh:message` containing a typed or
  language-tagged literal was truncated.** The helper that strips a literal's
  quoting searched the whole string for `^^` and `"@` and cut there, so
  `FILTER(?d < "2025-01-01"^^xsd:date)` was chopped mid-query. The constraint
  then failed to parse and was recorded as unrunnable with an error blaming the
  author, leaving `conforms: null`, zero violations and exit 0. Date and
  numeric comparisons are the most common SPARQL constraints there are. The
  value is now read with the RDF parser instead of by string surgery.
- **A blank-node node shape applied every property shape in the file to its own
  targets.** The shape was spliced into the query text, and `_:label` in a
  SPARQL body is a non-distinguished variable, so `[] a sh:NodeShape` meant
  "anything that has a property shape". Two such shapes with disjoint targets
  reported conforming data as non-conforming. Shape terms are now bound by
  substitution, the same mechanism `$this` pre-binding uses.
- **`source_shape` named the enclosing node shape rather than the shape
  carrying the constraint**, for all fifteen property-borne constraint sites.
  Two property shapes on one path under one node shape therefore stayed
  indistinguishable, which is the case #131 was filed about. pyshacl returns
  the property shape and this now agrees. The node shape is still reported,
  under `node_shape`.
- **The reasoner was not a fixpoint of its own rule set.** Only the `rdf:type`,
  `rdfs:subClassOf` and `rdfs:subPropertyOf` indices were rebuilt each
  iteration; every schema index was filtered once out of the run-start
  snapshot, so a schema triple the reasoner itself derived was never used and
  running `reason` twice derived more than running it once. That matters most
  for certificates: materialising turns one run's conclusions into the next
  run's premises, so `asserted.tsv` could list the reasoner's own output as an
  axiom.
- **Four rules could conclude a triple with a literal subject.** `prp-symp`,
  `prp-inv1`, `prp-inv2` and `eq-sym` take their conclusion's subject from an
  object position, so a literal object produced a triple no serialisation can
  express. Materialisation then failed on the whole batch, losing every
  inference including the sound ones, at a line number that moved between runs
  because it depends on hash iteration order.
- **`cls-hv1` was not W3C's `cls-hv1`.** It was the composite of `cax-sco` and
  `cls-hv1`: it required an explicit `rdfs:subClassOf` hop, so an individual
  typed directly with the restriction derived nothing, while the certificate
  put a W3C rule name in front of the reader. The W3C form is used now and
  loses nothing, since the composite case is `rdfs9` followed by it.
- **`rdfs3` dropped every range inference onto a blank node.** The guard
  required an IRI when the invariant it needs is "not a literal", so a
  blank-node value never got typed and `rdfs9` starved behind it.
- **`oo-cert` exited 1 rather than the documented 2 when a certificate file
  could not be read**, so a harness written to the contract reported an
  unreadable file as a rejected certificate.
- **The `lean` CI job could not pass.** The `lake --version` probe ran from the
  crate root, the one directory with no `lean-toolchain` in its ancestry, and
  `leanprover/lean-action` installs elan with no default toolchain. The probe
  reported lake as missing and `OO_REQUIRE_FIXTURES=1` turned that into five
  panics. Every local run was green because a developer machine has a default
  toolchain.
- **`sh:sparql` reported `conforms: true` when any single focus node
  conformed (#132).** The author's SELECT was wrapped as a subquery under a
  `VALUES ?this` clause. A subquery is evaluated bottom-up with no outer
  variable in scope, so `$this` was unbound inside it, `FILTER NOT EXISTS`
  asked whether ANY node matched, and one clean record hid every dirty one;
  when every record failed the empty solution joined with all of them and the
  count looked right. `$this` is now pre-bound per focus node through
  Oxigraph's substitution, which is the mechanism SHACL-SPARQL 5.3.2
  specifies. Blank-node focus nodes, previously excluded because VALUES
  cannot name them, are evaluated. On the 39-shape case from the issue the
  engine and pyshacl now agree exactly: 249 results, 245 distinct
  record-shape pairs. A bound `?message` overrides `sh:message`, `?path`
  becomes `result_path` and `?value` becomes `value`.
- **Violations now name the shape and constraint component that produced
  them (#131).** Every violation carries `source_shape` (the shape IRI),
  `source_constraint_component` (the `sh:*ConstraintComponent` IRI) and
  `result_path` wherever a path is known. Existing keys are unchanged.
- **`owl-rl-ext` derived the converse of a subclass axiom.** `cls-svf1`
  inferred `x rdf:type C` from `C rdfs:subClassOf ∃p.D`, `x p y` and
  `y rdf:type D`, and treated `x p D`, with `D` the filler class IRI itself,
  as a witness. Neither has a sound rule; both derivations are gone. The
  `owl:equivalentClass` case that made the first look right is carried by
  `rdfs9` over the `rdfs:subClassOf` triple `scm-eqc` emits. Found while
  giving every rule a soundness proof for the certificate checker.
- **Malformed `owl:intersectionOf` and `owl:unionOf` lists no longer fire the
  class rules.** A list is read only when every node carries `rdf:first` and
  `rdf:rest` and the chain reaches `rdf:nil`; the old lenient walk derived
  from whatever it recovered.

## [1.3.0] - 2026-09-04

> `v1.2.1` was tagged from inside this range (`5208de8`) without a version bump
> and without a section of its own, so the binary published as
> `ghcr.io/fabio-rovai/open-ontologies:1.2.1` reports itself as 1.2.0. Its 114
> commits are documented below rather than separately, and the bump that should
> have accompanied that tag lands here.

### Fixed
- **`reason` published inferences as assertions.** Materialised triples were
  merged into the default graph with no marker, so an inference was
  byte-identical in form to a statement a person had written and `save` wrote it
  out: a source of 8 triples came back as 9, newly asserting
  `<http://ex.org/ghost> a <http://ex.org/Person>`, true only under a range
  entailment over a dangling reference. `InferenceTarget::Inferred`, reachable
  as `onto_reason`'s `inference_graph` option, materialises into the named graph
  `https://open-ontologies.org/graph/inferred` instead. A separate graph rather
  than a marker triple, chosen on failure direction: a marker obliges every
  consumer to filter and the one that forgets publishes an inference as an
  assertion, while a separate graph means the consumer that forgets sees fewer
  triples and never wrong ones. Naming the graph is not what closes it, since
  `serialize` flattens named graphs for the triple formats by design; that one
  graph is now withheld from Turtle, RDF/XML and N-Triples, and kept for TriG,
  N-Quads and JSON-LD, which carry the name and lose nothing. Opt-in, default
  unchanged. `owl-dl` refuses the target rather than merging into the default
  graph while the caller believes otherwise. ADR in
  `docs/decisions/0001-an-inference-is-not-an-assertion.md`.
- **A soundness test read an unfinished reasoner run as a verdict.**
  `is_consistent()` read `consistent` and ignored `complete`. Consistency starts
  true and is falsified by finding a clash, so a run that hits a budget reports
  `consistent: true` with `complete: false`, and reading only the first field
  treats "I ran out of budget" as "I proved it". Two assertions failed once on a
  loaded machine with a message accusing the reasoner of unsoundness; the engine
  had set the flag correctly and the reading was wrong. The assertions are
  unchanged in strength, and an unfinished run now fails saying what happened.
- **The DL reasoner discovered entities by their typing declarations rather than
  by the axioms that use them, and its headline `consistent` flag answered for
  the TBox alone.** Three defects, one root cause, found from the outside by
  probing the shipped binary with deliberately broken ontologies rather than by
  reading the code. A class declared only through `rdfs:subClassOf`,
  `owl:equivalentClass` or `owl:disjointWith` - never typed `owl:Class` - was
  invisible to the satisfiability sweep, so an unsatisfiable class was reported
  satisfiable by omission. An individual typed into a plain class - never typed
  `owl:NamedIndividual`, which instance data in the wild almost never is - never
  reached the ABox check, so the textbook inconsistency of one individual in two
  disjoint classes sailed through. And even when the ABox check DID prove an
  inconsistency, `reason owl-dl` published `"consistent": true` in the same JSON
  object as the proof of false, because the flag was computed from the TBox
  alone. Classes are now harvested from all three axiom positions, individuals
  from any rdf:type pointing at a known class (with schema declarations
  excluded, so a class never doubles as an individual), and the headline flag is
  the conjunction of TBox and ABox verdicts, with `tbox_consistent` exposed
  separately. The three-valued discipline is preserved: an undecided ABox still
  defaults to consistent. The probes that exposed all three are preserved as
  regressions in `tests/tableaux_discovery_test.rs`.
- **Three more tools answered about the default graph alone, so their answers
  depended on the serialisation the data arrived in.** Same defect as the two
  halves of #108, found by loading identical content as Turtle and as TriG and
  comparing the reports rather than by reading the code. `onto_vocab_check`
  read zero declared terms from an ontology loaded as TriG or N-Quads and
  bailed with a warning telling the caller to load an ontology they had already
  loaded. `onto_communities` reported no communities and the note "no relations
  between named subjects and objects", asserting a fact about the corpus it had
  not checked. Shape induction counted no instances and returned an empty
  lattice, indistinguishable from a class that genuinely has none. All three now
  read the union of every graph. `tests/serialisation_invariance_test.rs` pins
  the rule and names the modules still unmeasured, since roughly thirty run
  internally authored SELECTs and only four have been checked (#108).
- **`onto_shacl` validated the default graph and nothing else, so whether data
  was checked at all depended on the serialisation it arrived in.** Every
  data-side query ran through the store's default dataset specification, which
  is the default graph alone, so an ontology and its instances loaded from
  Turtle validated while the identical triples loaded from TriG or N-Quads
  selected no focus nodes: `focus_nodes: 0`, `unmatched_shapes` populated, and
  the `nothing_matched` null verdict. That is a truthful answer to a question
  nobody asked, which is why it never arrived as a bug report. The data-side
  queries now read the union of every graph in the store, added as
  `GraphStore::sparql_select_union` so the plain `sparql_select` keeps the
  dataset a hand-written query expects. `GRAPH ?g` still ranges over the named
  graphs, so nothing written against the old form changes meaning.
  **This can turn a null or a vacuous pass into a real `conforms: false`**,
  which is the point: the violations were always there and were not being
  looked at. Reports now carry `scope`, today always `all_graphs`, so a verdict
  says what it selected over before temporal scoping makes that vary (#108).
- **A constraint asserted on the node shape itself was never evaluated and
  never reported, so `sh:closed true` over data carrying an undeclared
  predicate returned `conforms: true`.** The check that routes unimplemented
  constraints to `skipped_constraints` reached one `sh:property` hop below the
  shape and no further: `sh:closed`, a node-level `sh:not`, `sh:nodeKind`,
  `sh:and`, `sh:or`, `sh:xone`, `sh:in` and `sh:node` never bound the
  predicate it inspects. A second complement now covers the shape node, with a
  whitelist of the predicates the validator reads there (the target forms,
  `sh:property`, `sh:sparql`) plus the annotation predicates, which are never
  constraints, so any other `sh:` predicate on a shape the `sh:targetClass`
  discovery query returns lands in `skipped_constraints` and the verdict becomes
  null. A shape whose only target is `sh:targetNode`, `sh:targetSubjectsOf` or
  `sh:targetObjectsOf` is not returned by that query, so its node-level
  constraints are still dropped without a record. The shape is bound as a query variable and matched
  to the discovered shape, not spliced into the query text: a shape written
  `[] a sh:NodeShape` is a blank node, and a blank-node label inside a SPARQL
  query is a wildcard, not a name. The complement runs once per shape rather
  than once per target class, so a node constraint is recorded once.
  `sh:deactivated` is among them on purpose: a deactivated shape is still
  evaluated here, so the predicate is not honoured and must not read as if it
  were. The complement is restricted to the `sh:` namespace, because an
  implicit class target carries its own class axioms on the same subject and
  those are not constraints. A test now asserts the null verdict is reachable
  from the node shape, from a property shape and from a target, each naming
  its construct, so the next construct added has somewhere obvious to fail.
  Two predicates are exempt at a false value and only at a false value:
  `sh:closed false` is the SHACL default and restricts nothing, and
  `sh:deactivated false` asks for the evaluation this validator performs, so
  both are honoured in full and neither may suppress the verdict. A null on a
  run where nothing went unevaluated is a false undetermined, and it costs
  what the false clean costs, since a null that fires on a complete run
  teaches the reader to ignore null. The value is read by value rather than by
  lexical form, and a control whose value is not a boolean at all stays
  skipped, because a value this validator cannot read is not one it can
  honour (#108).
- **`onto_shacl_check` reported a class or property declared inside a named
  graph as missing.** The three existence lookups behind `missing_target_class`,
  `missing_class_constraint` and `missing_path` ran a bare triple pattern, whose
  default dataset is the default graph only, so an ontology loaded from TriG or
  N-Quads, where every declaration sits in a `GRAPH` block, produced one issue
  per referenced term while the same data in Turtle produced none. A declaration
  is a declaration wherever it lives: the lookups now read the union of the
  default graph and every named graph, unconditionally, with no scope argument
  and no new response key. A class declared in no graph at all is still flagged
  (#108).
- **A daemon started with `[http] token` in config rejected every command it was
  meant to serve.** `serve-http` falls back to the config token and then enforces
  bearer auth, but `daemon start` recorded `token: null` in `daemon.json`
  whenever no `--token` flag or env var was given. Every proxied command then
  sent no `Authorization` header to a daemon demanding one, got 401, and the
  client treated that as fatal, so a single `daemon start` turned the whole CLI
  into an error until `daemon stop`. The token is now resolved the way the child
  will resolve it, from a config path both sides are given explicitly, and a
  daemon that still rejects the client is announced on stderr and fallen back
  from rather than being fatal.
- **`--data-dir` was ignored by the server arms, so a daemon could serve a
  different store than the one its caller was using.** Both `serve` and
  `serve-http` derived their data directory from `[general] data_dir` in config
  and dropped the flag, so `--data-dir /custom daemon start` wrote `daemon.json`
  into `/custom` while the daemon it started served `~/.open-ontologies`. Proxied
  and local commands then saw different data with nothing to indicate it, and
  only when the two paths differed, which is why it survived casual use. The flag
  now takes precedence over config, matching how host, port and token already
  resolved.
- **`push` could not run at all while a daemon was up.** It was serialized for
  proxying but had no arm in `BatchRunner::execute`, so it fell through to
  `unknown batch command` and exited 1 — the only proxy-able command with no
  handler. Running it locally instead would have been worse than the error, since
  the store holding the triples worth pushing is the daemon's. A test now asserts
  that every command the CLI proxies is one the batch runner answers to, because
  the two sides are matched by string across an HTTP boundary and nothing else
  checked that they agreed.
- **Relative paths resolved against the daemon's working directory rather than
  the caller's.** The daemon inherits wherever `daemon start` ran and never
  learns where its caller is, so `cd /data && open-ontologies load ./x.ttl`
  either failed or loaded a different file, and `save ./out.ttl` wrote somewhere
  the caller was not looking. Path arguments are made absolute before they are
  sent.
- **A multi-line or awkwardly quoted argument was destroyed in transit to the
  daemon.** Commands were proxied as a command line that the daemon
  re-tokenized, and `parse_lines` splits on newlines before it looks at quotes,
  so a multi-line SPARQL query — the normal kind — arrived torn across lines and
  failed as an unterminated quote while the identical command succeeded locally.
  The double-quote fallback in the quoting helper also failed to escape
  backslashes, mangling any argument carrying both quote styles. Commands are now
  proxied in the structured form, one argument per array element, where neither
  is possible.
- **A successful `daemon start` reported the daemon it had just started as
  dead.** The human renderer guessed which command produced a payload by
  sniffing its keys, and `{ok, pid, url}` matched a branch written for
  `daemon status` — a branch that defaults liveness to false. That branch now
  requires an explicit `alive`, and on the proxy path the renderer dispatches on
  the command name the batch envelope already carries instead of guessing.
- **`marketplace` answered with a different catalogue depending on whether a
  daemon was running.** The command has two implementations behind it, the local
  one and the batch one that serves it when a daemon is up, and they had drifted:
  the batch copy consulted only the curated catalogue and never loaded community
  packs, so `marketplace list` lost the community tier and `marketplace install`
  refused a community id, with nothing to indicate why. Both now go through
  `marketplace::cli_list` and `marketplace::cli_resolve`. The MCP tool keeps its
  own richer shape, which reports urls, maintainers and shadowing warnings, and
  is documented as a separate surface rather than a third copy of this one.
- **`/api/batch` opened the state database on every request.** The route built a
  fresh `StateDb` per call, on the exact hot path the daemon exists to
  accelerate, while the adjacent `/lineage` route already cloned the handle
  opened at startup. It now clones the same one.
- **`temporal:recordedUntil` closes the transaction interval, so `as_of`
  answers what was believed then.** The recorded axis only ever narrowed
  forward: with no upper bound, `as_of = now` returned the union of every
  version ever recorded rather than the current belief, and after the first
  correction a snapshot showed an assertion beside the one that replaced it.
  `validities()` now reads the predicate as a fourth UNION branch and
  `recorded_by` is two-sided, half-open like `[validFrom, validTo)`.

  Exclusions are reported on the side they fall: a graph recorded after the
  audit instant still says `not yet recorded then`, one whose recorded interval
  has closed says `no longer recorded then`. Those are opposite facts and a
  single reason string flattened them.

  Additive. A store that does not write `recordedUntil` is unchanged, including
  its cap arithmetic — the validity scan counts ROWS, so only a graph that
  actually carries the fourth predicate costs a fourth row. For stores that do,
  the 20,000-row cap covers roughly 5,000 fully described graphs where it
  covered roughly 6,700 with three predicates; there is a test that proves the
  cost rather than asserting it in a comment.
- **`onto_temporal_conflicts` stops calling every non-overlapping pair a
  correction.** The check is `!overlaps`, which proves the two periods share no
  instant and nothing more. It does not establish that one assertion replaced
  the other -- the data carries no link that would -- and the same bucket also
  holds pairs separated by a GAP, which is missing coverage rather than
  history. The results now come back under `non_overlapping` /
  `non_overlapping_count`, and the `note` says what was checked instead of
  claiming adjacency the code never tested -- including the comparison that
  backs it. When this landed, bounds were still compared as text, so two
  periods written with different timezone offsets could share an hour and
  still land in `non_overlapping`; a conformance test pinned that so the
  parsed-time work would turn it into a contradiction as a diff rather than a
  new assertion. Bounds are now read as instants (see Changed below), offsets
  are honoured, that test has flipped on the lines that held the old answer,
  and the note says the comparison is on instants.

  `superseded` / `superseded_count` are still emitted, unconditionally and
  behind no flag, carrying exactly the same rows until 2.0. Deprecated, not
  renamed: when lineage-backed supersession arrives it takes a new key, so no
  key ever names a different set on either side of a major version.
- **A period that holds at no instant no longer overlaps anything** (#118).
  `Period::overlaps` answered true for `[t, t)` against any period containing
  `t`, and unconditionally against an open one, while `valid_at` was false at
  every instant for it, so `onto_temporal_conflicts` filed such a graph as a
  live contradiction where `onto_temporal_snapshot` excluded it everywhere; an
  inverted `[t2, t1)` with `t2 > t1` was filed as `non_overlapping`, a graph
  that holds nowhere presented beside a live one. The case that made it worth
  fixing is the one parsing created: `validFrom "2024"^^xsd:gYear` beside
  `validTo "2024-01-01"^^xsd:date` is two careful assertions from two systems
  writing at different precision, invisible on inspection, and it resolved as
  sound. The classification now happens once, where the bounds are read:
  `Bounds::resolve` yields a third `GraphValidity` beside sound and
  unreadable, the snapshot answers from the variant, `overlaps` from the flag
  the period carries, `valid_at` is never asked about such a period, and the
  two tools agree by construction. With no `valid_at` such a graph is in scope
  like any other, because no instant was asked about and narrowing an
  atemporal query silently is worse than answering it, so `onto_temporal_query`
  with no `valid_at` still reads it; at any instant asked about it is excluded.
  Validity is checked before the recorded side: with a `valid_at` given,
  "holds at no instant" beats "not yet recorded then" whatever `as_of` is
  passed, since only the first is a fact about the data rather than about the
  query; with none given, the recorded reason is the only one that can apply.

  Not `invalid`: both bounds parsed, and every reason in that array says a
  bound could not be read. The graph is EXCLUDED at every instant asked about,
  with a reason that says it holds at no instant and names which of the two it
  is, since validFrom equalling validTo is sometimes intended and validTo
  preceding validFrom almost never is. In
  `conflicts` the pair lands in `non_overlapping`, a true statement that since
  the rename above claims no correction, and the `note` says the bucket can
  hold such a period. The recorded axis is not classified this way here:
  `recordedUntil` before `recordedAt` is out-of-order recording (#109) and
  lands separately.

- **`open-ontologies-lite` no longer installs an MCP server with the library**
  (released as 0.5.0). `mcp` was a core dependency of a package that imports it
  in exactly one module, `server.py`, so every consumer of the library API
  installed a server they had not asked for.

  That was not only weight. `mcp` pulls `starlette`, and forcing that upgrade
  makes a resolver re-solve the whole environment. Measured against a semantica
  0.6.6 checkout: `pip install open-ontologies-lite==0.4.0` **uninstalled
  fastapi**, and every import of that project's web layer then failed with
  `ModuleNotFoundError`. Three of its security-regression tests went from
  passing to erroring on that alone.

  To be precise about the cause, because the first version of this note was not:
  a current fastapi does accept the starlette that `mcp` wants, verified as
  fastapi 0.141.1 beside starlette 1.6.0 in a clean environment. The breakage is
  what the upgrade does to an environment that already holds a pinned or older
  fastapi, which is what a real project has. Either way the fix is the same, and
  a package whose job is verifying someone else's graph has no business
  re-solving their web layer to do it.

  `mcp` moves behind a `server` extra, which the console script and
  `python -m open_ontologies_lite` need and the library API does not.
  `server.py` names the extra when it is missing rather than failing on a bare
  import line. A test runs the library API in a fresh interpreter with `mcp`
  forced unavailable. 0.5.0 rather than 0.4.1 because the install line changes
  for anyone who relied on the bare install giving them the server, even though
  no API moved.

- **JSON-LD is read and written like any other serialisation.** `oxrdfio` has
  supported it all along, but the engine's format handling did not: `parse_format`
  had no JSON-LD arm, and `detect_format` fell back to Turtle for any extension it
  did not recognise, so a `.jsonld` document was handed to the Turtle parser and
  died on `{ is not a valid predicate` — an error that names the wrong problem and
  sends you looking at a file that was never broken. `.jsonld` and `.json` now map
  to JSON-LD, `parse_format` accepts `jsonld`, `json-ld` and `json` (`json-ld` is
  the W3C media-type spelling and what most other tooling takes, so rejecting it
  turned a correct format name into an error), and the body sniffer recognises a
  JSON-LD document published under a misleading extension. The sniff requires an
  opening `{` or `[` *and* a `"@context"`, `"@id"` or `"@graph"` keyword: a bare
  brace proves nothing, since TriG opens its default graph block with `{` and
  Turtle admits `[` as a blank-node subject. `tests/graph_jsonld_test.rs`.
  The Python package had the mirror defect, accepting `jsonld` while rejecting
  `json-ld`; both spellings and `json` now resolve.

- **The compile cache no longer flattens named graphs** (issue #112). It was
  written as N-Triples, a format that cannot carry a graph name, so the cached
  artefact was not equivalent to the source it stood for: a dataset went in and
  a flattened graph came out. The first load parsed the source and answered
  correctly; every load after it read the cache back and returned a store with
  no named graphs at all. Measured on an unchanged TriG file, twice through
  `onto_load`: `origin: "source"` gave two named graphs, `origin: "cache"` gave
  none, and `onto_temporal_snapshot` reported `{"ok": true, "in_scope": []}` —
  a clean, confident, empty answer.

  The freshness key `(source_path, mtime, size, sha256)` was never at fault and
  is unchanged; the cache was correctly judged fresh, and what it held was
  wrong. A second path needed no second load at all: an idle-evicted ontology
  reloads through `ensure_loaded`, from that same flattened file, so a
  long-running `serve-http --idle-ttl-secs` lost its named graphs by being
  idle.

  Cache files are now N-Quads (`.nq`) — line-based and just as fast to parse,
  which was the reason N-Triples was chosen, but able to name a graph. The
  extension doubles as the format marker: an entry pointing at a `.nt` file was
  written before this fix, holds a flattened dataset, and is recompiled instead
  of read. That costs one re-parse per ontology, once, and heals warm caches
  rather than leaving them quietly wrong. Anything whose meaning lives in the
  graph name is affected — the bi-temporal tools above all, which read
  `GRAPH ?g` and saw an empty store. Three tests in `tests/registry_test.rs`,
  each loading TWICE on purpose: a test that loads once passes on the broken
  code, which is why this went unnoticed.

- **Named graphs are preserved when exporting to TriG and N-Quads.**
  `GraphStore::serialize` rendered every format with `serialize_triple`, which
  flattens a quad from a named graph into the default graph. Import and the
  persistent store keep graph names, so the loss was export-only — but it meant
  a TriG save/reload round trip dropped the named-graph structure that
  bi-temporal assertions live in (issue #95): every `validFrom`/`validTo`
  binding on `onto_save`/`onto_convert` output was silently gone. The dataset
  formats now serialize quads; the triple formats (Turtle, N-Triples, RDF/XML)
  keep flattening, which is the only thing they can represent. TriG and N-Quads
  round-trip tests in `tests/graph_named_graph_roundtrip_test.rs`.

- **The bi-temporal tools say when a scan was cut short.** Four queries behind
  `onto_temporal_snapshot`, `onto_temporal_query` and `onto_temporal_conflicts`
  are capped — 20,000 validity rows, 20,000 named graphs, 10,000 result rows,
  5,000 disjointness pairs — and a store that reached one got a confident
  answer with nothing to say it was partial (issue #95). Every response now
  carries `complete`, and a cut run also carries `truncated`: one
  `{scan, limit, consequence}` entry per cap that bit.

  Truncating a result list gives you fewer rows. Truncating the validity scan
  gives you a WRONG answer, so those responses also carry a `warning`. A graph
  whose validity rows fell past the cap reads as having no validity at all, and
  an undescribed graph is timeless and always in scope — the opposite of the
  truth for a graph whose period had ended. In `onto_temporal_conflicts` the
  same gap is a false positive rather than a gap: a timeless period overlaps
  everything, so a superseded correction is republished as a live
  contradiction, which is the one thing that tool exists to prevent.
  `onto_temporal_query` inherits the verdict from the scope it ran over,
  including on the empty-scope path, where "no graphs in scope" may mean
  nothing among the graphs that were read.

  Detection is proof rather than inference: each scan is sent with `LIMIT n+1`
  and the extra row, if it arrives, is evidence that more exist. It is dropped
  before the response is built, so a store holding exactly the cap is reported
  as complete, and every untruncated response keeps its 1.2.0 values. 10 tests
  in `src/temporal.rs`, including one pinning an exactly-full scan as NOT
  truncated and one showing a correction turn into a false contradiction when
  the validity scan is cut.

### Changed
- **Temporal bounds are read as instants on the UTC timeline, not compared as
  text** (issue #95). `onto_temporal_snapshot`,
  `onto_temporal_query` and `onto_temporal_conflicts` accept `xsd:date`,
  `xsd:dateTime`, `xsd:gYearMonth` and `xsd:gYear`; a less precise bound names
  the FIRST instant of the period it names, so `"2026-05-01"^^xsd:date` as a
  `validTo` excludes the whole of 1 May and `"2026"^^xsd:gYear` as a
  `validFrom` starts at midnight on 1 January. A value with no timezone offset
  is UTC: XSD leaves such a value only partially ordered against one that
  carries an offset, and "indeterminate" is not an answer a register query can
  return. All four axes are read this way, `recordedUntil` included: a closing
  bound written with an offset or at month precision closes the recorded
  interval where its instant falls, not where its text sorts, and one that
  matches no grammar makes the graph invalid by the same rule as the other
  three. Every response now carries `semantics_version` (`temporal/2`), since
  the same store answers differently under the two readings and an answer that
  does not say which produced it cannot be replayed or hashed.

  A fractional second is refused only when a digit past the ninth is NONZERO.
  A zero tail is not extra precision: `.1234567890` is 123,456,789 nanoseconds
  exactly and names the instant `.123456789` names, so refusing it made two
  spellings of one instant answer differently, the thing this change resolves
  everywhere else. Fixed-width formatters pad to a fixed digit count, so the
  tail arrives from machines rather than from typos, and it reaches both the
  store bounds and the `valid_at` / `as_of` arguments. Bounds typed
  `^^xsd:dateTime` were shielded by the store's own canonicalisation; bare and
  `xsd:string` bounds (the form this module documents as supported, and the
  form the conformance corpus is written in) were not.

  **Same-precision data with four-digit years, no offsets and no sub-nanosecond
  fractions answers exactly as it did.** That is the constraint this was built
  against, and the divergence is narrower than it sounds: for a coarse value
  and a fine one where the coarse is a lexical prefix of the fine, text said
  "earlier" and instants say "equal", so mixed precision moves ONLY at the
  boundary instant. The inputs whose answers move:

  - **Mixed precision at a boundary.** A date-typed `validTo` against a
    `dateTime` instant at midnight now excludes its own day instead of
    admitting it. Same on the recorded axis: an `as_of` at date precision
    against a `recordedAt` of `T00:00:00Z` on the same day now sees the record,
    which is the inclusive cutoff the tool documents and text comparison
    quietly did not deliver.
  - **Bounds carrying an offset.** `"2026-05-01T00:00:00+02:00"` is
    `2026-04-30T22:00:00Z` and is now compared there, rather than sorting after
    every `2026-04-…` string.
  - **Years that are not four digits.** `"20241-01-01"` and `"-0044-03-15"` now
    order by year rather than by first character, so a graph bounded by one is
    in scope inside its own interval instead of nowhere.
  - **Bounds that match none of the four grammars** (a foreign datatype, a
    language tag, `"01/05/2026"`, `"2024-1-1"`, a calendar-impossible
    `"2024-02-30"`, a fraction finer than a nanosecond) make the graph
    INVALID. It is reported in a new `invalid` array with a per-graph reason,
    excluded from `in_scope`, and above all NOT timeless: "we hold no
    valid-time claim about this" and "the claim is garbage" are different
    answers. Previously such a bound was compared as raw text, so
    `"01/05/2026"` sorted before every ISO value in the store and its graph
    read as valid since the beginning of time.
  - **Two different instants on one axis.** Previously the last row of the
    validity query's UNION won and the other value vanished, on an order the
    query never contracted. The graph is now invalid and both values are
    named: choosing one, or the min, or the max, would publish an interval
    nobody asserted. Two SPELLINGS of one instant (a bare `"2024-01-01"` beside
    `"2024-01-01"^^xsd:date`, which is what a half-finished migration leaves)
    still resolve to that one instant: they invent nothing. So do a coarse
    bound and a fine one naming the same instant, `"2024"^^xsd:gYear` beside
    `"2024-01-01"^^xsd:date`, because agreement is judged on the instants and
    not on the strings; the row shows the lexically first form.
  - **`valid_at` / `as_of` that cannot be read** are now refused rather than
    ignored. Silently dropping one answered a question nobody asked, with the
    whole store in scope and nothing saying why.
  - **`onto_temporal_conflicts`** gains `undecided` and `undecided_count` for
    pairs where a graph's temporal metadata could not be read on at least one
    axis, so the graph is invalid and the pair is classified neither way. An
    unreadable period is not an open one; treating it as timeless would make it
    overlap everything and publish a correction as a live contradiction, which
    is the failure that tool exists to prevent. `non_overlapping` and the
    deprecated `superseded` alias are unchanged, and the `note` now says the
    disjointness check runs on instants, so an offset is honoured.

  A note on `xsd:string`: RDF 1.1 makes a simple literal and an
  `xsd:string`-typed literal with the same lexical form the SAME term
  (`datatype()` answers `xsd:string` for both), so a bound cannot be rejected
  for carrying that datatype: the store holds no such fact to report. Untyped
  bounds are read by shape against the four grammars, which rejects
  `"01/05/2026"` either way while leaving every store written with plain
  literals answering as before. A value wearing one of the four datatypes but
  matching another of them (the shape this crate's own module doc shipped for
  `recordedAt`) is read as what it is. 8 grammar tests in `src/temporal.rs`, and
  the conformance corpus in `tests/temporal_conformance_test.rs` goes from 24
  tests to 34: the four cases pinned for this change, and the offset pair the
  `non_overlapping` fix pinned, flip on the lines that held the old answer, and
  a third section covers what parsing adds.

### Added
- **`onto_defects`, and a `defects` CLI subcommand: the ontology is checked
  against itself before any data is judged by it.** A self-contradicting
  ontology makes every fact-level conclusion suspect, and a reasoner amplifies
  whatever the declarations say. A different question from `onto_dl_check`:
  satisfiability asks whether a model exists, these checks ask whether a pair of
  declarations will manufacture contradictions once instances arrive, so a
  property declared both transitive and functional is satisfiable and is still
  reported. Eight kinds, decided from the TBox alone with no data:
  `transitive_and_functional`, `symmetric_and_asymmetric`, `subclass_cycle`,
  `sub_property_cycle`, `disjoint_with_ancestor`, `inherited_disjoint`,
  `self_inverse`, `inverse_not_mutual`. Findings carry a severity, because a
  sweep over the 153 readable ontologies in this repository returned 27 findings
  of which 25 were the mildest kind, and reporting `inverse_not_mutual`, where
  the entailment holds either way, beside a class that can have no instances
  buries the finding that matters. Each kind is listed at most 50 times with the
  true total under `truncated`. The subcommand exits non-zero on unparseable
  input and returns JSON on a missing file.
- **More SHACL constraint components, and all four target forms.** `sh:in`,
  `sh:nodeKind`, `sh:not`, the length bounds, the string and pair constraints
  and `sh:qualifiedValueShape` are evaluated rather than skipped, and focus
  nodes are selected from `sh:targetClass` including the implicit class target,
  `sh:targetNode`, `sh:targetSubjectsOf` and `sh:targetObjectsOf`. Shapes across
  the estate leaned on components the engine could only skip, so real shapes
  graphs got no verdict at all.
- **`tools/shacl_differential.py`, a differential oracle against pyshacl.** A
  validator is trusted on evidence, not on its own test suite. Both engines run
  over the same (data, shapes) pairs and disagreement is ranked by severity: a
  false clean, where we say conforms and pyshacl does not, is the one failure
  mode the validator must not have; a false alarm makes the gate untrustworthy
  in the other direction; an undetermined verdict is honest and is the work
  list. Where both give a verdict the violation sets are compared as
  (focus_node, path) pairs, because agreeing on the verdict is not the same as
  agreeing on why.
- **`docs/UPSTREAM_ISSUES.md`**, recording reproducible defects found in
  dependencies, staged for a human to file rather than filed.
- **`temporal:supersedes` and `temporal:retracts`: lineage that is asserted,
  never inferred** (#109). Three situations looked identical in the data: a
  correction (one authority replacing its own assertion), a disagreement (two
  sources) and a retraction (withdrawn, nothing put in its place).
  `onto_temporal_conflicts` filed a correction that shares its predecessor's
  valid period as a contradiction, and with no explicit `recordedUntil` the
  predecessor stayed believed for ever. Both predicates are written on the
  NEWER graph and name the graph it replaces or withdraws. `recordedUntil`
  alone governs scope and an explicit bound is authoritative; where a graph
  carries none, its closing bound is derived from the inbound link as the
  successor's `recordedAt`, the earliest where there are several, since belief
  ended at the first replacement and a later one does not revive it. Where
  both are present and disagree the explicit value governs and the
  disagreement is reported, not reconciled. Nothing is written: the derivation
  is a join made when the validity map is read, inside `validities()`, so the
  snapshot, the query and the conflict check share it by construction.

  `onto_temporal_snapshot` and `onto_temporal_query` gain two keys, present
  only when non-empty like `invalid`. `retracted` holds rows shaped like
  `excluded`, with `reason: "retracted"`, `retracted_by` and `retracted_at`,
  for graphs a `retracts` link recorded by `as_of` has withdrawn; a retracted
  graph leaves `in_scope`, its triples are not read, and retraction is checked
  before the bounds, so for a readable graph it beats every other reason,
  a derived closing bound included; an unreadable graph stays in `invalid`,
  whatever links name it. `lineage` holds one `{graph, reason, ...}` row per
  thing the links could not settle: an explicit bound that disagrees with its
  successor, a transaction interval that closes before it opens (a successor
  recorded before its predecessor, reported as inverted and believed at no
  instant, never clamped), a successor with no `recordedAt`, more than one
  successor (reported whether the close was derived or asserted, in one row
  shape: `closed_by` names the successor where the bound was derived, and
  `recorded_until` the explicit bound where it was asserted, since no
  successor closed a graph that closed itself), a retractor with no
  `recordedAt` (which withdraws at every `as_of` given: a withdrawal at an
  unknown time is still a withdrawal), a cycle, a link naming the graph
  itself, an undescribed or unreadable graph, or a term that is not an IRI,
  and a link asserted by a graph whose own description could not be read,
  which closes and withdraws nothing and says so rather than vanishing with
  its asserter. A link the pass rejects is pruned from the map it hands on,
  so every consumer walks effective links only: a `supersedes` naming an
  undescribed graph puts no pair in `corrections`, and the disjoint pair it
  fails to link is the contradiction it is, the undescribed graph being
  timeless. An excluded row whose closing bound was derived carries
  `superseded_by`. With no `as_of` a derived bound is read as an asserted one
  is: no instant was asked about on the recorded axis, so the graph is in
  scope. With no `as_of` the recorded axis is not consulted for retraction
  either: a retracted graph takes the ordinary path, in scope unless its
  valid-time bounds exclude it, exactly like a graph closed by a
  `recordedUntil`, explicit or derived. One rule for every recorded-time
  fact. The alternative, an absent `as_of` read as "now" for the whole
  recorded axis, is a one-line reversal that would then have to change
  explicit `recordedUntil` too. `onto_temporal_conflicts` gains `corrections`
  / `corrections_count`, present only when non-empty like `undecided`: pairs
  where one graph supersedes the other, directly or through a chain, checked
  before the overlap test, so such a pair is never a contradiction whatever
  its periods, and the `note` says so. Retracted graphs are not treated
  specially there. `temporal:authority` is description, not a key, and is
  left for a follow-up.

  Cap arithmetic: the validity scan counts rows over a six-way UNION now. A
  store that writes neither predicate is unchanged. A graph carrying the four
  bounds and one link costs five rows, both links six, so the 20,000-row cap
  covers roughly 4,000 such graphs, or roughly 3,300 with both, against
  roughly 5,000 fully bounded ones; a test proves the fifth row. The
  `validities` truncation texts, on the snapshot, the query and the conflict
  check, name the failure the shared cap adds: a `supersedes` or `retracts`
  row cut while its asserter's bounds survived was never seen, so the graph
  it named stays open or in scope although it is described, and a pair the
  link would have made a correction is compared on its periods.
  `semantics_version` stays `temporal/2`: the lineage predicates ship in the
  same release as the parsed bounds, and a store without them answers as it
  did.
- **CLI: Daemon mode — persistent in-memory store across processes.** New `daemon start / stop / status` subcommand launches `serve-http` as a detached background process and writes its PID + URL to `~/.open-ontologies/daemon.json`. All 24 CLI commands that touch the `Arc<GraphStore>` (load, save, clear, stats, query, lint, reason, shacl, enforce, plan, apply, version, history, rollback, pull, push, ingest, drift, lock, monitor, monitor-clear, marketplace, and `batch`) automatically detect a live daemon and route their request to it via the new `/api/batch` HTTP endpoint — no flags, no code changes per-command. Use `--no-connect` to force local execution. Daemon liveness is checked with a bare `kill(pid, 0)` (Unix) / `tasklist` (Windows), rather than forking `/bin/kill` on the path the daemon exists to make fast; stale `daemon.json` files are removed automatically on the next command. New modules `src/daemon.rs` (PID file management + process control) and `src/connect.rs` (HTTP proxy client), and `libc` as a dependency for the liveness check.

  Commands are proxied in the structured form of `/api/batch` — `{"command": name, "args": [..]}`, one argument per array element — rather than as a command line the daemon re-tokenizes. The lossy round trip was the source of most of what is fixed below: an argument cannot be torn on a newline, mangled by a quoting rule, or resolved against the wrong directory once it is an array element that reaches the daemon exactly as clap parsed it. Path arguments are made absolute before they are sent, and an invocation carrying a flag the batch handler has no arm for is run locally rather than proxied without it. `daemon start` waits for the port to accept a connection instead of sleeping a fixed 600ms, so it neither burns the wait when the bind is fast nor reports success for a child that never bound.
- **CLI: `marketplace` command works via daemon.** `marketplace list [--domain <d>]` and `marketplace install --id <id>` are now proxy-able through the daemon's `/api/batch` endpoint. Installing an ontology from the marketplace with a daemon running loads it into the daemon's persistent store so subsequent `stats`, `query`, and `reason` calls in any other process see the installed triples. Implemented via a new `exec_marketplace` async handler in `BatchRunner`.
- **CLI: Human-readable output behind `--human`.** Passing `--human` renders results as text rather than JSON (e.g. `stats` prints a plain key/value block; `load` prints "Loaded N triples from path"; errors print "Error: message"). JSON remains what every command prints when no format is asked for, so existing scripts and any consumer reading the CLI's stdout are unaffected; `--json` is accepted as an explicit statement of that default, and `--pretty` still gives indented JSON. The branch originally made text the default and JSON opt-in, which `tests/cli_load_ephemeral_test.rs` catches: it runs `load` with no flags and parses stdout, so the flip would have broken every unflagged caller silently, a prose response being detectable as wrong only at the consumer. A `OnceLock<bool>` global (`JSON_MODE`) is resolved once at startup and read through `json_mode()`, which defaults to JSON on any path that runs before startup has set it; `output_json`, `output_result` and both daemon-proxy call sites consult it, so local and proxied commands cannot disagree about the format. Daemon proxy output now matches local output exactly: the `seq`/`command` batch envelope is stripped and only the `result` value is rendered. Human-readable rendering lives in the new `src/output.rs` module (`render_human`), which handles stats tables, SPARQL result tables, marketplace lists, load/save/install confirmation lines, lint/enforce issue lists, version history, SPARQL bindings, and a pretty-JSON fallback for unknown shapes.
- **Studio: Multilingual label filter in Tree view.** `TreeView` gains a language chip bar in its header, listing every BCP-47 tag present in the loaded ontology's `rdfs:label` values and shown only when more than one exists. Labels are loaded with full language-tag preservation (two-pass: collect all variants into a `labelMapRef`, then `pickLabel` to build nodes). Switching language relabels the existing React tree state in-place (`relabelTree` walk) — no SPARQL re-query. `nodeMapRef` is also updated so breadcrumbs and connection chips reflect the selected locale. Fallback chain: preferred language → `en` → untagged literal → first available → URI local name.
- **Studio: Language badges and filter in Property Inspector.** `PropertyInspector` now parses language tags from both engine-native (`"value"@lang`) and standard SPARQL JSON (`xml:lang`) response formats. Each literal row that carries a language tag displays a small monospace badge (e.g. `en`, `cs`) to the right of the value. A language chip bar above the property list (shown only when ≥1 language tag is detected) lets users filter rows to a single locale; URI values are always shown regardless of the filter. `saveEdit` and `deleteProp` include the original language tag in the SPARQL `DELETE`/`INSERT` pattern so editing one locale does not affect sibling translations. The **+ Add** form gains an optional language tag input with quick-pick chips for languages already present on the node.
- **Optional eviction of float32 text vectors from memory**
  (`VecStore::with_text_vectors_evicted`, `turbovec` feature). Without it the
  TurboQuant backend's compression is a smaller SQLite blob rather than less
  RAM, because the 4 bit codes and the float32 vectors they were made from are
  both resident. In eviction mode the float32 lives only in the `embeddings`
  table: upserts write through to the row before touching memory, removals
  delete it, and reads load on demand. Three new accessors carry every path
  that used to reach into the entry map directly: `fetch_text_vecs` pulls just
  the shortlist for the exact re-score (the hot path, one query rather than one
  round trip per candidate), `all_text_vecs` streams the whole set IRI-sorted
  for the paths that genuinely need every vector, and the public
  `load_text_vec` returns one owned vector in either mode. New
  `resident_text_vector_bytes()` reports what is still held.

  `entries_fingerprint` is now public and reads through `all_text_vecs`, so an
  evicted store and a resident one over the same database hash the same stream
  and can share persisted index caches; a test asserts that equality.
  `get_text_vec` still returns a borrowed slice and therefore returns `None`
  under eviction, which is why `align.rs` and `onto_compare` were moved to
  `load_text_vec`: left alone they would have silently scored every pair at
  0.0. Eviction is only coherent with the TurboQuant backend, since an
  `instant-distance` graph holds its own float32 copy of every point. 8 tests
  in `tests/vecstore_eviction_test.rs`, each asserting an evicted store returns
  exactly what a resident one built from identical data returns, plus an
  `#[ignore]`d measurement of what the mode costs per query.

  Measured at 20,000 vectors x 384 dims on an M3 Max: 30.7 MB of resident
  float32 goes to zero, `search_cosine_turbo` costs about 75 us more per query
  (312 us to 387 us) for the shortlist fetch, and the exact `search_cosine`
  scan costs 2.4x more (16.4 ms to 39.4 ms) because it reads every row. Evict
  when the workload queries through the turbo path; do not evict when it leans
  on the exact scan.

### Fixed
- **Studio: Tree connector lines — L vs T shape for last children.** The ancestor-continuation-line loop ran `for lvl = 0; lvl < indent`, but `lvl = indent-1` is the same pixel column as the node's own connector (`(indent-1) × INDENT_W + 16`). When the direct parent was not the last child in its group, this drew a full-height vertical at that column, overriding the correct L-shape with a T even for nodes where `isLastChild = true`. Fixed by stopping the ancestor loop at `lvl < indent - 1`; the own connector exclusively owns its column and correctly renders L or T based on `isLastChild`.
- **`search_cosine` and `search_product` no longer clone the entire corpus per
  query.** Routing them through the new whole-set accessor initially copied
  every float32 vector on every call, which cost 20 ms per query at 20,000 x
  384 and made a resident store measurably slower than an evicted one. The
  accessor now yields `Cow` and borrows when the vectors are resident: the
  exact scan went from 36.6 ms to 16.4 ms. Caught by the eviction measurement,
  not by the tests, which only assert results.
- **TurboQuant cosine index backend** (new optional `turbovec` feature, off by
  default, implies `embeddings`). A second index backend for the text half of
  the vector store, built on Google Research's TurboQuant quantiser
  (arXiv:2504.19874) via the `turbovec` crate, alongside the existing
  `instant-distance` HNSW graph. New `src/turbo_index.rs` with
  `TurboCosineIndex` (`build`, `upsert`, `remove`, `search`, `search_within`,
  `to_bytes`, `from_bytes`), and three new `VecStore` entry points
  (`search_cosine_turbo`, `persist_turbo_index`, `load_turbo_index`) plus the
  `turbo_index_len` accessor.

  The motivation is mutation cost, not compression. An `instant-distance`
  graph is immutable, so every `VecStore::upsert` sets `cosine_index = None`
  and the next search pays a full rebuild; an ontology whose embeddings arrive
  incrementally pays that rebuild once per class. TurboQuant has no training
  phase and no graph, so an insert is an append and a removal is O(1), and
  `upsert`/`remove` now maintain the live index rather than dropping it.

  The quantised index is a candidate generator, never the answer.
  `search_cosine_turbo` pulls a shortlist four times wider than the request
  (floor of `top_k + 32`), re-scores every candidate against the float32
  vector the store already holds, and returns that, so no approximate
  similarity number reaches a caller and the result is identical to the exact
  brute-force scan whenever the shortlist covers the true top-k. That identity
  is asserted directly against `search_cosine` in the tests rather than
  assumed.

  Scope limits, both deliberate. (1) `PoincareIndex` is untouched and stays on
  `instant-distance`: TurboQuant scores inner products, and hyperbolic
  distance is not an inner product on the ambient coordinates. (2) The store
  still holds float32 vectors in memory, because the exact re-score and
  `search_cosine` need them, so this change does not yet realise TurboQuant's
  memory win. Evicting float32 to SQLite with load-on-demand for the re-score
  is the follow-on.

  Implementation notes: vectors are zero-padded to the next multiple of 8
  (`turbovec` requires `dim % 8 == 0`; zero padding leaves every inner product
  unchanged). IRIs map to `u64` ids that are never recycled, so a stale
  allowlist entry naming a removed id fails loudly rather than resolving to
  whatever vector took its place; the id counter is serialised with the index
  so a reload cannot restart allocation at 0. A query is validated before it
  reaches the kernel: `turbovec`'s allowlist-free `search` is the panicking
  form, so a non-finite coordinate from a misbehaving embedding provider, or a
  query whose dimensionality disagrees with the index, is reported as no
  results rather than panicking the server or being silently truncated into a
  plausible-looking ranking against the wrong vector. Persistence reuses the existing
  `hnsw_index_cache` table under `kind = 'turbo_cosine'` with no schema
  change, and both load guards are unchanged: `model_fp` rejects an index
  built under a different embedding configuration, `entries_hash` rejects one
  whose entry set has moved on. 17 new tests in `tests/turbovec_index_test.rs`
  covering top-1 agreement with the exact scan, incremental add/replace/remove,
  byte round-trip, id allocation after a reload, allowlist search (including
  unknown and empty allowlists), sub-8 dimensionality padding, non-finite and
  wrong-width query rejection, the VecStore score-identity guarantee, index
  warmth across mutations, SQLite round-trip and stale-cache rejection, plus an
  `#[ignore]`d measurement against HNSW.

  Measured at 10,000 vectors x 768 dims on an M3 Max (`docs/embeddings.md` has
  the tables): build 116 s vs 178 ms, one added embedding 137 s vs 52 us, query
  4.7 ms vs 0.25 ms, serialised index 34.1 MB vs 5.2 MB against 30.7 MB of raw
  float32.

  The recall picture is worth stating carefully, because the first measurement
  overstated it. On that synthetic corpus recall@10 is 91.6% for HNSW and 100%
  for the re-scored TurboQuant shortlist, and the control shows the gap is
  structural rather than a matter of shortlist width: giving HNSW 40 candidates
  instead of 10 leaves it at exactly 91.6%, because the entries it misses are
  ones the graph walk never reaches. But isotropic random vectors are close to
  the worst case for a graph index, and on a real corpus the gap all but
  vanishes. `measure_recall_on_a_real_corpus` embeds 10,000 real ontology
  labels with the shipped local MiniLM model over two contrasting real corpora,
  a topical taxonomy (mean pairwise cosine 0.25) and a set of real-world entity
  names (0.34), against ~0 for the synthetic corpus. HNSW scores 99.9% and
  99.8% there, against 100% for TurboQuant. So recall is not a reason to switch backends; mutation cost and
  index size are.
- **Four extension surfaces** (ECOSYSTEM.md maps them). (1) **Community
  marketplace packs**: `onto_marketplace` now merges an open runtime-fetched
  registry (`community/registry.json`, override with
  `OPEN_ONTOLOGIES_COMMUNITY_REGISTRY`, `community=false` to skip) with the
  curated catalogue — entries are tagged `"source": "curated"|"community"`,
  curated IDs always shadow community IDs, and the shipped registry is
  validated in CI. Seeded with the Manchester/Stanford Pizza teaching
  ontology. (2) **Community skills**: `skills/community/` with a template —
  zero-code markdown workflow recipes. (3) **Companion servers**: the
  five-rule contract (`docs/companion-servers.md`) naming the compose-over-MCP
  pattern OpenCheir already uses (no embedded LLM, no `onto_*` squatting,
  packs/files as interchange, lineage webhook, graceful degradation).
  (4) **WASM plugins** (`--features plugins`): sandboxed community tools via
  the pure-Rust wasmi interpreter — `onto_plugin_list` / `onto_plugin_call`,
  ABI v1 (no host imports, no IO, fuel-metered, fresh instance per call,
  16 MB return cap), graph access only by caller-passed `sparql` whose rows
  are injected as `bindings`. Reference plugin in
  `examples/plugins/label-case-lint`; ABI exercised by WAT-built plugins in
  `tests/plugin_host_test.rs` (including fuel-exhaustion and oversized-return
  guards). Docs: `docs/plugins.md`.
- **fenic support.** [fenic](https://github.com/typedef-ai/fenic) (typedef-ai's
  semantic DataFrame framework) keeps its local catalog in a plain DuckDB file
  with user tables under the `typedef_default` schema. The DuckDB schema
  introspector now scans all user schemas instead of only `main` (excluding
  `information_schema`, `pg_catalog`, `__`-prefixed internals, and fenic's
  `fenic_system` telemetry schema), so `import-schema` / `onto_import_schema`
  work directly against fenic catalogs; cross-schema table-name collisions are
  disambiguated as `<schema>_<table>`. `open-ontologies-lite` gains a
  duck-typed dataframe bridge — `rows_from_dataframe`, `rows_to_turtle`, and
  `OntologyEngine.load_rows` accept fenic, polars, pandas, and pyarrow objects
  with no new dependencies. New end-to-end example
  `python/examples/fenic_pipeline.py` and a "fenic" section in
  `docs/data-pipeline.md`.

## [1.2.0] - 2026-08-15

### Added
- **`onto_pack` / `onto_unpack`.** Portable verified knowledge artifacts: sorted
  N-Triples plus a manifest (name, version, counts, timestamp, tool version,
  sha256) and the lint/enforce results recorded at pack time. What you promote
  between environments is a graph that has already passed its checks, with the
  evidence attached. `onto_unpack` refuses a pack whose checksum does not match.
- **Bi-temporal facts.** `onto_temporal_snapshot`, `onto_temporal_query` and
  `onto_temporal_conflicts` separate two independent clocks: `valid_at` asks what
  was true then, `as_of` asks what was known then. A disjointness violation only
  counts as a conflict when the two assertions claim overlapping validity, so
  superseded history stops being reported as contradiction. Graphs without
  validity metadata are timeless and always in scope, making the vocabulary
  additive to an existing store.
- **`onto_reason_incremental`.** Derives the consequences of newly added triples
  by joining the delta against the existing closure, so the cost tracks what
  changed rather than the size of the store. Schema axioms are refused with an
  explanation, because those change what the whole store entails.
- **Claim support checking.** `onto_support_check`, `onto_support_verdict` and
  `onto_support_report` add the second axis beside conformance: conformance asks
  whether a claim is expressible, support asks whether it is true to its source,
  and a claim can fail either independently.
- **`onto_communities`.** Deterministic modularity clustering that returns a
  skeleton per community (size, top members by degree, internal relations,
  bridges) so corpus-wide questions can be answered from reports instead of
  traversal from an anchor entity.
- **`onto_ossie_import`.** Compiles Apache Ossie (incubating) ontology documents
  to OWL 2 DL plus SHACL, making a vendor semantic model reasonable and
  validatable. The four constructs OWL 2 DL cannot express are reported and
  preserved as annotations rather than silently dropped.
- **SHACL `sh:inversePath` and `sh:severity`.**
- **Unauthenticated `/health` liveness route on `serve-http`.** Registered
  outside the bearer layer on purpose, so a probe does not need credentials
  while `/api` and `/mcp` stay behind them. The body is limited to status and
  version: an unauthenticated endpoint should not describe loaded state.
- **Optional PROV-O provenance emission on ingest.**
- **Embedding fingerprints.** Each vector records the configuration that
  produced it, including the tokenizer and a hash of the whole model file, so a
  changed embedder invalidates rather than silently mixes vector spaces.
- **Build-time modelling buffer, phase 1.**

### Changed
- **Loads are all-or-nothing.** A failed load no longer leaves a partially
  populated store.
- **`enforce` gained a competing-modelling-pattern rule.**

### Fixed
- **`onto_load` did not set the base IRI from the file path**, so relative IRIs
  resolved against the wrong base.
- **`serve-http` and `serve-unix` shutdown.** The cancellation token is now
  cancelled on ctrl-c and SIGTERM, the server keeps listening so a second signal
  can force the exit, and `serve-unix` unlinks its socket.
- **`plan` / `apply`.** Apply works against the ABox and stops fabricating
  bridges; plans are scoped to their owner and Windows paths are tokenised.
- **Alignment claim strength now tracks evidence strength.**

### Fixed
- **SQLite migrations discarded every error and tracked no schema version.**
  `StateDb::open` upgraded old databases with two `let _ = conn.execute_batch(...)`
  calls. Discarding the result swallowed the expected "duplicate column name" on
  an already-upgraded database, but it swallowed a locked file, an I/O error and
  a partially-applied batch with it, and `open` returned `Ok` regardless.

  `PRAGMA user_version` now records the schema version, and each migration
  applies inside a transaction that commits the DDL and the version bump
  together. Columns are checked individually with `PRAGMA table_info` before
  being added, so only the genuine already-exists case is tolerated and every
  other error propagates.

  Per-column checking also heals the state the old code could produce and not
  detect. `execute_batch` stops at its first error, so a database whose first
  `ALTER` committed and whose second did not was left with `webhook_url` and no
  `webhook_headers` — and re-running the pair would fail on the column that was
  already there, permanently. Verified against real rusqlite semantics, not
  assumed: the old idiom leaves the column missing and still returns `Ok`.

  Databases predating the tracker all report `user_version = 0` whether they
  carry the columns or not, which is why the version alone cannot decide what to
  do and the column probe is the thing that establishes truth.

  `tests/state_migration_test.rs` covers this against hand-built binary fixtures
  in `tests/fixtures/state/`: a pre-migration database, and a half-applied one.
  The fixtures are committed rather than generated, because a fixture built by
  the code under test would agree with a broken migration by construction.
  Reported in #75.

### Added
- **Versioned SQL type → XSD datatype contract.** `docs/data-pipeline.md` now
  documents what `SchemaIntrospector::sql_to_xsd` produces for every SQL type it
  recognises, alongside the declarative `datatype` mapping field it is easy to
  confuse it with. The table is marked v1 and any row that changes gets a
  CHANGELOG entry, so a `schema.rs` refactor can no longer alter the shape of
  generated ontologies invisibly. Also records the decisions the table encodes
  (parameters stripped, timezone not represented, `xsd:string` catch-all) and
  what the schema import derives beyond the datatype.
- **CI builds, lints and tests the optional features.** A `features` job adds a
  breadth leg (`cargo check` + `cargo clippy --all-targets` at `--all-features`)
  and a depth leg (`cargo test --features postgres,duckdb,embeddings,sql`), with
  `rust-cache` keyed per feature set. `default = []`, so none of `postgres`,
  `duckdb`, `sql`, `embeddings` or `causal-pywhy` — nor the `sqlx`, `duckdb`,
  `tract-onnx`, `tokenizers` and `instant-distance` trees — was compiled by
  anything in CI before this.

  The first run of the breadth leg found `clippy::large_enum_variant` in
  `src/embed.rs`, a lint that could not have fired before because nothing
  compiled `embeddings`.

  `scripts/check-test-collection.sh` fails the run when a test file whose gate
  is enabled collects zero tests. Eight files under `tests/` had never been
  collected once, 56 tests in total; a file that collects nothing reports
  "test result: ok" and is indistinguishable from a passing one. The enabled
  set is derived from the cargo flags the test step used and expanded through
  `[features]`, so `--features sql` counts as postgres + duckdb; files whose
  gate is off in a given leg are skipped, so partial-feature legs stay green.
- **Build provenance and checksums on release binaries.** The release job now
  emits a Sigstore attestation via `actions/attest-build-provenance`, binding
  each published binary to the workflow run and the commit it was built from,
  and publishes a `SHASUMS.txt` alongside the assets. The release job gains
  `id-token: write` and `attestations: write` for the signing identity.

  Verify provenance with:

  ```
  gh attestation verify <binary> --repo fabio-rovai/open-ontologies
  ```

  Or check the checksum of the binary you downloaded. `SHASUMS.txt` lists all
  four platforms, so verify the one you have rather than the whole file:

  ```
  grep open-ontologies-x86_64-unknown-linux-gnu SHASUMS.txt | sha256sum -c -
  # macOS: ... | shasum -a 256 -c -
  ```

  A bare `sha256sum -c SHASUMS.txt` expects all four binaries present and exits
  non-zero when three are missing, which is the normal case. With GNU coreutils
  you can also pass `--ignore-missing`; the form above works on macOS too.
- **Opt-in persistent triple store.** A new `[storage]` section selects the
  backend for the main graph: `mode = "memory"` (default, unchanged behaviour)
  or `mode = "persistent"`, which opens a RocksDB-backed Oxigraph store at
  `<data_dir>/triplestore` so triples survive a restart. Override with
  `OPEN_ONTOLOGIES_STORAGE_MODE` or `--storage-mode` on `serve` / `serve-http`;
  precedence is CLI, then env, then config, then the default. Unknown values
  warn and fall back to `memory` rather than failing.

  The one-shot CLI subcommands read the same setting, so `open-ontologies load
  foo.ttl` followed by `open-ontologies query ...` shares state when
  persistence is on. Sandbox stores elsewhere in the codebase stay in-memory;
  only the main graph is ever persistent.

  Note that Oxigraph permits a single read-write handle per directory, so two
  server processes pointed at the same `data_dir` will fail to open the second
  store. Contributed by Ladislav Gazo (@lgazo).

### Fixed
- **SQL floating-point columns were mapped to `xsd:decimal`.** `real`,
  `float4`, `float`, `float8`, `double` and `double precision` all resolved to
  `xsd:decimal` in `SchemaIntrospector::sql_to_xsd`, so every ontology
  generated by `onto_import_schema` / `onto_sql_ingest` from a table with a
  float column carried a wrong range. `xsd:decimal` is integers over powers of
  ten: it cannot represent `NaN`, `INF` or `-INF`, and it asserts an exactness
  IEEE 754 does not have. `real` and `float4` now map to `xsd:float`, and
  `double`, `double precision` and `float8` to `xsd:double`.

  Bare `float` is dialect-dependent (Postgres `float8`, DuckDB `float4`) and
  maps to `xsd:double`, widening rather than narrowing: every `xsd:float`
  value is exactly representable as an `xsd:double`, so the reverse choice
  would declare a range narrower than the data. `numeric` and `decimal` are
  unaffected and still map to `xsd:decimal`.

  **This changes output.** Ontologies generated before this release state
  `xsd:decimal` on float-backed properties; regenerate them, or expect
  range mismatches against ones generated after. Reported in #76.

## 1.1.1 — 2026-08-03

Correctness and reporting. No new features. Two of these change output, so
results produced with 1.1.0 or earlier are not directly comparable.

### Fixed
- **Tableaux classification was nondeterministic.** `named_classes` is a
  `HashSet` and five expansion sites collected `self.nodes.keys()` unordered, so
  hash iteration order decided which subsumption checks completed inside the
  node and depth budgets. Exhaustion correctly yields `Unknown`, so entailments
  were silently absent rather than wrong. Conformance suite went from 4/6 to
  12/12 consecutive runs passing, and that binary's wall time from 1.17-2.57s to
  0.01s. See `docs/determinism.md`.
- **Alignment was nondeterministic.** `extract_classes` returned
  `into_values()` order and the candidate comparator sorted on confidence alone,
  which is not a total order because the zero-structural-signal branch assigns
  many pairs the identical value. Five runs of the same binary produced five
  different alignments. Now sorted by IRI with ties broken on the IRI pair.
- **Security:** `tract` 0.21 -> 0.22.3 and `time` -> 0.3.55, closing
  RUSTSEC-2026-0217 and RUSTSEC-2026-0009. The 0.21 line could not satisfy both
  advisories simultaneously.
- `run_ablation_no_stable.py` had been failing on a stale source marker and had
  never run to completion.
- `score_condition_d.py --legacy` wrote to the canonical results path,
  overwriting the corrected scores with the ones they exist to refute.

### Changed
- **OAEI Anatomy result corrected to P 0.960 / R 0.730 / F1 0.829** (1,152
  correspondences). The previously recorded 0.832 was one draw from the
  nondeterministic distribution above. Rank in the OAEI 2025 field is unchanged
  at 9th of 13.
- Benchmark reporting now uses the complete OAEI 2025 field including both
  baselines, rather than four selected systems.
- Marketplace statistics regenerated; property counts were stale output from a
  counting bug fixed in March.

### Removed
- **The 1,633x OWL-RL vs HermiT speed claim is withdrawn.** It was measured on
  an empty store and inverts when measured correctly. See
  `benchmark/reasoner/README.md`. No speed claim against a Java reasoner should
  be made from this repository.

### Added
- `docs/determinism.md` recording both defects, with reproduction commands.
- `benchmark/oaei/results/ablation_no_stable.json`, the single-variable
  stable-matching ablation.

## 1.1.0 — 2026-07-27

### Added
- `claimcheck` module (library only; no MCP tool and no CLI subcommand calls it): compiled per-claim ontology-consistency verification.
  Token-bitset engine (0.3 µs median per claim, 11M claims/s batched), sound
  two-hop disjointness join with witness extraction, three-valued verdicts
  (`Rejected` / `Undetermined` / `Consistent`), reasoner-backed residual tier
  (`ResidualOracle`) with verdict learn-back, closed-world vocabulary checks,
  and an assumed-disjointness WARN tier for zero-disjointness ontologies.
  Correctness audited against HermiT: 0 unsound rejections over 78,884
  exhaustive class pairs (13 ontologies) and 793 adversarial structural
  claims. The join is sound but incomplete, so this is not full agreement.
- Offline compile tooling (`benchmark/reasoner/`): `CompileOntology` with six
  sound disjointness-propagation rules (restriction, functional, union,
  data-value, counting, dueling-universal idioms), `DisjointnessMatrix`,
  `ClaimConsistency`, `PairOracle`, `VetDisjointness`, `StripDisjointness`.
- **`onto_vocab_check` — closed-world vocabulary check for generated DATA graphs.** Verifies that every predicate and every `rdf:type` class used in a Turtle data graph is actually **declared** in the loaded ontology, flagging hallucinated/undeclared terms. This is the gate open-world SHACL structurally cannot provide: SHACL silently ignores predicates it has no shape for, so a graph full of invented terms (an LLM emitting `ies:hasDeparturePort` when the ontology only defines `ies:scheduledDeparturePort`) still reports `conforms=true`. Only IRIs whose namespace belongs to the ontology (plus any passed via `namespaces`) are policed — standard `rdf`/`rdfs`/`owl`/`xsd`/`sh` vocabulary and the caller's own instance-data IRIs are never flagged. Returns `{conforms, hallucinated_terms, checked_namespaces, predicates_checked, types_checked, ontology_terms}`. **Vacuous-pass guard:** when no ontology vocabulary is present (0 declared terms and no `namespaces`), the tool returns `conforms=false` with an explanatory `warning` rather than silently passing — a closed-world check with nothing to check against must never green-light. New module `src/vocab_check.rs` (SPARQL over Oxigraph, mirroring the term-existence logic of `onto_shacl_check`) with 3 unit tests (clean conforms / hallucinated predicate caught / instance + standard namespaces never flagged). Exposed as MCP tool `onto_vocab_check` (+ `OntoVocabCheckInput`), CLI subcommand `vocab-check`, and batch command `vocab_check`. Verified end-to-end against the real IES4 ontology (714 terms): it flags the non-ontology terms IES4's *own* published sample data uses — `movement.ttl` → `isScheduledDeparturePort`/`isScheduledArrivalPort`/`seatNumber`, `events.ttl` → `happensIn` — every one of which plain SHACL reports as conforming. Companion to `onto_shacl` (open-world data validation) and `onto_shacl_check` (checks proposed shapes); this checks generated data. Follows the MCP-native validation-primitive convention.

### Changed
- OWL-DL reasoner: satisfiability is now three-valued — resource exhaustion
  reports `Unknown` instead of unsatisfiability; per-test (10s) and global
  classification (180s) wall-clock budgets; pairwise blocking; output gains
  `complete`, `undetermined_classes`, `subsumption_sweep_cut_short`, and
  `abox.undecided`.
- RDF loading content-sniffs `.owl` files, so Turtle published under `.owl`
  parses correctly.

## 1.0.0 — 2026-06-13

### Added
- **Causal (v0.5): `certify_action` × PyWhy integration.** Wires the #48 PyWhy scaffold into the live `certify_action` path. New `ActionFrame.identification_mode` field (`Structural` | `DoCalculusBackdoor`, default `Structural` for back-compat) selects which identifiability proof to attempt. New helper `build_causal_dag(graph, target_iris)` extracts a causal DAG from the loaded RDF graph: nodes = target IRIs + their one-hop structural neighbours (same slice CIVeX already hashes); edges = `rdfs:subClassOf` / `rdfs:subPropertyOf` / `rdfs:domain` / `rdfs:range` triples among slice members (treated as cause → effect); plus a synthetic `__utility__` sink downstream of every node. When `DoCalculusBackdoor` is requested AND the `causal-pywhy` Cargo feature is enabled, the verifier calls `civex_pywhy::run_pywhy_backdoor` and on success stamps the certificate's `identification_proof` with DoWhy's adjustment estimand + tags assumptions with `"do_calculus_backdoor"`. On any failure path (Python unavailable / DoWhy unavailable / DoWhy runtime error / target unidentifiable) the verifier **silently falls back to the structural proxy** and records the reason in assumptions as `"do_calculus_unavailable:<kind>"`. When the feature is off, the marker is `"do_calculus_unavailable:feature_disabled"`. The certificate's `identification_proof` field is never empty regardless of branch taken. MCP tool `onto_certify_action` gains `identification_mode: Option<String>` accepting `"structural"` (default) or `"do_calculus_backdoor"`. Two new integration tests in `tests/civex_test.rs`: `structural_mode_records_structural_only_assumption` (back-compat) and `do_calculus_mode_falls_back_to_structural_when_feature_disabled` (verifies the fallback path doesn't crash and records the marker). All 9 civex integration tests pass in both default and `causal-pywhy` build configurations; clippy clean across `--lib --tests --examples` in both configs.
- **Causal: PyWhy/DoWhy backdoor identification subprocess scaffold (#48).** Scaffolds the Causal flagship's substantive v0.5 work without pulling Python into the default build. New optional Cargo feature `causal-pywhy` (off by default) enables a `src/civex_pywhy.rs` module that wraps DoWhy v0.13 as a subprocess — same pattern as `src/plan_classical.rs` does for Fast Downward. The wrapper embeds a self-contained Python driver (`PYWHY_PYTHON_DRIVER`) that reads `{nodes, edges, treatment, outcome}` from stdin, builds a `networkx` DiGraph, runs DoWhy's `identify_effect` for backdoor adjustment, and emits `{identifiable, adjustment_set, estimand_expression}` to stdout. Per the May 2026 roadmap memo: **Pearl–Shpitser ID is not ported to Rust** — DoWhy is a 15-year-stable Python implementation, so we wrap it. Honest behaviour when Python or DoWhy is missing: structured errors with `kind = "python_unavailable"` / `"pywhy_unavailable"` / `"dowhy_runtime_failed"` that the caller (eventually `certify_action` in v0.5) dispatches on to fall back to the structural proxy. Binary resolution order: explicit `python_override` → `PYTHON_BIN` env var → `python3` on PATH. **NOT yet integrated into `certify_action`** — the structural proxy (`"structural_only"` assumption) remains the only identifier in shipped certificates; integration tracks as the v0.5 ship. 9 unit tests cover parser cases (identifiable, unidentifiable, both error kinds, invalid JSON), python resolver (override + default + env var), embedded-driver sanity check, and `python_unavailable` behaviour on missing binary. Zero additional Rust dependencies — the entire feature is embedded Python + subprocess plumbing.
- **Dynamics: non-deterministic outcomes for ActionSchema (#49).** `ActionSchema` gains an additive `outcomes: Vec<Outcome>` field. Each `Outcome` carries a categorical `probability` in `[0, 1]`, its own `effects: Vec<EffectSpec>` list, and an optional human-readable `label` (e.g. `"success"` / `"degraded"` / `"failure"`). When `outcomes` is non-empty, `apply()` samples one outcome and executes its effects; the deterministic `effects` field is ignored. When empty (the default), the schema behaves exactly as before — full back-compat with v0.4 base. Probabilities are validated: the sum must equal `1.0 ± 1e-6` or `apply()` returns an error; negative probabilities are also rejected. Sampling uses an inline xorshift64 PRNG keyed by a seed — **zero new dependencies**, no `rand`/`fastrand` pulled in. New method `ActionSchema::apply_with_seed(graph, db, bindings, seed)` exposes the seed for reproducible sampling; the default `apply()` derives a seed from `SystemTime::now()`. `ApplyResult` gains `sampled_outcome: Option<usize>` and `sampled_outcome_label: Option<String>` so callers can see which branch fired. `onto_action_apply` gains an optional `seed: Option<u64>` parameter — pass it when you need reproducible runs (CIVeX certification, replay-from-audit-log, controlled experiments). Tests (4 new): `nondeterministic_apply_with_seed_is_reproducible`, `nondeterministic_apply_distribution_matches_probabilities` (1000-call smoke check that a 70/30 split lands within `[0.60, 0.80]`), `nondeterministic_apply_rejects_invalid_probability_sum`, `deterministic_schema_still_works_when_outcomes_is_empty` (back-compat).
- **Planner: `onto_plan_classical` — Fast Downward subprocess wrap (#50).** Optional convenience tool that completes the LLM-Modulo Planner pipeline (`compile_pddl` → `classical` → IRI-bind client-side → `validate`). Per the LLM-Modulo convention, the classical solver is still client-side — this wrapper exists so a caller who *does* have Fast Downward installed locally can ask the server to run it for them rather than shelling out themselves. Honest behaviour when Fast Downward is missing: returns a structured `binary_unavailable` error with installation guidance, never falls back to a silent stub. Binary resolution order: explicit `fast_downward_bin` parameter → `FAST_DOWNWARD_BIN` env var → `fast-downward.py` on PATH. Returns the raw `sas_plan` content (preserved verbatim) plus a parsed `operators: [{name, args}]` list and the `; cost = N (...)` footer extracted separately. Search strategy is configurable (default `"lama-first"`; pass `"astar(lmcut())"` etc.). Reads the highest-numbered `sas_plan.N` variant when satisficing search emits multiple plans. New module `src/plan_classical.rs` with 7 unit tests covering parse cases (three-operator plan with cost footer, blank-line + comment skipping, empty input, zero-arg operators) and resolver / error behaviour (explicit override, default fallback, `binary_unavailable` on missing binary). New MCP tool `onto_plan_classical` + `OntoPlanClassicalInput`.
- **Planner: `onto_plan_validate` — LLM-Modulo validator primitive (#45).** Server-side companion to `onto_plan_compile_pddl`. Per the LLM-Modulo convention (Kambhampati arXiv 2402.01817), the server compiles + validates, the orchestrator solves. The validator takes a candidate plan (an ordered list of `{action_name, bindings}` operator instances — typically produced client-side by Fast Downward, LLM prompting, or any other source) and step-by-step: (a) looks up each step's registered `ActionSchema`, (b) re-evaluates its preconditions against the cumulative sandbox state under the step's bindings, (c) if applicable, executes its effects against the sandbox, (d) if not, returns immediately with the failing step index and a diagnostic. **Critically, the validator forks the loaded graph into an isolated sandbox** so the real store is never mutated — verified by a dedicated test. Multi-step plans correctly chain state through: a test exercises Step 1 establishing the precondition that Step 2 needs (declare `ex:Feline` as a class, then add `ex:Cat rdfs:subClassOf ex:Feline`). Optional `goal_facts` are checked post-plan and reported in `unsatisfied_goals` (without invalidating the plan itself — a well-formed plan that just doesn't reach the goal is still well-formed). Internal scratch `StateDb` opened as `:memory:` so per-step lineage entries don't pollute the production audit trail. New module `src/plan_validate.rs` + 6 unit tests covering empty plan, single-step success, missing action, unsatisfied precondition, multi-step state-chain, and goal-checking semantics. New MCP tool `onto_plan_validate` + `OntoPlanValidateInput` / `PlanStepInput`.
- **Dynamics: ramification via OWL-RL closure after apply (#47).** First follow-on to the Dynamics scaffold. New `ActionSchema::apply_with_ramification(graph, db, bindings, profile)` method that runs the existing `reason::Reasoner` immediately after the literal effects land, materialising downstream entailments into the same graph. `ApplyResult` gains two new fields: `derived_triples_added: usize` (count of new triples the reasoner produced beyond the literal effects) and `ramification_profile: Option<String>` (the profile actually run, or `None` when ramification was skipped). The `onto_action_apply` MCP tool gains a `ramify` parameter accepting any of `"rdfs"` / `"owl-rl"` / `"owl-rl-ext"` / `"owl-dl"`; default `None` preserves the previous literal-effects-only behaviour. Validated against the canonical acceptance case from #47: a schema that adds `?child rdfs:subClassOf ?parent`, applied with `ramify="owl-rl"` over a graph containing `ex:tigger a ex:Cat`, materialises `ex:tigger a ex:Animal` via subClassOf transitivity. Two new unit tests in `src/dynamics.rs`.
- **Dynamics layer scaffold + Planner stub (three-layer architecture, #43 + #45).** First two of the three v0.4–v0.6 layers from the May 2026 KR/UAI/ICAPS/AAMAS roadmap land as additive scaffolding on top of v0.2's primitives — no breaking changes to existing tools. **Dynamics** introduces `ActionSchema` (BC+ deterministic-single-effect subset): typed `Parameter` slots, SPARQL `ASK`/`SELECT` `preconditions` with `{param}` substitution, and KGCL-shaped `effects` (`AddTriple` / `RemoveTriple` / `AddClass`). Schemas persist by name in a new `dynamics_action_schemas` SQLite table; `apply()` runs the effects, emits the KGCL Controlled-Natural-Language patch, mints an IES4-style event IRI, and logs to `lineage`. Four new MCP tools: `onto_action_register` (persist a schema from inline JSON), `onto_action_applicable` (evaluate preconditions against the loaded graph under a binding map), `onto_action_apply` (execute effects + return patch + event IRI; re-checks preconditions by default), `onto_action_list` (enumerate registered schema names). **Causal-layer hookup**: `civex::ActionFrame` gains an optional `action_schema_name`; when set, `onto_certify_action` echoes `dynamics_action_schema:<name>` into the certificate's assumptions, so the audit trail is explicit about which Dynamics action was gated. **Planner stub** (`src/plan_pddl.rs` + `onto_plan_compile_pddl`): emits a PDDL domain from registered action schemas plus a problem instance from the loaded graph and a goal Turtle slice. Single-predicate `(triple ?s ?p ?o)` over typed sort `iri`; ASK-shaped preconditions translate cleanly, SELECT-shaped ones surface in `translation_notes` so the lossy translation is honest. Per the LLM-Modulo convention (Kambhampati arXiv 2402.01817), the actual planner (Fast Downward) is delegated to the orchestrator; this primitive only emits the PDDL. New files: `src/dynamics.rs` (~458 LOC including 7 unit tests), `src/plan_pddl.rs` (~280 LOC including 6 unit tests). Causal extension verified by a new integration test `action_schema_name_is_recorded_in_certificate_assumptions` in `tests/civex_test.rs`. Honest deferrals: ramification rules, non-deterministic dynamics, and concurrent action semantics defer to v0.4.x; OWL → PDDL rigour (Borgwardt KR 2025) defers to v0.6 proper.
- **`onto_certify_action` — CIVeX-style causal certificate for state-changing actions** (#42, [arXiv 2605.09168](https://arxiv.org/abs/2605.09168)). New MCP tool that gates any state-changing onto_* operation before execution. Maps a proposed action to a structural identifiability check + Wilson one-sided LCB on the do-effect, returns one of four auditable verdicts: **EXECUTE / REJECT / EXPERIMENT / ABSTAIN**. Each verdict carries a certificate documenting the labelled assumptions, structural-dependency identification proof, point estimate, LCB at level α, provenance SHA-256, and risk bound. Scaffold port: keeps the four-way verdict + Wilson LCB + locked-IRI hard-reject; uses a **structural-dependency proxy** for identifiability (honestly documented as `"structural_only"` in the assumptions list) rather than full do-calculus backdoor/frontdoor algorithms. EXPERIMENT degrades to ABSTAIN unless caller passes `allow_experiment=true`. New module `src/civex.rs` + 6 integration tests in `tests/civex_test.rs` covering EXECUTE, REJECT (cost > risk_threshold), REJECT (locked IRI), ABSTAIN (irreversible + ambiguous LCB), EXPERIMENT (reversible + authorised), and provenance-hash determinism.
- **`graph_projection_lossy_check` — audit projected RAG slices for information loss** (#35, IJCAI 2025). New MCP tool that compares a projected Turtle slice against the loaded ontology's full neighbourhood of seed IRIs and reports dropped predicates, dropped object IRIs, per-seed coverage ratio, and aggregate coverage. Pairs with the upcoming `onto_segment_retrieve` (#34) — the retriever produces the slice; this auditor reports what it left behind, so the calling LLM can decide whether the slice is sufficient. New module `src/projection_check.rs` + 4 inline unit tests covering full-projection-OK, dropped-predicate-flagged, parse-failure path, and missing-seed-in-source-trivially-covered.
- **HNSW polish — per-call tuning, Poincaré variant, async flush.** Three follow-on wins on the HNSW moat: (1) `onto_search` gains `use_hnsw` and `ef_search` parameters, so callers can route a single query through the HNSW cosine index and optionally trigger a rebuild with custom `ef_search` per query. Caveat documented: `instant-distance` bakes `ef_search` into the HNSW structure at build time and doesn't support per-query overrides, so a non-default `ef_search` triggers a rebuild — prefer `onto_hnsw_build` if you query frequently with the same value. (2) New `PoincareIndex` variant alongside `CosineIndex`, indexing structural embeddings (Poincaré ball) instead of text embeddings (cosine). Wired into `VecStore` with `search_poincare_hnsw`, `rebuild_poincare_index`, `persist_poincare_index`, `load_poincare_index`. The two indices coexist independently; both share the `hnsw_index_cache` SQLite table (kind = 'cosine' | 'poincare') with the same entries-fingerprint, so a mutation invalidates both at once. (3) Async background flush via `persist_cosine_index_async` / `persist_poincare_index_async` — returns a `tokio::task::JoinHandle` that resolves when the SQLite write completes. Serialisation happens synchronously (in-memory bincode, < 100ms for ontologies under ~10k classes); only the SQLite write is dispatched to `spawn_blocking`. Useful for keeping MCP tool handlers responsive when persisting large indices. Three new integration tests (Poincaré top-1 vs brute-force, coexistence with cosine, async persist round-trip) plus an additional Poincaré persistence test, taking the vecstore suite from 9 to 15 tests.
- **HNSW persistence + tuning + onto_align prefilter** (completes the moat scaffold). Three follow-on changes wire the prior HNSW scaffold into the rest of the system: (1) the built HNSW index now persists across process restarts via a new `hnsw_index_cache` SQLite table; `VecStore::load_from_db` automatically reinstates the cached index when its entries-fingerprint (deterministic FNV-1a 64-bit hash of sorted iri+text-vec bytes) matches the just-loaded vectors, and rejects stale caches when vectors changed — so a process startup over a populated DB skips the full rebuild. (2) New `onto_hnsw_build` MCP tool exposes the HNSW `ef_construction` and `ef_search` parameters so the connected orchestrator can tune index quality vs build/query time on larger ontologies; the tool optionally persists the rebuilt index. New `OntoHnswBuildInput` in `src/inputs.rs`. (3) `onto_align`'s candidate loop now transparently uses the HNSW index as a pre-filter when both source and target IRIs have embeddings in the vecstore: for each source class, a top-50 cosine shortlist of target candidates is computed once via HNSW, and the inner loop skips pairs not in the shortlist. The optimisation degrades gracefully — sources without embeddings fall back to the full target scan, preserving correctness on partially-embedded inputs. Two new persistence tests in `tests/vecstore_test.rs` cover the round-trip (vectors + index reload on a fresh `VecStore` over the same DB) and the cache-invalidation path (mutated vectors + unmutated index → cache rejected, rebuild on next search).
- **HNSW-accelerated cosine search scaffold** (the "vector-index moat"). New optional `instant-distance` dependency (gated behind the existing `embeddings` feature, no impact on default builds) and a new `src/hnsw_index.rs` module wrapping the HNSW algorithm (Malkov & Yashunin, TPAMI 2020). `VecStore` grows a `search_cosine_hnsw(query, top_k)` method that builds the index lazily on first call and rebuilds whenever the store is mutated; the existing `search_cosine` brute-force linear scan is unchanged and continues to work without HNSW (zero regression risk). Strategic context: per the May 2026 ecosystem research, no Rust knowledge-graph engine ships native HNSW alongside its triple store — the de-facto stack is `Neo4j + Qdrant + a Python adapter`. This module is the foundation for Open Ontologies to fill that gap as a Rust-native MCP server with first-class semantic search inside the same process. Scaffold scope: the core index + integration + tests; follow-up work (persistence layer for the built index, MCP-tool surface for tuning HNSW `ef_search` / `ef_construction`, wiring into `onto_align`'s embedding-similarity signal) is tracked in the project notes. New tests: 3 unit tests in `src/hnsw_index.rs` + 3 integration tests in `tests/vecstore_test.rs` (round-trip top-1 agreement with brute-force, mutation-invalidation behaviour, empty-store edge case).
- **GenOM-style description-based embedding enrichment for `onto_embed`**. New optional `descriptions: HashMap<String, String>` field on `OntoEmbedInput`. When the map is supplied, each class IRI in the map is embedded from its description text instead of from its `rdfs:label`; IRIs absent from the map fall back to the existing label-based embedding. Returns a new `enriched: <count>` field alongside the existing `embedded: <count>` so callers can see how many classes used descriptions vs. labels. This is the MCP-native form of the GenOM pattern (Mensa et al. 2025, accepted World Wide Web Journal, which showed Qwen-32B-generated descriptions lift alignment F1 substantially over raw-label embedding): the server doesn't generate descriptions, the connected orchestrator (Claude) authors them in-conversation using its own reasoning, then passes them in via this field. Net new dependencies: zero. Behaviour with no `descriptions` map is identical to before (back-compat). New inline unit tests in `src/inputs.rs` cover the deserialization both with and without the field present.
- **`ies-4.3.1` marketplace preset — frozen MIT baseline** (#25). New marketplace catalogue entry pointing at the archived `dstl/IES4` repo at tag `v4.3.1` (3 Mar 2025, MIT-licensed, last public release before the IES governance transition to DBT / IES-Org). Distinct from the existing `ies` preset (which tracks `IES-Org/ont-ies` main and shifts as upstream evolves) — use `ies-4.3.1` when you need a reproducible compliance baseline that won't drift. Source: 5,375-line Turtle artefact `ies4.ttl`, baseURI `http://ies.data.gov.uk/ontology/ies4`, the same namespace used by the existing `boro` and `ies4` enforce rule packs. Install via `onto_marketplace install ies-4.3.1`. Inline unit tests in `src/marketplace.rs` verify the URL pins to the `v4.3.1` tag (not `main`) and that the live `ies` and frozen `ies-4.3.1` presets coexist with distinct IDs and URLs.
- **RRF (Reciprocal Rank Fusion) as an opt-in fusion strategy for `onto_align`**. New `OntoAlignInput.fusion` field accepts `"weighted_sum"` (default, unchanged behaviour with self-calibrating learned weights) or `"rrf"` (Cormack et al. SIGIR 2009 at k=60, validated for ontology alignment by Agent-OM at VLDB 2025). RRF is order-based rather than score-based, so it doesn't need feedback to bootstrap; it's a sensible cold-start choice when the `align_feedback` table is empty. The per-signal scores remain on each candidate's `signals` field so downstream `onto_align_feedback` calls keep working identically. New public method `AlignmentEngine::align_with_fusion(source, target, high, low, dry_run, fusion)`; the existing `align_with_thresholds(...)` and `align(...)` entry points are preserved as thin wrappers that pass `"weighted_sum"`. New `tests/align_rrf_test.rs` (5 tests) covering normalisation to [0, 1], per-signal preservation, low-threshold post-rerank filtering, weighted_sum back-compat, and weighted_sum/RRF top-pair agreement on perfect matches.
- **`ies4` enforce rule pack** (#24). New built-in design-pattern pack for the [Information Exchange Standard](https://informationexchangestandard.org/), the UK cross-sector ontology framework custodied by Department for Business and Trade since March 2025 (canonical repo `IES-Org/ont-ies`). Three rules beyond the existing `boro` pack: (1) `ies4_particular_class_overlap` (severity: error) — a class cannot subclass both `ies:Particular` and `ies:ClassOfEntity`, as that violates the type-vs-token distinction foundational to IES4's 4D mereology; (2) `ies4_state_without_subject` (severity: warning) — a class subclassing `ies:State` must declare `ies:isStateOf` via owl:Restriction or have at least one instance using it (the state pattern is meaningless without a bearer); (3) `ies4_event_without_participant` (severity: warning) — a class subclassing `ies:Event` must have a participant pattern via `ies:isParticipantIn` / `ies:involvesParticipant` / `ies:hasParticipant` (events without participants are incomplete 4D models). Invoke via `onto_enforce` MCP tool or `enforce` CLI with `rule_pack = "ies4"`. Academic grounding: FOUST 7 paper "Comparing IES and BORO" (CEUR Vol-4176, JOWO 2024). New `tests/enforce_ies4_test.rs` (5 tests covering each rule's positive and negative cases, plus the instance-level participation accept path).

### Fixed
- **`onto_drift` now canonicalises blank nodes via RDFC 1.0 instead of filtering them out.** Replaces the temporary `_:`-prefix filter shipped in PR #14 (Jason Smith / @rustforrecess, who originally diagnosed the bnode-instability bug and shipped the surgical fix that bought time for this proper successor). New method `GraphStore::canonicalize_blank_nodes()` uses W3C RDF Dataset Canonicalization 1.0 (SHA-256) — available built-in via Oxigraph 0.5.8 — to assign deterministic `_:c14n<n>` identifiers derived from the graph structure. `DriftDetector::detect()` canonicalises each snapshot before vocabulary extraction, so reparses of the same ontology produce identical canonical bnode IDs (the reparse-stability property PR #14 achieved by exclusion), but anonymous restriction classes / quoted axioms now PARTICIPATE in the diff with stable IDs rather than being dropped. Caveat: canonical IDs are a function of the whole graph, so a quad change can shift many bnode IDs — for typical edits the existing rename-pairing logic in `detect()` re-matches shifted bnodes via the 4-signal ensemble (label / domain-range / hierarchy / individuals), so the net result is more informative than PR #14's filter. `tests/drift_blank_node_test.rs` updated to assert the new canonical-stability contract; new test `canonical_bnode_ids_are_stable_across_independent_reparses` exercises the contract directly on two restriction shapes.

### Changed
- **Oxigraph dependency bumped from 0.4 → 0.5.8** (#15). Oxigraph 0.5 ships RDF 1.2 / SPARQL 1.2 support (behind `rdf-12` / `sparql-12` feature flags), a new `SparqlEvaluator` builder-based query API, JSON-LD 1.1 by default, GeoSPARQL functions, a built-in `/sparql` HTTP server, single-pass ORDER BY, and — most relevant here — **built-in RDFC 1.0 canonicalisation** (W3C Recommendation, 21 May 2024), which gives deterministic blank-node identifiers via SHA-256 over canonical N-Quads. RDFC 1.0 is the proper successor to the bnode-filter hotfix in PR #14: a follow-up release can replace the `_:`-prefix filter in `extract_vocabulary` with canonicalisation, keeping semantic content while solving the reparse-instability problem at its root. The 0.4 → 0.5 migration was back-compatible for this codebase (the auto-migrating on-disk format means existing databases load without intervention). All six `Store::query` call sites in `graph.rs`, `shacl.rs`, and `ontology.rs` have been ported to the non-deprecated `SparqlEvaluator::new().parse_query(...).on_store(&store).execute()` chain; no deprecation warnings remain on the lib build. Full test suite (~290 tests) green on 0.5.8.

### Added
- **KGCL output format for `onto_drift`** (#17). The drift detector can now emit results in the [Knowledge Graph Change Language](https://github.com/INCATools/kgcl) (Mungall et al., Database 2025, doi:10.1093/database/baae133) alongside the existing JSON. Two new format options on the MCP tool: `format = "kgcl"` produces line-oriented CNL (`create node <iri>`, `obsolete node <iri>`, `obsolete node <iri> with replacement <iri>`) consumed by ROBOT and BioPortal; `format = "kgcl_json"` produces structured JSON-LD. High-confidence likely_renames (above `rename_threshold`, default 0.7) collapse into a `NodeObsoletion` with `has_direct_replacement` instead of plain add+remove pairs. New module `src/kgcl.rs` with 8 unit tests plus `tests/kgcl_drift_test.rs` integration suite.
- **LLM-orchestrated borderline-candidate review for `onto_align`** (#16). The alignment engine now splits its output into three buckets driven by two thresholds rather than a single `min_confidence` cliff: candidates with confidence above `high_threshold` (default 0.85) auto-apply as today, those in `[low_threshold, high_threshold)` (default low 0.4) surface in a new `borderline` array enriched with `context` (source/target labels and parent IRIs), and those below `low_threshold` are dropped. The MCP tool returns a `summary_for_review` instructing the connected LLM to inspect each borderline pair and call `onto_align_feedback` to record verdicts — those verdicts flow into the existing self-calibrating-weights loop. This is the MCP-native form of the LogMap-LLM "LLM-as-oracle" pattern (Jiménez-Ruiz et al., EACL 2026 main, top-2 in OAEI 2025 Bio-ML): no extra LLM client, no API key, no provider abstraction — the connected orchestrator does the judging via the conversation that already exists. New public method `AlignmentEngine::align_with_thresholds(source, target, high, low, dry_run)`; the legacy `align(source, target, min_confidence, dry_run)` remains and delegates with a degenerate range (empty borderline bucket) for back-compat. New `OntoAlignInput` fields `high_threshold` + `low_threshold` (both optional); `min_confidence` retained as the back-compat alias for `high_threshold`. New `tests/align_borderline_test.rs` (5 tests) covering bucket boundaries, context enrichment, summary text, and back-compat.
- **`onto_shacl_check` MCP tool — structural dry-run for proposed SHACL shapes** (#18). New `ShaclValidator::check_shapes(graph, shapes_ttl)` function and matching MCP tool that verifies (a) the shapes parse as Turtle and (b) every IRI they reference exists in the loaded ontology: `sh:targetClass` and `sh:class` must be declared as `owl:Class`/`rdfs:Class`; `sh:path` must be declared as `owl:ObjectProperty`, `owl:DatatypeProperty`, or `rdf:Property`; `sh:datatype` is prefix-checked against `xsd:`. Does NOT validate data — that's the existing `onto_shacl`. The intended workflow: the connected LLM generates candidate SHACL from a prose specification (the text2shacl paper, CiTIUS 2025, reports F1 0.904 / 0.934 / 0.699 on the EU ERA railway ontology with general-purpose LLMs), calls `onto_shacl_check` to catch missing IRIs, iterates, then runs `onto_shacl` to validate data. This is the MCP-native form of NL-to-SHACL: no LLM inside the server, no API key, the server provides the validation primitive and Claude does the authoring. Output includes per-shape diagnostic detail and an `issues` array categorised by `missing_target_class` / `missing_path` / `missing_class_constraint` / `unrecognised_datatype`. New `tests/shacl_check_test.rs` (7 tests covering well-formed shapes, each issue category, and Turtle parse failure).
- **DuckDB SQL data backbone**. New optional `duckdb` Cargo feature (and `sql` umbrella combining `postgres` + `duckdb`) wires DuckDB in alongside PostgreSQL as a *data integration* backbone — not as a SPARQL parser. DuckDB's extensions (`httpfs`, `parquet`, `csv`, `json`, `postgres_scanner`, `iceberg`, `delta`, …) let one SQL query federate over remote files, object stores, and other databases; rows then flow into the existing mapping/SHACL/reason pipeline.
- **New MCP tool `onto_sql_ingest`** — runs a SQL `SELECT` against PostgreSQL or DuckDB and ingests result rows into the triple store using the same `MappingConfig` shape as `onto_ingest`. Connection-string scheme is auto-detected (`postgres://`, `postgresql://`, `duckdb://`, `:memory:`, or a `*.duckdb` / `*.ddb` file path).
- **New CLI command `sql-ingest`** mirroring the MCP tool, with `--mapping`, `--inline-mapping`, `--base-iri`, and `-` (stdin) for the SQL.
- **`onto_import_schema` extended to DuckDB**. The same MCP tool / `import-schema` CLI now dispatches on the connection-string scheme: PostgreSQL via `sqlx`, DuckDB via the `duckdb` crate's `information_schema` + `duckdb_constraints()` introspection. The generated OWL is identical in shape (classes, datatype/object properties, NOT NULL → `owl:minCardinality 1`).
- **New `sql` tool group** in `[tools]` filter (`@sql` expands to `onto_import_schema` + `onto_sql_ingest`).
- **`SchemaIntrospector::sql_to_xsd` extended** to handle DuckDB-native types (HUGEINT, U{TINY,SMALL,}INT, DOUBLE, parameterised DECIMAL/VARCHAR, DATETIME, UUID, TIME).
- New tests: `tests/sqlsource_test.rs` (driver detection, no features required) and `tests/duckdb_test.rs` (introspection + query → row extraction, gated by the `duckdb` feature).

### Fixed
- **`onto_drift` ignores blank nodes**. Pizza-style ontologies (and any OWL with restriction classes) use anonymous blank-node restriction classes that get freshly reminted on every parse. Two snapshots of the same file would show ~40 added + ~40 removed bnodes plus a Cartesian product of confidence-scored "renames" between them, drowning real entity changes in noise. The vocabulary extractor now filters `_:`-prefixed IRIs from both class- and property-gather loops.

### Documentation
- `docs/data-pipeline.md` rewritten to cover both file-based and SQL-based ingest paths, the supported connection-string forms, federation examples (Parquet on S3 + Postgres scanner + remote CSV in one query), and a build matrix for the new feature flags.
- `SKILL.md`, `skills/ontology-engineering/SKILL.md`, `skills/ontology-engineer.md`, and `CLAUDE.md` Tool Reference tables expanded to cover the SQL backbone tools and previously-missing tools (`onto_status`, `onto_marketplace`, `onto_unload`, `onto_recompile`, `onto_cache_status`, `onto_cache_list`, `onto_cache_remove`, `onto_repo_list`, `onto_repo_load`, `onto_embed`, `onto_search`, `onto_similarity`, `onto_dl_explain`, `onto_dl_check`, `onto_import_schema`, `onto_sql_ingest`).

## [0.1.13] - 2026-05-01

### Added
- **Compile cache + TTL eviction + tool-exposure filter** (PR #1). Parsed ontologies are serialized to N-Triples on disk and reused on subsequent loads. A background evictor unloads idle ontologies after `[cache] idle_ttl_secs` (alias `unload_timeout_secs`); the on-disk cache is preserved and reloaded transparently on the next query. New `[tools]` config and `--tools-allow` / `--tools-deny` CLI flags restrict which `onto_*` tools the MCP server advertises (groups: `read_only`, `mutating`, `governance`, `remote`, `embeddings`).
- **New MCP tools**: `onto_cache_status`, `onto_cache_list`, `onto_cache_remove`, plus optional `name` parameter on `onto_unload` / `onto_recompile` for per-name cache management.
- **Ontology repository directories** (PR #2). New `[general] ontology_dirs` config (alias `data_dirs`) and `OPEN_ONTOLOGIES_ONTOLOGY_DIRS` env var let containerized deployments mount a folder of ontologies. Two new MCP tools enumerate and load from those directories with path-traversal guards: `onto_repo_list`, `onto_repo_load`.
- **OpenAI-compatible embeddings provider** (PR #3). New `[embeddings] provider = "openai"` mode targets any OpenAI-compatible gateway (official OpenAI, Azure, Ollama, vLLM, LocalAI, LM Studio, Together, …). Config fields: `api_base` (alias `base_url`), `api_key`, `model`, `dimensions`, `request_timeout_secs`. Env-var precedence: `OPEN_ONTOLOGIES_EMBEDDINGS_*` > `OPENAI_API_KEY` (for the key) > config > defaults. Remote responses are L2-normalized to remain comparable with local ONNX embeddings.
- **Surfaced operational config** (PR #4). New `[webhook]`, `[http]`, `[monitor]`, `[reasoner]`, `[feedback]`, `[imports]`, `[repo]`, `[socket]`, `[logging]` config sections expose previously hardcoded limits (tableaux depth/nodes, RDFS/OWL-RL fixpoint iterations, monitor interval, webhook timeout, import depth and remote-follow policy, feedback suppress/downgrade thresholds, etc.). A `0` value in the timeout / iteration fields is a sentinel that falls back to the documented default.
- New tests: `tests/registry_test.rs`, `tests/cache_management_test.rs`, `tests/toolfilter_test.rs`, `tests/repo_test.rs`, plus inline tests for embeddings config parsing and runtime knob initialization.

### Documentation
- New `docs/cache-and-registry.md` covering the compile cache, TTL eviction, tool-exposure filter, and ontology repository directories.
- `docs/embeddings.md` expanded with the OpenAI-compatible provider, supported gateways, config block, and env-var precedence.
- `CLAUDE.md` and `SKILL.md` Tool Reference tables updated with the seven new tools.

## [0.1.12] - 2026-03-27

### Added
- Virtualized tree view replacing D3/3D graph (handles 1500+ classes)
- Hierarchy connector lines, breadcrumb, and connections panel
- 13-step deep builder (`/build` command) producing IES-level ontologies
- `/sketch` command for quick prototyping
- `rdfs:Class` and `rdf:Property` support in Studio (not just `owl:Class`)
- Shared cargo target directory

### Fixed
- Static Linux binary via musl target (closes #2)

## [0.1.11] - 2026-03-25

### Added
- IES marketplace presets (`ies-top`, `ies-core`, `ies`)
- IES Building Extension (525 classes, clean-room)
- RDFS inference depth benchmark (662 vs 621)
- Head-to-head IRIS comparison
- Hierarchy enforce rule pack
- EPC benchmark (36/36 vs 18/36)

### Changed
- Default features off (lean build — drops tract-onnx and sqlx from default)

## [0.1.10] - 2026-03-13

### Added
- Quickstart guide (`docs/quickstart.md`)
- Server round-trip integration test (`tests/server_roundtrip_test.rs`)
- Complete architecture table in CONTRIBUTING.md (26 modules)

### Fixed
- Inconsistent CLI output: version/history/rollback/enrich/validate-clinical now respect `--pretty`
- CONTRIBUTING.md architecture table missing 10 modules (error, config, inputs, lineage, mapping, state, schema, embed, structembed)

## [0.1.9] - 2026-03-13

### Added
- Embedding similarity as alignment signal #7 (`onto_align` now uses text+structural embeddings when available)
- `onto_embed`, `onto_search`, `onto_similarity` MCP tools for semantic search
- End-to-end embedding pipeline test
- Embedding tools in architecture diagram and workflow documentation

### Fixed
- Feature gating for `tool_router` macro, clippy warnings, and tokenizer download
- Linux binary now built on ubuntu-22.04 for wider glibc compatibility

## [0.1.8] - 2026-03-12

### Added
- Poincare structural embedding trainer (Riemannian SGD for hierarchy layout)
- ONNX text embedder with tract (bge-small-en-v1.5, downloaded on init)
- Dual-space vector store with cosine + Poincare search and SQLite persistence
- Poincare ball geometry module (distance, exp_map, Riemannian SGD)

### Fixed
- Release binary naming now includes target triple
- Replaced deprecated macos-13 runner with macos-14

## [0.1.6] - 2026-03-11

### Added
- Glama server metadata and author verification

### Fixed
- Docker runtime libs and removed init from Dockerfile

## [0.1.5] - 2026-03-11

### Fixed
- Added build-essential and clang to Docker builder for oxrocksdb-sys compilation

## [0.1.4] - 2026-03-11

### Fixed
- Installed OpenSSL and libpq dev headers in Docker builder stage

## [0.1.3] - 2026-03-10

### Fixed
- Use latest Rust image in Dockerfile (dependencies need Rust 1.88+)

## [0.1.2] - 2026-03-10

### Fixed
- Free disk space in Docker workflow and optimize build
- Bumped server.json to v0.1.1

## [0.1.1] - 2026-03-09

### Added
- MCP Registry server.json, Docker publish workflow, and OCI label
- Streamable HTTP transport (`serve-http` command)
- MCP prompts (build_ontology, validate_ontology, compare_ontologies, ingest_data, explore_ontology)
- Dockerfile for containerized deployment
- OntoAxiom benchmark showdown (tool-augmented vs bare LLMs)
- Claude Code plugin package and ClawHub skill wrapper
- Bare Claude and hybrid benchmarks for three-way comparison
- Self-calibrating feedback for lint and enforce (dismiss 3x to suppress)
- Ontology alignment (`onto_align`, `onto_align_feedback`) with 6 weighted signals
- Terraform-style lifecycle: plan, apply, lock, drift, enforce, monitor, lineage
- Data pipeline: ingest, map, SHACL validate, reason, extend
- Clinical crosswalks (ICD-10, SNOMED, MeSH)
- SHIQ tableaux reasoner with parallel classification
- Design pattern enforcement (generic, BORO, value_partition)
- Version snapshots and rollback
- Core ontology tools: validate, load, save, query, stats, diff, lint, convert, clear, pull, push, import

### Fixed
- Clippy `io_other_error` warning breaking CI
- MCP benchmark scoring (camelCase normalization, pair order)
