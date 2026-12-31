<!-- mcp-name: io.github.fabio-rovai/open-ontologies -->

<p align="center">
  <img src="docs/assets/pixel-intro.webp" alt="Open Ontologies" width="480">
</p>

<h1 align="center">Open Ontologies</h1>

<p align="center">
  <strong>Open Ontologies turns your documents into a knowledge graph your AI agent can trust.</strong><br>
  Every fact keeps the sentence it came from, and when two documents disagree, you see both sentences.<br>
  We ship a single Rust binary under the MIT licence. You can use it from Claude Code, Claude Desktop, Cursor or the command line.
</p>

<p align="center">
  <a href="https://tesseractsemantics.com"><img src="https://img.shields.io/badge/Tesseract%20Semantics-tesseractsemantics.com-111827?style=for-the-badge" alt="Tesseract Semantics"></a>
  <a href="https://github.com/fabio-rovai/open-ontologies/stargazers"><img src="https://img.shields.io/github/stars/fabio-rovai/open-ontologies?style=for-the-badge&logo=github&color=0b5fff" alt="Stars"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-blue.svg?style=for-the-badge" alt="MIT"></a>
  <a href="https://github.com/fabio-rovai/open-ontologies/pkgs/container/open-ontologies"><img src="https://img.shields.io/badge/GHCR-pull%20the%20image-2496ED?style=for-the-badge&logo=docker&logoColor=white" alt="GHCR"></a>
  <a href="https://github.com/sponsors/fabio-rovai"><img src="https://img.shields.io/github/sponsors/fabio-rovai?style=for-the-badge&label=Sponsor&logo=GitHub%20Sponsors" alt="Sponsors"></a>
</p>

<p align="center">
  <a href="https://www.star-history.com/fabio-rovai/open-ontologies">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/badge?repo=fabio-rovai/open-ontologies&type=trending&theme=dark">
      <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/badge?repo=fabio-rovai/open-ontologies&type=trending">
      <img alt="GitHub Trending Repository of the Day" src="https://api.star-history.com/badge?repo=fabio-rovai/open-ontologies&type=trending">
    </picture>
  </a>
</p>

<p align="center">
  <strong>English</strong> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.ko.md">한국어</a> · <a href="README.ja.md">日本語</a> · <a href="README.ar.md">العربية</a>
</p>

<p align="center">
  <a href="https://tesseractsemantics.com"><b>Need enterprise support? tesseractsemantics.com</b></a><br>
  <sub>The engine is MIT licensed and will stay MIT. The platform is the hosted version of the engine.</sub>
</p>

---

## Install

Download one file for your operating system (macOS, Linux or Windows).

```bash
# macOS (Apple silicon or Intel)
curl -L -o open-ontologies "https://github.com/fabio-rovai/open-ontologies/releases/latest/download/open-ontologies-$(uname -m | sed s/arm64/aarch64/)-apple-darwin"
chmod +x open-ontologies && sudo mv open-ontologies /usr/local/bin/

# Linux (x86_64)
curl -L -o open-ontologies https://github.com/fabio-rovai/open-ontologies/releases/latest/download/open-ontologies-x86_64-unknown-linux-gnu
chmod +x open-ontologies && sudo mv open-ontologies /usr/local/bin/
```

On Windows, download `open-ontologies-x86_64-pc-windows-msvc.exe` from the latest release. See [docs/windows.md](docs/windows.md) for details. The section for ontology engineers covers Docker, building from source and the Python package.

## Read your own documents

Point Open Ontologies at a folder of PDFs, Word files, web pages, Markdown or text. We keep a fact only if we can find its sentence in the document, and we store the sentence alongside it.

### From Claude Code, with no key

You don't need an API key because your own agent reads the documents. Add the server with the command below, then ask Claude to read a folder and list the contradictions.

```bash
claude mcp add --transport stdio open-ontologies -- open-ontologies serve
```

```text
Read the documents in ./docs with open-ontologies and list any contradictions.
```

