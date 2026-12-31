<!-- mcp-name: io.github.fabio-rovai/open-ontologies -->

<p align="center">
  <img src="docs/assets/pixel-intro.webp" alt="Open Ontologies" width="480">
</p>

<h1 align="center">Open Ontologies</h1>

<p align="center">
  <strong>Open Ontologies reads your documents into a knowledge graph your AI agent can trust.</strong><br>
  Every fact in the graph retains its sentence from the original document, and if there are two documents that disagree on a fact, you will see both.<br>
  It is a single binary in Rust, released under the MIT licence. You can use it from Claude Code, Claude Desktop, Cursor or the command line.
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

This is a simple installation process. You will need to download a single file for your operating system (macOS, Linux or Windows), and that is it.

```bash
# macOS (Apple silicon or Intel)
curl -L -o open-ontologies "https://github.com/fabio-rovai/open-ontologies/releases/latest/download/open-ontologies-$(uname -m | sed s/arm64/aarch64/)-apple-darwin"
chmod +x open-ontologies && sudo mv open-ontologies /usr/local/bin/

# Linux (x86_64)
curl -L -o open-ontologies https://github.com/fabio-rovai/open-ontologies/releases/latest/download/open-ontologies-x86_64-unknown-linux-gnu
chmod +x open-ontologies && sudo mv open-ontologies /usr/local/bin/
```

In order to install Open Ontologies on Windows, download `open-ontologies-x86_64-pc-windows-msvc.exe` from the latest release (see [docs/windows.md](docs/windows.md) for details). Docker, building from source and the Python package are covered further down, in the section for ontology engineers.

## Read your own documents

This is a simple tool that you point at a folder of PDFs, Word files, web pages, Markdown or text. We keep a fact only when its sentence is really in the document, and we store that sentence with the fact.

### From Claude Code, with no key

You don't need an API key in Claude Code because your own agent reads the information. To use the server, add it with the command below, then ask Claude to read a folder and list the contradictions.

```bash
claude mcp add --transport stdio open-ontologies -- open-ontologies serve
```

```text
Read the documents in ./docs with open-ontologies and list any contradictions.
```

The agent reads the text and proposes the facts. The engine checks each quote against the document and saves only the fact that it can verify, and drops any fact whose quote it cannot find in the document. For Claude Desktop, Cursor and other clients, see [docs/quickstart.md](docs/quickstart.md).

### From the command line

To use it from the command line, you will need a model to read with. You can use any OpenAI-compatible endpoint (like OpenAI, a local Ollama, or your own server). You set the address and the model name, then run `read` on a folder.

```bash
export ONTO_LLM_BASE_URL=http://localhost:11434/v1   # a local Ollama; leave it unset to use OPENAI_API_KEY
export ONTO_LLM_MODEL=qwen2.5:14b                     # any model your endpoint serves
open-ontologies read ./docs
```

The output below was printed on the five sample documents in `tests/fixtures/documents-heldout`. The progress lines, the list of documents and the store path are left out.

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

The `read` command prints a short summary first, and then lists each contradiction between documents, with the sentence from each, what it treated as the same, and the facts we dropped and why.

## What next

- After a `read`, run `open-ontologies conflicts` any time to see the contradictions again.
- You can use your own schema with the `--ontology` option. We will only keep the facts that use its terms.
- In order to save the graph to a file that any RDF tool can open, simply add `--out graph.ttl` to the command.
- In Claude Code, once the graph is in the store, you can ask your agent questions about it in the same session, and it will query the store for you.
- This engine also validates, reasons, and makes plans for changes to ontologies. Please see [docs/tool-reference.md](docs/tool-reference.md) for a comprehensive list of all the tools.

## Why you can trust it

