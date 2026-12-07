# Community Packs

The marketplace has three sources:

- **Curated catalogue** — 33 W3C/ISO/industry standard ontologies, compiled into the binary and vetted by maintainers.
- **Community packs** (this directory) — an open-submission registry. Anyone can add an ontology pack by PR. The server fetches `registry.json` at runtime, so a merged pack becomes installable by every user immediately — no release needed.
- **ohi releases** — versioned releases from [ohi.dev](https://ohi.dev). Find them with `search` and install them by reference. See [ohi releases](#ohi-releases) below.

A pack is **data, not code**: a manifest pointing at an ontology file the server fetches over HTTPS and loads into the triple store. Nothing in a pack executes.

## Installing community packs

```bash
onto_marketplace list                 # curated + community, each entry tagged with its source
onto_marketplace install pizza        # curated IDs are checked first, then community
```

The registry is resolved in priority order:

1. `OPEN_ONTOLOGIES_COMMUNITY_REGISTRY` — a URL or local file path (use this to pin, mirror, or run your own registry)
2. `./community/registry.json` if the server runs from a source checkout
3. The canonical registry on GitHub: `https://raw.githubusercontent.com/fabio-rovai/open-ontologies/main/community/registry.json`

If the registry cannot be fetched, `onto_marketplace` degrades gracefully to the curated catalogue and reports the error.

## ohi releases

[ohi.dev](https://ohi.dev) is an open catalogue of ontology releases. Each release has a reference like `w3c/prov-o@2013`, and ohi says a release doesn't change after it's published. The release metadata lists the sha256 and size of every file.

```bash
onto_marketplace search provenance            # find releases, with their references
onto_marketplace install w3c/prov-o@2013      # install a specific release
onto_marketplace install w3c/prov-o           # install the latest release
```

On the command line: `open-ontologies marketplace search --query provenance` and `open-ontologies marketplace install --id w3c/prov-o@2013`.

- ohi references always contain a `/`, and curated and community ids never do, so they can't clash.
- `install` loads one OWL file from the release. It prefers the publisher's original file over one ohi converted, and Turtle over RDF/XML. It never loads the RDFS, SHACL, LinkML or Ossie files as the ontology, and skips files that only work together with other files.
- If the downloaded file's sha256 or size doesn't match the release metadata, nothing is loaded. The metadata itself comes from ohi and isn't checked any further.
- The result names the release that was loaded (`ohi.reference`), plus the file, its format and its sha256. Asking for `2013` gets you the latest revision of 2013, and so does `ohi.reference` when it reads `w3c/prov-o@2013`, so it can move when ohi publishes a revision. To load the same file again later, install `ohi.pin` (such as `w3c/prov-o@2013-no-revision`, which is 2013 itself) and compare the sha256.
- `install` takes only a reference. A URL is refused; use `onto_pull` for that. The file must also sit under the catalogue's own files (`https://api.ohi.dev/files/packages/`), and the release must be the ontology that was asked for.
- The download can't be longer than the release metadata says: a bigger `Content-Length` is refused before the body is read, and a body without one is read only up to that size. Search and metadata responses are capped at 8 MiB.
- `search` can filter by an ohi domain id with `domain`, such as `health-and-medicine`. These are ohi's domains, not the ones the curated catalogue uses.
- To turn ohi off, set `ohi=false` on the tool, or `OPEN_ONTOLOGIES_OHI=0` for the CLI and batch too. `community=false` doesn't turn it off. To use a different ohi search server, such as a mirror, set `OPEN_ONTOLOGIES_OHI_SEARCH_URL` (and `OPEN_ONTOLOGIES_OHI_QUERY_BY` if it searches different fields).
- `list` doesn't show ohi releases and doesn't contact ohi.

## Submitting a pack

Open a PR adding one object to the `packs` array in [`registry.json`](registry.json):

```json
{
  "id": "my-pack",
  "name": "Human-Readable Name",
  "description": "What it is and when a Claude session would install it.",
  "domain": "one-word-domain",
  "url": "https://example.org/my-ontology.ttl",
  "format": "turtle",
  "maintainer": "@your-github-handle",
  "homepage": "https://example.org",
  "license": "CC-BY-4.0"
}
```

| Field | Required | Rules |
| ----- | -------- | ----- |
| `id` | yes | Lowercase kebab-case (`[a-z0-9-]`), unique, must not collide with a curated ID (curated always wins) |
| `name` | yes | Human-readable name |
| `description` | yes | One or two sentences; say when an agent should install it |
| `domain` | yes | Short domain tag used for filtering (e.g. `teaching`, `maritime`, `legal`) |
| `url` | yes | Direct HTTPS link to the raw ontology file — stable, no auth, no HTML landing page |
| `format` | yes | One of `turtle`, `rdfxml`, `ntriples`, `nquads`, `trig` |
| `maintainer` | no | GitHub handle of the submitter |
| `homepage` | no | Project or documentation page |
| `license` | no (strongly encouraged) | SPDX identifier of the ontology's licence |

## Acceptance criteria

A PR is merged when:

1. `cargo test marketplace` passes — the shipped registry is validated in CI (`shipped_community_registry_is_valid`), so a malformed manifest fails the build.
2. The URL serves the raw ontology file and `onto_validate` + `onto_load` succeed on it.
3. The ontology is openly licensed (or the licence is clearly stated and permits redistribution by fetch).
4. The description honestly says what the pack is. Teaching examples, niche domain vocabularies, and drafts are all welcome — that is what the community tier is for.

Maintainers may remove packs whose URLs go dead. Pin a specific version in the URL (a tagged raw GitHub link, a w3id.org PURL) rather than a moving branch where possible.