The agent reads the text and proposes facts. The engine checks each quote against the document, saving the fact if it finds the quote and dropping it otherwise. For Claude Desktop, Cursor and other clients, see [docs/quickstart.md](docs/quickstart.md).

### From the command line

You need a model to read the documents. Any OpenAI-compatible endpoint will work, including OpenAI, a local Ollama instance or your own server. Set the address and model name, then run `read` on a folder.

```bash
export ONTO_LLM_BASE_URL=http://localhost:11434/v1   # a local Ollama; leave it unset to use OPENAI_API_KEY
export ONTO_LLM_MODEL=qwen2.5:14b                     # any model your endpoint serves
open-ontologies read ./docs
```

Here's the output from the five sample documents in `tests/fixtures/documents-heldout`. We've left out the progress lines, document list and store path.

```text
Treated 2 wordings as the same relation and 2 names as the same entity, listed below. Read 5 documents in 6 chunks. Kept 19 facts, each with the sentence it came from. Dropped none. Found 4 contradictions: Harrowfield Ceramics Limited's headquarters location is Daskworth (harrowfield-annual-report.pdf, page 2) and Tarnby (regional-news.md); Ostlery Marine Systems plc's board chair is Corvin Hale (company-profiles.html) and Ysolde Marr (board-statement.docx); Pellingham Freight LLP's managing partner is Edric Vane (company-profiles.html) and Tamsin Rook (board-statement.docx); and 1 more.

Contradictions
  Harrowfield Ceramics Limited's headquarters location (single_valued from the extractor)
    Daskworth  harrowfield-annual-report.pdf, page 2
      "Harrowfield Ceramics Limited has its headquarters in Daskworth."
    Tarnby  regional-news.md
      "The head office of Harrowfield Ceramics Limited is in Tarnby."
  Ostlery Marine Systems plc's board chair (single_valued from the extractor)
    Corvin Hale  company-profiles.html
      "The chair of Ostlery Marine Systems plc is Corvin Hale."
    Ysolde Marr  board-statement.docx
      "Ysolde Marr chairs the board of Ostlery Marine Systems plc."
    rests on "chair" as "board chair" (relation, proposed by the extractor)
  Pellingham Freight LLP's managing partner (single_valued from the extractor)
    Edric Vane  company-profiles.html
      "The managing partner of Pellingham Freight is Edric Vane."
    Tamsin Rook  board-statement.docx
      "The managing partner of Pellingham Freight LLP is Tamsin Rook."
    rests on "Pellingham Freight" as "Pellingham Freight LLP" (entity, legal form)
  Quenby Agritech Limited's founding year (single_valued from the extractor)
    2014  quenby-press.txt
      "Quenby Agritech Limited was founded in 2014."
    2016  regional-news.md
      "Quenby Agritech Ltd was founded in 2016."

Treated as the same
  "Pellingham Freight" as "Pellingham Freight LLP" (entity, legal form), 2 facts
  "chair" as "board chair" (relation, proposed by the extractor), 1 fact
```

The `read` command opens with a short summary, then shows each contradiction with the sentence from each document. Next it lists what it treated as the same. Finally, it lists the facts we dropped and why.

## What next

- After a `read`, run `open-ontologies conflicts` any time to see the contradictions again.
- Supply your own schema (the terms you want the graph to use) with `--ontology`. We'll keep only facts that use those terms.
- Add `--out graph.ttl` to save the graph in a file any RDF tool can open.
- Once the graph is in the store, you can ask questions about it in the same Claude Code session. Your agent will query the store for you.
- The engine can also validate ontologies, draw conclusions from them and plan changes. See [docs/tool-reference.md](docs/tool-reference.md) for the full list of tools.

## Why you can trust it

Any tool can read the graph because it's plain [RDF](https://www.w3.org/RDF/), the web standard for linked data. If you supply a schema in [OWL](https://www.w3.org/OWL/) or rules in [SHACL](https://www.w3.org/TR/shacl/), the engine checks the facts against them.