First, the graph is plain [RDF](https://www.w3.org/RDF/), the web standard for linked data, which means that any tool can read it. Second, you can add a schema in [OWL](https://www.w3.org/OWL/) or rules in [SHACL](https://www.w3.org/TR/shacl/), and the engine holds the facts to them. Third, the reasoner provides a certificate for each conclusion, and a separate checker, proved in Lean 4, checks it, so you don't have to trust the engine.

## For ontology engineers

The rest of this page is for those of you who already work with ontologies. It gives a brief overview of the reasoner, its certificates and how you can check them.

<p align="center">
  <a href="docs/assets/knowledge-graph.svg"><img src="https://raw.githubusercontent.com/fabio-rovai/open-ontologies/main/docs/assets/knowledge-graph.svg" alt="An animation of ies-core.ttl. A person asserts the grey edges, the engine derives the green ones, and Lean 4 checks the single certificate that covers them all. Four provers then read the same clauses, and what they report is treated as opinion. A forged line shows up in red and the checker refuses it. Last, a question that doesn't make sense for this file is rejected before it's asked." width="100%"></a>
</p>

### See the engine at work

<p align="center">
  <img src="https://raw.githubusercontent.com/fabio-rovai/open-ontologies/main/docs/assets/demo-certify.svg" alt="A terminal runs the Lean certificate checker while a supplier graph lights up beside it: three asserted edges in grey, three derived edges in green that the checker accepts, then one conclusion forged and the same checker refusing it in red" width="940">
</p>

In the demo, three triples go in and three go out. A person asserts only that `ex:Northwind` is in a sanctioned jurisdiction, and the engine derives that it needs enhanced due diligence. Anyone can check the derivation without trusting the engine, the model that wrote the ontology, or the person who made the assertion.

At the end of the demo, someone forges the conclusion and keeps the premises. The checker rejects it and names the rule. The terminal shows real `oo-horn` output for [`tests/fixtures/horn/supplier/`](tests/fixtures/horn/supplier), and a test fails if the animation and the checker disagree.

### With a proof and without one

An ordinary reasoner would give you the same answer. We give you a certificate with the names of the rules and premises, and a checker that shares no code with the engine. If the engine has a bug or someone edits the output, the checker will reject the answer, exit with 1 and name the line and the rule.

When the tool responds that something is unsatisfiable, there is no guarantee that the answer is correct, and the tool says so. If one of the rules is yours, the verdict will say that it depends on your rule, and a test checks that it does. Anything that the tool measures is labelled as "measured", and a prover's opinion will never be labelled as if the checker had accepted it.

### What the tool does

| Capability | What you get |
| --- | --- |
| Read documents | Facts from PDF, Word, HTML, Markdown and text, each with the sentence it came from, and the contradictions between documents |
| Reason over OWL and RDFS | Materialised inferences and a derivation certificate that a verified checker accepts |
| Reason in full OWL 2 DL | Classification, consistency and satisfiability in Rust, with no JVM. On the 808 ORE 2015 files that it and HermiT both finished, no subsumption or unsatisfiable class that HermiT contradicts |
| Find out why a class is unsatisfiable | The smallest sets of axioms that cause it, which classes are the root cause and which follow from them, and a one-file HTML report |
| Use your own rules | Your SWRL, RIF Core or Horn-table rules are evaluated, and the verdict records that they were yours |
| Validate against SHACL | A report from an evaluator measured against the W3C test suite |
| Ask if something is satisfiable | A finite model that has been replayed and checked |
| Ask if something is inconsistent | A refutation when one can be certified, otherwise the engine's opinion, labelled as one |
| Retrieve a slice for RAG | Whether the slice still entails each claim, one certificate per claim |
| Change an ontology in production | Plan, blast radius, risk score, locked IRIs, apply, monitor, drift, rollback |
| Load structured data | CSV, JSON, XML, YAML, XLSX, Parquet, PostgreSQL and DuckDB into RDF |
| Hand the problem to a prover | TPTP, CLIF, SMT-LIB and LADR from one translation, with a count of what it can't export |
| Use it from an AI assistant | An MCP server for Claude, Cursor and other clients |

### Run the checker yourself

The three files are in the repository. You will need to clone the repository and install the Lean 4 toolchain (with [elan](https://github.com/leanprover/elan)), and you'll be able to run the checker. The output below has been cut down to the fields that are relevant.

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

The third run makes the same inference as the first run, but one of its rules is yours, so the certificate can only treat that rule as an assumption, which is why the certificate's verdict is different.

```mermaid
flowchart LR
  E["Untrusted engine<br/>Rust, or the pure-Python one"] -->|certificate| C["Verified checker<br/>core Lean 4"]
  I["Isabelle/HOL<br/>independent second kernel"] -.->|same bytes| C
  C -->|built-in rules| A["entailed"]
  C -->|your rules| B["entailed_under_supplied_rules"]
  C -->|forged| X["refused, exit 1"]
```

### Run it on your own ontology

Give it a try on a file you write yourself (it will take about a minute). You'll need the `open-ontologies` binary and the `lean` folder of a clone for the check.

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

This is a simple example of how RDFS reasoners can derive triples from a given set of triples. The triples that come out are: the cup is a Coffee, the cup is a Drink, and Espresso is a subclass of Drink. The directory the run leaves behind is the same directory that the checker reads.

```bash
cd open-ontologies/lean        # the lean folder of your clone
lake exe oo-cert /tmp/oo-demo/cert/asserted.tsv /tmp/oo-demo/cert/derivations.tsv
{"ok":true,"asserted":3,"derivations":3,"theorem":"OOCert.certificate_sound"}
```

Now lie to the checker by keeping the premises and forging one conclusion, so that it says the cup is a Beer.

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

The checker is not pleased with the forgery. It exits with code 1 and gives the number of the bad line, the rule and the premises, so you can see that they do not support the conclusion.

### What the proof contains

The proof is two tab separated files, 1.3 KB together for the run above. The first file, `asserted.tsv`, contains your claims.

```
<ex:myCup>      <rdf:type>          <ex:Espresso>
<ex:Coffee>     <rdfs:subClassOf>   <ex:Drink>
<ex:Espresso>   <rdfs:subClassOf>   <ex:Coffee>
```

The second file, `derivations.tsv`, contains one line for each step in the derivation process, showing the rule, the conclusion, and the premises that led to the conclusion.

```
rdfs9    <ex:myCup> <rdf:type> <ex:Coffee>              <ex:myCup> <rdf:type> <ex:Espresso>        <ex:Espresso> <rdfs:subClassOf> <ex:Coffee>
rdfs11   <ex:Espresso> <rdfs:subClassOf> <ex:Drink>     <ex:Espresso> <rdfs:subClassOf> <ex:Coffee> <ex:Coffee> <rdfs:subClassOf> <ex:Drink>
rdfs9    <ex:myCup> <rdf:type> <ex:Drink>               <ex:myCup> <rdf:type> <ex:Espresso>        <ex:Espresso> <rdfs:subClassOf> <ex:Drink>
```

This is the whole proof. You can check it offline with no model or vendor. The checker reads the proof line by line, and checks that each conclusion is derived from the premises on its line, and that each premise is either from an earlier line or was asserted. The checker has a soundness theorem, `OOCert.certificate_sound`.

### Who checks the certificate, and when

The certificate is just a file, so whoever has it can check it. You can be the one checking it at each run, a reviewer in CI, an auditor months later, or another agent before it acts on a claim.

The engine streams nothing and never phones home, and the engine and the checker only meet through files on disk. An auditor next year will need the two files and a Lean build, not a running copy of this software.

This certificate contains a digest of the assertions made by the run. The digest is recorded in `asserted.sha256`, next to the other two files. Anyone with the store can run `open-ontologies certificate-check` on the directory. This will compute the same digest from the store and report whether the two agree.

```bash
open-ontologies --data-dir /tmp/oo-demo/store certificate-check /tmp/oo-demo/cert
```

The digest is a way to tie a certificate to bytes, not a state of the world. If a store changes and then changes back, it will still have the same answer. [Decision 0010](docs/decisions/0010-the-input-is-a-value-and-not-a-store.md) is the type level version of this. We are still working on this.

The `reason` command writes its inferences into the store by default. If a check then finds more triples than the certificate lists, it will report that as the likely cause. It only calls it a different graph when the store holds a triple the run did not conclude.

In the absence of a specified storage mode, data is stored in memory, unless you set `OPEN_ONTOLOGIES_STORAGE_MODE=persistent`. If you run a load and then a separate reason, you will begin from an empty store and certify nothing. The tool will notify you of this, but the warning is easily overlooked. Without the `--data-dir` option, the demo will write to `~/.open-ontologies`, next to your real work.

[docs/decisions](docs/decisions/) lists the rules behind this and what it caught.

### Three claims that used to be taken on trust

![Three claims, each checked against a real run of the engine](docs/assets/certified-claims.svg)

A crosswalk states a match type, and nothing used to check it. The engine reasons over each side separately, compares what each side entails through the mapping, and reports the tightest match type the evidence supports. If the entailments do not support an `exactMatch`, the report downgrades it with a reason and lists every term that the crosswalk leaves out, in valid SSSOM.

The check only compares the position of two terms in their respective hierarchies, not the meaning of those terms. This means that it can do a good job of refuting a match type, but can never make a match type stronger. You may notice that two sibling terms under the same mapped parent look identical. The missing parent is referred to as a "gap" and a row with nothing to compare is not certified.

`crosswalk-probe` is a more stringent procedure. It carries the translated claims into the target ontology and reasons again. A clash is when the target contradicts something that the mapping brought in, and a person has to resolve it.

If one graph says birds fly, penguins are birds, and penguins do not fly, then the graph is inconsistent and the engine will find a clash. In this tool, each context is a module that reasons on its own. A fact is considered to be true everywhere when k of the n modules entail it.

`oo-matcert` is a system that recomputes a matrix product from the definition and accepts it with a theorem, for integers only. Freivalds' check is a cheaper alternative, but it only gives a probability, so it is reported as an opinion with its bound. Floating point reports a tolerance, because a proof over the real numbers says nothing about IEEE-754.

```bash
open-ontologies batch plan.json   # crosswalk-certify, crosswalk-probe, modules --threshold k, matcert
open-ontologies crosswalk-probe source.ttl target.ttl mapping.tsv   # exits 1 on a clash
```

### What the tool proves

| You ask | You get back | Checked against |
| --- | --- | --- |
| What does this OWL entail | A derivation certificate | `OOCert.certificate_sound` |
| What follows under my own rules | A certificate whose verdict says it depends on your rules | `OOCert.horn_certificate_sound` |
| Is this satisfiable | A finite model | `Dl.satisfiable_of_checkModel` |
| Is the solver's model genuine | The model, replayed | `Fol.satisfiable_of_check` |
| Is this inconsistent | A refutation | `OOCert.refutation_sound` |
| Does this data fit the shapes | A validation report | `Shacl.validate_spec` |
| Does a retrieval slice still support the answer | A preservation result for each claim | `OOCert.certificate_sound` |

The aim of a retrieval slice should be not to have 100% coverage, but rather to have enough of a slice to retrieve the information that you need. If you have a retrieval slice that covers 99% of your data, you may lose one of the triples that you need, but a smaller slice of 60% can keep all of the claims that matter. What you want is entailment preservation. For these slices the tool decides it, with one certificate per claim, and [Decision 0007](docs/decisions/0007-a-slice-preserves-a-conclusion-or-it-does-not.md) explains why.

The `onto_module_extract` function computes a syntactic locality module over a signature. The locality module is a subset of the full ontology that preserves all the entailments of the full ontology over those terms. This is a theorem of Cuenca Grau et al. (JAIR 31, 2008), and there is no machine check of it in [lean/](lean/).

The report lists all the conclusions over the signature that this module misses. This module is 238 of 1,345 axioms in the pizza ontology. The run found 2,583 differences, and none of the differences are lost conclusions.

`onto_conservative_check` uses the same machinery to answer one question: does adding these axioms change any consequence over the names the ontology already used? [Decision 0011](docs/decisions/0011-a-module-carries-a-theorem-and-a-slice-carries-a-measurement.md) has the details.

### Other ways to install

This image is only available for linux/amd64, so on a Mac with an Apple silicon processor it runs through emulation. You'll need to keep the `-i` flag, because the server will communicate with you via stdin/stdout, and you'll need to mount a folder if you want it to see your files.

```bash
docker run --rm -i --platform linux/amd64 -v "$PWD:/work" -w /work ghcr.io/fabio-rovai/open-ontologies:latest serve
```

In order to build from source you will need Rust 1.89 or later. Clone the repository and build it.

```bash
git clone https://github.com/fabio-rovai/open-ontologies.git && cd open-ontologies
cargo build --release --features embeddings,plugins,sql
```

The Python package `open-ontologies-lite` on PyPI is a lighter bridge to the Oxigraph engine with an MCP server included. It is not necessary to have Rust installed.

```bash
pip install open-ontologies-lite
```

`serve` starts an MCP server that runs as a JSON-RPC server over stdin and stdout. Started in a terminal, it will appear to be hung, because it is waiting for a client to do something. You can use the other commands to work from a terminal.

### Connect other clients

To use Claude Desktop on macOS, you will need to add the following block to `~/Library/Application Support/Claude/claude_desktop_config.json` and then restart Claude Desktop.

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
