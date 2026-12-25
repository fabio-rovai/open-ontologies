<!-- mcp-name: io.github.fabio-rovai/open-ontologies -->

<p align="center">
  <img src="docs/assets/pixel-intro.webp" alt="Open Ontologies" width="480">
</p>

<h1 align="center">Open Ontologies</h1>

<p align="center">
  <strong>Open Ontologies lets you plan a change to a production ontology and see every consequence before you apply it.<br>
  Then you can give the reviewer a proof they can check without having to trust you.</strong><br>
  Open Ontologies is written in Rust and ships as a single binary.
</p>

<p align="center">
  <a href="https://tesseractsemantics.com"><strong>tesseractsemantics.com</strong></a>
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
  <strong>English</strong> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.ko.md">한국어</a> · <a href="README.ar.md">العربية</a>
</p>

<p align="center">
  <a href="https://tesseractsemantics.com"><b>Need enterprise support? tesseractsemantics.com</b></a><br>
  <sub>The engine is MIT licensed and will stay MIT. The platform is the hosted version of the engine.</sub>
</p>

---

<p align="center">
  <a href="docs/assets/knowledge-graph.svg"><img src="https://raw.githubusercontent.com/fabio-rovai/open-ontologies/main/docs/assets/knowledge-graph.svg" alt="An animation of ies-core.ttl. A person asserts the grey edges, the engine derives the green ones, and Lean 4 checks the single certificate that covers them all. Four provers then read the same clauses, and what they report is treated as opinion. A forged line shows up in red and the checker refuses it. Last, a question that doesn't make sense for this file is rejected before it's asked." width="100%"></a>
</p>

## See the engine at work

<p align="center">
  <img src="https://raw.githubusercontent.com/fabio-rovai/open-ontologies/main/docs/assets/demo-certify.svg" alt="A terminal runs the Lean certificate checker while a supplier graph lights up beside it: three asserted edges in grey, three derived edges in green that the checker accepts, then one conclusion forged and the same checker refusing it in red" width="940">
</p>

In the demo, three triples go in, and three come out. A person asserts only that
`ex:Northwind` is in a sanctioned jurisdiction. The engine *derives* that it
needs enhanced due diligence. Someone else can check the derivation without
having to trust you, this engine, or the model that wrote the ontology.

In the last few seconds, someone forges one conclusion and leaves the two
premises exactly as they were. The same checker rejects it and names the rule.
Every line in that terminal is what `oo-horn` printed for the fixtures in
[`tests/fixtures/horn/supplier/`](tests/fixtures/horn/supplier), and a test
reruns it and fails if the animation and the checker ever disagree.

## With a proof and without one

| | An ordinary reasoner | Open Ontologies |
| --- | --- | --- |
| The answer | `Northwind needs enhanced due diligence` | the same answer |
| Why the answer holds | "the reasoner says so" | a certificate that names each rule and each premise |
| Who can check the answer | another implementation might agree, and some reasoners explain their answers, but neither can go through a verified checker | anyone, using a checker that shares no code with the engine |
| If the engine has a bug | a second implementation may disagree, which only tells you that one of the two is wrong | the checker rejects the answer, exit 1 |
| If someone edits the output | there's no way to spot the edit | the checker rejects it and names the line and the rule |
| If you wrote one of the rules yourself | the report looks the same | the verdict changes, and a test checks that it does |
| What an auditor gets | a screenshot | a file they can check again themselves |
| Guarantee on an unsatisfiability answer | asserted | **none, and the tool says so** |