The reasoner, the part of the engine that draws conclusions, gives you a certificate showing how it reached each one. A separate checker, proved in Lean 4, verifies the certificate, so you don't have to trust the engine.

## For ontology engineers

If you already work with ontologies, here's a brief overview of the reasoner, the certificates it produces and how to check them independently.

<p align="center">
  <a href="docs/assets/knowledge-graph.svg"><img src="https://raw.githubusercontent.com/fabio-rovai/open-ontologies/main/docs/assets/knowledge-graph.svg" alt="An animation of ies-core.ttl. A person asserts the grey edges, the engine derives the green ones, and Lean 4 checks the single certificate that covers them all. Four provers then read the same clauses, and what they report is treated as opinion. A forged line shows up in red and the checker refuses it. Last, a question that doesn't make sense for this file is rejected before it's asked." width="100%"></a>
</p>

### See the engine at work

<p align="center">
  <img src="https://raw.githubusercontent.com/fabio-rovai/open-ontologies/main/docs/assets/demo-certify.svg" alt="A terminal runs the Lean certificate checker while a supplier graph lights up beside it: three asserted edges in grey, three derived edges in green that the checker accepts, then one conclusion forged and the same checker refusing it in red" width="940">
</p>

Three triples go into the demo and three come out. The only assertion a person makes is that `ex:Northwind` is in a sanctioned jurisdiction. The engine derives that it needs enhanced due diligence. Anyone can check the derivation without trusting the engine, the model that wrote the ontology or the person who made the assertion.

At the end, someone forges the conclusion and keeps the premises. The checker rejects the conclusion and names the rule. The terminal shows real `oo-horn` output for [`tests/fixtures/horn/supplier/`](tests/fixtures/horn/supplier), and a test fails if the animation and checker disagree.

### With a proof and without one

An ordinary reasoner would give you the same answer. We also give you a certificate naming the rules and premises, along with a checker that shares no code with the engine. If the engine has a bug or someone edits the output, the checker rejects the answer, exits with code 1 and identifies the line and rule.

When the tool says something is unsatisfiable, it also says there's no guarantee the answer is correct. If a verdict depends on one of your rules, it says so, and a test checks that it does. We label anything the tool measures as "measured". We never label a prover's opinion as an answer the checker has accepted.

### What the tool does

| Capability | What you get |
| --- | --- |
| Read documents | Facts from PDF, Word, HTML, Markdown and text, each with its source sentence, plus contradictions between documents |
| Reason over OWL and RDFS | Materialised inferences and a derivation certificate that a verified checker accepts |
| Reason in full OWL 2 DL | Classification, consistency and satisfiability in Rust, with no JVM. On the 808 ORE 2015 files both reasoners finished, HermiT contradicted no subsumption or unsatisfiable class the engine reported |
| Find out why a class is unsatisfiable | The smallest sets of axioms responsible, the classes at the root of the problem and those that follow from them, plus a single-file HTML report |
| Use your own rules | Evaluation of your SWRL, RIF Core or Horn-table rules, with a verdict that records which rules were yours |
| Validate against SHACL | A report from an evaluator measured against the W3C test suite |
| Ask if something is satisfiable | A finite model, replayed and checked |
| Ask if something is inconsistent | A refutation when the engine can certify one, otherwise the engine's opinion, labelled as such |
| Retrieve a slice for RAG | Whether the slice still entails each claim, with one certificate per claim |
| Change an ontology in production | A plan, blast radius, risk score and locked IRIs, with tools to apply changes, monitor the ontology, detect drift and roll back |
| Load structured data | CSV, JSON, XML, YAML, XLSX, Parquet, PostgreSQL and DuckDB into RDF |
| Hand the problem to a prover | TPTP, CLIF, SMT-LIB and LADR from one translation, with a count of what it can't export |
| Use it from an AI assistant | An MCP server for Claude, Cursor and other clients |

### Run the checker yourself

