# Quickstart

Get from zero to a validated, queryable ontology in under 2 minutes.

## Install

```bash
# macOS (Apple silicon or Intel)
curl -L -o open-ontologies "https://github.com/fabio-rovai/open-ontologies/releases/latest/download/open-ontologies-$(uname -m | sed s/arm64/aarch64/)-apple-darwin"
chmod +x open-ontologies && sudo mv open-ontologies /usr/local/bin/

# Linux (x86_64)
curl -L -o open-ontologies https://github.com/fabio-rovai/open-ontologies/releases/latest/download/open-ontologies-x86_64-unknown-linux-gnu
chmod +x open-ontologies && sudo mv open-ontologies /usr/local/bin/

# Windows: download open-ontologies-x86_64-pc-windows-msvc.exe from the latest release, see windows.md
```

You do not need `open-ontologies init` to start the tool. It will create your `~/.open-ontologies` with a database and a default config. On the release binaries it will also download a 448 MB embedding model and a 16 MB tokenizer for semantic search.

## Connect

For Claude Code, run this from your project directory.

```bash
claude mcp add --transport stdio open-ontologies -- open-ontologies serve
```

To share the server with your team in Claude Code, put the following block in
`.mcp.json` at the project root. For another MCP client that uses
`mcpServers`, add the block to that client's MCP configuration.

```json
{
  "mcpServers": {
    "open-ontologies": {
      "command": "open-ontologies",
      "args": ["serve"]
    }
  }
}
```

## Use

Ask Claude:

```text
Build me a Pizza ontology with 5 toppings and 3 named pizzas.
Validate it, load it, and show me the stats.
```

Claude will call `onto_validate` -> `onto_load` -> `onto_stats` -> `onto_lint` automatically.

## CLI mode

Most MCP tools also work as CLI subcommands. The embedding tools (`onto_embed`, `onto_search`, `onto_similarity`) are MCP only and have no CLI equivalent in any build.

```bash
# Validate a Turtle file
open-ontologies validate pizza.ttl

# Keep the loaded graph across the CLI invocations in this subshell.
(
  export OPEN_ONTOLOGIES_STORAGE_MODE=persistent
  open-ontologies load pizza.ttl
  open-ontologies query "PREFIX owl: <http://www.w3.org/2002/07/owl#> SELECT ?class WHERE { ?class a owl:Class }" --pretty

  # Run SHOIQ tableaux reasoning against the same graph.
  open-ontologies reason --profile owl-dl
  # Use a 30 s budget per phase for this run (overrides [reasoner] in config.toml).
  open-ontologies reason --profile owl-dl --phase-timeout-ms 30000
)

# Semantic search (requires a build with --features embeddings)
open-ontologies init  # on an embeddings build, downloads a 448 MB ONNX model and a 16 MB tokenizer
# then via MCP: onto_embed -> onto_search "domestic animal"
```

## What's next

- [Data Pipeline](data-pipeline.md) -- ingest CSV/JSON/Parquet into your ontology
- [Ontology Lifecycle](lifecycle.md) -- plan, enforce, apply, monitor changes
- [SHOIQ Reasoning](reasoning.md) -- native Rust SHOIQ tableaux, with nominals
- [Semantic Embeddings](embeddings.md) -- dual-space search (text + Poincare)
- [Benchmarks](benchmarks.md) -- performance numbers and comparisons