Everything the tool measured is labelled as measured. A prover's opinion is
never labelled as if the checker had accepted it. See [what the tool proves, and
what it doesn't](#what-the-tool-proves).

## What the tool does

| Capability | What you get |
| --- | --- |
| Reason over OWL and RDFS | Materialised inferences and a derivation certificate that a verified checker accepts |
| Use your own rules | Your SWRL, RIF Core or Horn-table rules are evaluated, and the verdict records that they were yours |
| Validate against SHACL | A report from an evaluator measured against the W3C test suite |
| Ask if something is satisfiable | A finite model that has been replayed and checked, instead of a bare yes |
| Ask if something is inconsistent | A refutation when one can be certified. Otherwise, an opinion from the engine, labelled as one |
| Retrieve a slice for RAG | Entailment preservation for each claim, because 99% coverage can still lose the one triple that mattered |
| Change an ontology in production | Plan, blast radius, risk score, locked IRIs, apply, monitor, drift, rollback |
| Load real data | CSV, JSON, XML, YAML, XLSX, Parquet, PostgreSQL and DuckDB into RDF |
| Hand the problem to a prover | TPTP, CLIF, SMT-LIB and LADR from one translation, and the tool names and counts whatever it can't export |
| Use it from an AI assistant | An MCP server, so Claude or Cursor can drive all of it from a chat |

## Run the checker yourself

The three files are in the repository. The output below is trimmed to the fields
that matter.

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

The third run does the same inference as the first run. You wrote one of the
rules, so the certificate can only carry that rule as an assumption, not as a
fact. That is why the verdict changes, and a test fails if it ever stops
changing.

```mermaid
flowchart LR
  E["Untrusted engine<br/>Rust, or the pure-Python one"] -->|certificate| C["Verified checker<br/>core Lean 4"]
  I["Isabelle/HOL<br/>independent second kernel"] -.->|same bytes| C
  C -->|built-in rules| A["entailed"]
  C -->|your rules| B["entailed_under_supplied_rules"]
  C -->|forged| X["refused, exit 1"]
```

## Run it on your own ontology

Those fixtures ship with the repository. Now try the same thing on a file you
write yourself. It takes about a minute.

```bash
mkdir /tmp/oo-demo && cd /tmp/oo-demo
cat > coffee.ttl <<'EOF'
@prefix ex:   <http://example.org/> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .

ex:Espresso rdfs:subClassOf ex:Coffee .
ex:Coffee   rdfs:subClassOf ex:Drink .
ex:myCup    a               ex:Espresso .
EOF

export OPEN_ONTOLOGIES_STORAGE_MODE=persistent          # in-memory by default, see below
open-ontologies --data-dir /tmp/oo-demo/store load coffee.ttl
open-ontologies --data-dir /tmp/oo-demo/store reason --profile rdfs --certificate ./cert
```

Three triples go in and three come out: the cup is a Coffee, the cup is a Drink,
and Espresso is a subclass of Drink. Any RDFS reasoner can do that much. What is
different is the directory that the run leaves behind.

```bash
lake exe oo-cert /tmp/oo-demo/cert/asserted.tsv /tmp/oo-demo/cert/derivations.tsv
{"ok":true,"asserted":3,"derivations":3,"theorem":"OOCert.certificate_sound"}
```

Now lie to the checker. Keep the premises and forge one conclusion, so that it
says the cup is a Beer:

```bash
cp -r /tmp/oo-demo/cert /tmp/oo-demo/forged
sed -i '' 's|example.org/Drink>\t<http://example.org/myCup>|example.org/Beer>\t<http://example.org/myCup>|' \
  /tmp/oo-demo/forged/derivations.tsv     # GNU sed: drop the '' after -i
lake exe oo-cert /tmp/oo-demo/forged/asserted.tsv /tmp/oo-demo/forged/derivations.tsv
```

```json
{"ok":false,"asserted":3,"derivations":3,"first_rejected":2,"rule":"rdfs9",
 "conclusion":"<http://example.org/myCup> <...#type> <http://example.org/Beer>",
 "premises":["<http://example.org/myCup> <...#type> <http://example.org/Coffee>",
             "<http://example.org/Coffee> <...#subClassOf> <http://example.org/Drink>"]}
```

The checker exits with code 1 and gives the number of the bad line. It also
names the rule and shows the premises, so you can see for yourself that they do
not support the conclusion.

### What the proof contains

The proof is two tab-separated files, 1.3 KB in total for the run above. The
first one, `asserted.tsv`, contains your claims:

```
<ex:myCup>      <rdf:type>          <ex:Espresso>
<ex:Coffee>     <rdfs:subClassOf>   <ex:Drink>
<ex:Espresso>   <rdfs:subClassOf>   <ex:Coffee>
```

The second file, `derivations.tsv`, contains one line per step: the rule, then
the conclusion, then the premises it came from.

```
rdfs9    <ex:myCup> <rdf:type> <ex:Coffee>              <ex:myCup> <rdf:type> <ex:Espresso>        <ex:Espresso> <rdfs:subClassOf> <ex:Coffee>
rdfs11   <ex:Espresso> <rdfs:subClassOf> <ex:Drink>     <ex:Espresso> <rdfs:subClassOf> <ex:Coffee> <ex:Coffee> <rdfs:subClassOf> <ex:Drink>
rdfs9    <ex:myCup> <rdf:type> <ex:Drink>               <ex:myCup> <rdf:type> <ex:Coffee>          <ex:Coffee> <rdfs:subClassOf> <ex:Drink>
```

That is the whole proof. You can check it offline, and no model or vendor is
involved.

This checker reads each line and derives the conclusion again from that line's
premises, under the rule the line names. It checks that each premise was either
asserted or concluded by an **earlier** line. Anybody can write a checker like
that. This one has a soundness theorem.

### Who checks the certificate, and when

The certificate is a file. Whoever holds it can check it whenever they like.

| Who | When | What they run |
| --- | --- | --- |
| You, in the loop | at each run, before you trust an answer | `lake exe oo-cert`, next to the reasoner |
| A reviewer | when a change lands | the same command in CI, on the artefact the run produced |
| An auditor, months later | long after the engine moved on | the same command, on the archived files |
| Another agent | when it gets a claim from an agent it doesn't trust | the same command, before it acts on the claim |

This tool streams nothing and never phones home. The engine and the checker only
meet through files on disk, and there is no protocol between them. This is what
makes the last two rows possible. An auditor checking a claim next year needs
the two files and a Lean build, not a running copy of this software.

The certificate also records a digest of the assertions the run used, in
`asserted.sha256` next to the other two files. Anyone with the store can run
`certificate-check <dir>`. It reads the digest from the file, computes the same
digest from the store, and reports whether the two agree.

The answer is limited, and the command says so. A digest ties a certificate to
bytes, not to a state of the world. A store that changes and then changes back
gives the same answer. The type-level version of this is [decision
0010](docs/decisions/0010-the-input-is-a-value-and-not-a-store.md), and that
work is still open.

One case is worth explaining because you will run into it. By default the
`reason` command writes its inferences into the store, so a check after such a
run will find more triples than the certificate lists. The report will give that
as the reason, and only say *different graph* when the store holds a triple that
the run did not conclude.

Two defaults can trip you up. Storage is in memory unless you set
`OPEN_ONTOLOGIES_STORAGE_MODE=persistent`. A `load` followed by a `reason`
starts from an empty store and certifies nothing. The tool warns you, but the
warning is easy to miss.

`--data-dir` is a flag rather than an environment variable, so a demo run
without it writes into `~/.open-ontologies`, right next to your real work.

The rules behind all this are not easy to follow, but the effort is worth it.
[docs/decisions](docs/decisions/) lists each rule and what it caught.

## Three claims that used to be taken on trust

![Three claims, each checked against a real run of the engine](docs/assets/certified-claims.svg)

A crosswalk states a match type, and nothing used to check it. The engine now
reasons over each side separately, compares what each side entails through the
mapping, and reports the tightest match type the evidence supports.

When the entailments do not support an `exactMatch`, the report downgrades it
and provides a reason. The report also lists every term that the crosswalk
leaves out. The output is valid SSSOM, so your existing tools can read it.

The check is a comparison of where two terms sit in their hierarchies. It does
not understand what the terms mean, only where they sit, so two sibling terms
under the same mapped parent will look identical to it. This is why it can
refute a match type but never make one stronger. A missing parent is named as a
gap. A row with nothing to compare is not certified.

There is also a stricter test than a downgrade. The engine carries the
translated claims into the target ontology and reasons again. If that produces a
clash, the target contradicts something the mapping brought in, and a person has
to resolve it. The command is called `crosswalk-probe`.

Contexts can disagree. Birds fly, penguins are birds, and penguins do not fly,
so a single graph that holds all three is inconsistent, and this engine finds
the clash. Instead each module reasons on its own, and a fact counts as true
everywhere when k of the n modules entail it.

Numeric results can carry a certificate too. `oo-matcert` recomputes the matrix
product from the definition and prints `MatCert.mul_of_check` when it accepts.
This guarantee holds only for integers.

Freivalds' check is cheaper but only gives a probability. It is reported as an
opinion with its bound printed. Floating point reports a tolerance, because a
proof over the real numbers says nothing about IEEE-754.

```bash
open-ontologies batch plan.json   # crosswalk-certify, crosswalk-probe, modules --threshold k, matcert
open-ontologies crosswalk-probe source.ttl target.ttl mapping.tsv   # exits 1 on a clash
```

## What the tool proves

| You ask | You get back | Checked against |
| --- | --- | --- |
| What does this OWL entail | A derivation certificate | `OOCert.certificate_sound` |
| What follows under my own rules | A certificate whose verdict says it depends on your rules | `OOCert.horn_certificate_sound` |
| Is this satisfiable | A finite model | `Dl.satisfiable_of_checkModel` |
| Is the solver's model genuine | The model, replayed | `Fol.satisfiable_of_check` |
| Is this inconsistent | A refutation | `OOCert.refutation_sound` |
| Does this data fit the shapes | A validation report | `Shacl.validate_spec` |
| Does a retrieval slice still support the answer | A preservation result for each claim | `OOCert.certificate_sound` |

A retrieval slice with 99% coverage can lose the one triple an answer needs. A
slice with 60% coverage can keep every claim that matters. Coverage is only a
proxy, and it goes up whenever the slice gets bigger.

So, a retriever tuned on coverage learns to fetch more triples, which is not the
same as fetching the right ones. Entailment preservation is the property you
want, and for these slices the tool can decide it and gives one certificate per
claim. [Decision
0007](docs/decisions/0007-a-slice-preserves-a-conclusion-or-it-does-not.md)
explains why.

Measuring the loss is the second best answer. The best answer is a subset that
cannot lose anything. `onto_module_extract` computes one: a syntactic locality
module over a signature.

Every entailment of the full ontology over those terms is also an entailment of
the subset.

That guarantee is a theorem of Cuenca Grau, Horrocks, Kazakov and Sattler (JAIR
31, 2008). This tool cites it, and we do not have a machine check for this
guarantee. Also, there is no file in [lean/](lean/) that deals with locality,
and the report says so.

So the report does not point to a theorem that has been proved in this project.
Instead it reasons over the ontology and the module and then lists all the
conclusions over the signature that the module misses. On the pizza ontology in
this repository, the module is 238 of 1,345 axioms.

That run found 2,583 differences, and none of them was a lost conclusion.
`onto_conservative_check` applies the same machinery to the ontology lifecycle
and answers one question: does adding these axioms change any consequence over
the names the ontology already used? [Decision
0011](docs/decisions/0011-a-module-carries-a-theorem-and-a-slice-carries-a-measurement.md)
has the details.

## Install

```bash
# macOS (Apple Silicon)
curl -LO https://github.com/fabio-rovai/open-ontologies/releases/latest/download/open-ontologies-aarch64-apple-darwin
chmod +x open-ontologies-aarch64-apple-darwin && mv open-ontologies-aarch64-apple-darwin /usr/local/bin/open-ontologies

# Linux (x86_64)
curl -LO https://github.com/fabio-rovai/open-ontologies/releases/latest/download/open-ontologies-x86_64-unknown-linux-gnu
chmod +x open-ontologies-x86_64-unknown-linux-gnu && mv open-ontologies-x86_64-unknown-linux-gnu /usr/local/bin/open-ontologies

# Docker
docker pull ghcr.io/fabio-rovai/open-ontologies:latest

# From source (Rust 1.89+)
cargo build --release --features embeddings,plugins,sql
```

For Intel macOS, native Windows and other systems, see
[docs/quickstart.md](docs/quickstart.md) and [docs/windows.md](docs/windows.md).

The Docker image is for linux/amd64 only. If you are on a Mac with Apple silicon,
you will need to run it under emulation:
`docker run --rm -i --platform linux/amd64 ghcr.io/fabio-rovai/open-ontologies:latest`.

The `serve` command starts an MCP server that speaks JSON-RPC over stdin and
stdout. Once started, it appears as if it has hung because it is waiting for a
client. This is as expected. From a terminal, use the CLI subcommands, for
example `open-ontologies validate <file.ttl>`.

## Connect to Claude

For Claude Code, run this from your project directory.

```bash
claude mcp add --transport stdio open-ontologies -- open-ontologies serve
```

For Claude Desktop on macOS, add this block to
`~/Library/Application Support/Claude/claude_desktop_config.json`.

```json
{
  "mcpServers": {
    "open-ontologies": {
      "command": "/path/to/open-ontologies",
      "args": ["serve"]
    }
  }
}
```

Restart Claude Desktop to load the `onto_*` tools. For Cursor, Windsurf, Zed and
VS Code, see [docs/quickstart.md](docs/quickstart.md).

## Stars

<a href="https://star-history.com/#fabio-rovai/open-ontologies&Date">
  <img src="https://api.star-history.com/svg?repos=fabio-rovai/open-ontologies&type=Date" alt="Star history" width="600">
</a>