Clone the repository to get the three files, then install the Lean 4 toolchain with [elan](https://github.com/leanprover/elan) to run the checker. We've trimmed the output below to the relevant fields.

```bash
$ cd lean && lake build            # builds the checkers, core Lean 4, no Mathlib
$ F=../tests/fixtures/horn

$ lake exe oo-horn check $F/builtin_rules.tsv $F/asserted.tsv $F/good.tsv
{"ok":true,"verdict":"entailed","theorem":"OOCert.entails_of_builtin_horn",
 "means":"every conclusion is true in every model of the asserted graph"}

$ lake exe oo-horn check $F/builtin_rules.tsv $F/asserted.tsv $F/bad_conclusion.tsv
{"ok":false}                        # one IRI in the conclusion changed. exit 1.

$ lake exe oo-horn check $F/user_rules.tsv $F/asserted.tsv $F/good.tsv
{"ok":true,"verdict":"entailed_under_supplied_rules","theorem":"OOCert.horn_certificate_sound"}
```

The third run makes the same inference as the first, but one rule is yours. The certificate can only treat that rule as an assumption, so the verdict changes.

```mermaid
flowchart LR
  E["Untrusted engine<br/>Rust, or the pure-Python one"] -->|certificate| C["Verified checker<br/>core Lean 4"]
  I["Isabelle/HOL<br/>independent second kernel"] -.->|same bytes| C
  C -->|built-in rules| A["entailed"]
  C -->|your rules| B["entailed_under_supplied_rules"]
  C -->|forged| X["refused, exit 1"]
```

### Run it on your own ontology

You can try this on a file you write yourself in about a minute. For the check, you'll need the `open-ontologies` binary and the `lean` folder from a clone of the repository.

```bash
mkdir -p /tmp/oo-demo && cd /tmp/oo-demo
cat > coffee.ttl <<'EOF'
@prefix ex:   <http://example.org/> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .

ex:Espresso rdfs:subClassOf ex:Coffee .
ex:Coffee   rdfs:subClassOf ex:Drink .
ex:myCup    a               ex:Espresso .
EOF

export OPEN_ONTOLOGIES_STORAGE_MODE=persistent          # in-memory by default, see below
open-ontologies --data-dir /tmp/oo-demo/store load coffee.ttl
open-ontologies --data-dir /tmp/oo-demo/store reason --profile rdfs --certificate /tmp/oo-demo/cert
```

The RDFS reasoner derives three triples from the ones you supplied. The cup is a Coffee, the cup is a Drink, and Espresso is a subclass of Drink. The checker reads the directory the run leaves behind.

```bash
cd open-ontologies/lean        # the lean folder of your clone
lake exe oo-cert /tmp/oo-demo/cert/asserted.tsv /tmp/oo-demo/cert/derivations.tsv
{"ok":true,"asserted":3,"derivations":3,"theorem":"OOCert.certificate_sound"}
```

Now keep the premises and forge one conclusion so it says the cup is a Beer.

```bash
mkdir -p /tmp/oo-demo/forged && cp /tmp/oo-demo/cert/* /tmp/oo-demo/forged/
sed -i '' 's|example.org/Drink>\t<http://example.org/myCup>|example.org/Beer>\t<http://example.org/myCup>|' \
  /tmp/oo-demo/forged/derivations.tsv     # GNU sed: drop the '' after -i
lake exe oo-cert /tmp/oo-demo/forged/asserted.tsv /tmp/oo-demo/forged/derivations.tsv
```

```json
{"ok":false,"asserted":3,"derivations":3,"first_rejected":2,"rule":"rdfs9",
 "conclusion":"<http://example.org/myCup> <...#type> <http://example.org/Beer>",
 "premises":["<http://example.org/myCup> <...#type> <http://example.org/Espresso>",
             "<http://example.org/Espresso> <...#subClassOf> <http://example.org/Drink>"]}
```

The checker rejects the forgery and exits with code 1. It gives you the line number, rule and premises so you can see why they don't support the conclusion.

### What the proof contains

The proof consists of two tab-separated files, 1.3 KB together for the run above. The first, `asserted.tsv`, contains your claims.

```
<ex:myCup>      <rdf:type>          <ex:Espresso>
<ex:Coffee>     <rdfs:subClassOf>   <ex:Drink>
<ex:Espresso>   <rdfs:subClassOf>   <ex:Coffee>
```

The second, `derivations.tsv`, records each derivation step on one line, with the rule, the conclusion and the premises it follows from.

```
rdfs9    <ex:myCup> <rdf:type> <ex:Coffee>              <ex:myCup> <rdf:type> <ex:Espresso>        <ex:Espresso> <rdfs:subClassOf> <ex:Coffee>
rdfs11   <ex:Espresso> <rdfs:subClassOf> <ex:Drink>     <ex:Espresso> <rdfs:subClassOf> <ex:Coffee> <ex:Coffee> <rdfs:subClassOf> <ex:Drink>
rdfs9    <ex:myCup> <rdf:type> <ex:Drink>               <ex:myCup> <rdf:type> <ex:Espresso>        <ex:Espresso> <rdfs:subClassOf> <ex:Drink>
```

Those two files are the whole proof. You can check it offline without a model or vendor. The checker verifies that each conclusion follows from the premises on its line and that each premise was either asserted or derived on an earlier line. Its soundness theorem is `OOCert.certificate_sound`.

### Who checks the certificate, and when

The certificate consists of ordinary files, and anyone with those files can check it. You can check it on every run, a reviewer can check it in CI and an auditor can check it months later. Another agent can check it before acting on a claim.

The engine and checker communicate only through files on disk. The engine streams nothing and never phones home. An auditor next year needs only the two files and a Lean build. They don't need a running copy of this software.

The certificate includes a digest, a value computed from the assertions the run made. We record it in `asserted.sha256` alongside the other two files. Anyone with the store can run `open-ontologies certificate-check` on the directory to recompute the digest from the store and see whether the two agree.

```bash
open-ontologies --data-dir /tmp/oo-demo/store certificate-check /tmp/oo-demo/cert
```

The digest ties a certificate to bytes. It tells you nothing about the state of the world. If the store changes and then changes back, the check gives the same answer. [Decision 0010](docs/decisions/0010-the-input-is-a-value-and-not-a-store.md) expresses this at the type level. We're still working on it.

The `reason` command writes its inferences into the store by default. If a subsequent check finds more triples than the certificate lists, it tells you the extra triples probably came from the inferences `reason` wrote into the store. It reports a different graph only when the store contains a triple the run didn't conclude.

The store is in memory unless you set `OPEN_ONTOLOGIES_STORAGE_MODE=persistent`. With the store in memory, if you run `load` and then run `reason` as a separate command, `reason` starts with an empty store and certifies nothing. The tool warns you, but it's easy to miss. Without `--data-dir`, the demo writes to `~/.open-ontologies` alongside your real work.

[docs/decisions](docs/decisions/) lists the rules behind these checks and what they caught.

### Three claims that used to be taken on trust

![Three claims, each checked against a real run of the engine](docs/assets/certified-claims.svg)

A crosswalk states how closely terms in two ontologies match. Until now, nothing checked that claim. The engine now reasons over each side separately, compares what each entails through the mapping and reports the tightest match type the evidence supports. If the entailments don't support an `exactMatch`, the report downgrades it and explains why. It also lists every term the crosswalk leaves out, all in valid SSSOM.

The check compares only the positions of terms in their respective hierarchies. It can't compare their meanings, so it can refute a match type but can never strengthen one. Two siblings under the same mapped parent can look identical. The report calls a missing parent a "gap" and leaves any row with nothing to compare uncertified.

`crosswalk-probe` runs a stricter check. It carries the translated claims into the target ontology and reasons again. If the target contradicts a claim the mapping brought in, that's a clash, and a person has to resolve it.

A single graph that says birds fly, penguins are birds and penguins don't fly is inconsistent. The engine will find a clash. In Open Ontologies, each context is a module that reasons independently. We treat a fact as true everywhere when k of the n modules entail it.

`oo-matcert` recomputes a matrix product from the definition and accepts it with a theorem, for integers only. Freivalds' check costs less but gives only a probability, so we report it as an opinion with its bound. For floating point, we report a tolerance because a proof over the real numbers says nothing about IEEE-754.

```bash
open-ontologies batch plan.json   # crosswalk-certify, crosswalk-probe, modules --threshold k, matcert
open-ontologies crosswalk-probe source.ttl target.ttl mapping.tsv   # exits 1 on a clash
```

### What the tool proves

| You ask | You get back | Checked against |
| --- | --- | --- |
| What does this OWL entail? | A derivation certificate | `OOCert.certificate_sound` |
| What follows under my own rules? | A certificate whose verdict says it depends on your rules | `OOCert.horn_certificate_sound` |
| Is this satisfiable? | A finite model | `Dl.satisfiable_of_checkModel` |
| Is the solver's model genuine? | The model, replayed | `Fol.satisfiable_of_check` |
| Is this inconsistent? | A refutation | `OOCert.refutation_sound` |
| Does this data fit the shapes? | A validation report | `Shacl.validate_spec` |
| Does a retrieval slice still support the answer? | A preservation result for each claim | `OOCert.certificate_sound` |

A retrieval slice needs to preserve the entailments you rely on. You don't need 100% coverage. A slice covering 99% of your data can drop a triple you need, while a 60% slice can preserve every claim that matters. The tool decides whether the slice still entails each claim and gives you one certificate per claim. [Decision 0007](docs/decisions/0007-a-slice-preserves-a-conclusion-or-it-does-not.md) explains why.

`onto_module_extract` computes a syntactic locality module over a signature, the set of terms you're interested in. The module is a subset of the ontology that preserves all the full ontology's entailments over those terms. This is a theorem of Cuenca Grau et al. (JAIR 31, 2008). There's no machine check of it in [lean/](lean/).

The report lists every conclusion over the signature that the module misses. For the pizza ontology, the module contained 238 of 1,345 axioms. The run found 2,583 differences, none of them lost conclusions.

`onto_conservative_check` uses the same machinery to check whether adding axioms is conservative, meaning it leaves all consequences over the ontology's existing names unchanged. [Decision 0011](docs/decisions/0011-a-module-carries-a-theorem-and-a-slice-carries-a-measurement.md) gives the details.

### Other ways to install

The Docker image is available only for linux/amd64, so it runs under emulation on Apple silicon Macs. Keep the `-i` flag because the server communicates over stdin/stdout. Mount a folder if you want the server to see your files.

```bash
docker run --rm -i --platform linux/amd64 -v "$PWD:/work" -w /work ghcr.io/fabio-rovai/open-ontologies:latest serve
```

Building from source requires Rust 1.89 or later. Clone the repository and build it.

```bash
git clone https://github.com/fabio-rovai/open-ontologies.git && cd open-ontologies
cargo build --release --features embeddings,plugins,sql
```

The Python package `open-ontologies-lite` on PyPI provides a lighter bridge to the Oxigraph engine and includes an MCP server. You don't need Rust installed.

```bash
pip install open-ontologies-lite
```

`serve` starts an MCP server that speaks JSON-RPC over stdin and stdout. In a terminal it looks as though it's hung because it's waiting for a client. Use the other commands to work from a terminal.

### Connect other clients

For Claude Desktop on macOS, add the following block to `~/Library/Application Support/Claude/claude_desktop_config.json`, then restart Claude Desktop.

```json
{
  "mcpServers": {
    "open-ontologies": {
      "command": "/usr/local/bin/open-ontologies",
      "args": ["serve"]
    }
  }
}
```

For Cursor, Windsurf, Zed and VS Code, see [docs/quickstart.md](docs/quickstart.md).

## Stars

<a href="https://star-history.com/#fabio-rovai/open-ontologies&Date">
  <img src="https://api.star-history.com/svg?repos=fabio-rovai/open-ontologies&type=Date" alt="Star history" width="600">
</a>
