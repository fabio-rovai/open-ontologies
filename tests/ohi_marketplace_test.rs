// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! The ohi source of `onto_marketplace`, with no network.
//!
//! The catalog client takes any HTTP client, so these tests give it a fake one
//! that serves fixed responses by URL and records the requests. The release
//! data is shaped like what ohi.dev serves for `w3c/prov-o@2013`: one original
//! Turtle file and five files ohi converted from it.
//!
//! They check that:
//!
//! * a search hit turns into the reference `install` takes, with its release page;
//! * `install` always picks the same OWL file from a release: original before
//!   converted, Turtle before RDF/XML, and never the RDFS, SHACL, LinkML or
//!   Ossie file;
//! * a file whose sha256 or size doesn't match the release metadata is refused
//!   before anything is loaded;
//! * ids with a `/` are ohi references, and no curated or community id has one.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ohi::{AsyncCatalogClient, AsyncHttpClient, BoxFuture, CatalogConfig, HttpError, HttpResponse};
use open_ontologies::graph::GraphStore;
use open_ontologies::marketplace;
use open_ontologies::ohi_source;
use oxigraph::io::RdfFormat;
use sha2::{Digest, Sha256};

const RELEASE: &str = "https://api.ohi.dev/files/packages/w3c/prov-o/2013/";
const SEARCH_LATEST: &str =
    "https://api.ohi.dev/search/collections/packages_latest/documents/search";
const SEARCH_REVISIONS: &str =
    "https://api.ohi.dev/search/collections/packages_latest_revision/documents/search";
const SEARCH_ALL: &str = "https://api.ohi.dev/search/collections/packages/documents/search";

const TTL: &str = "@prefix owl: <http://www.w3.org/2002/07/owl#> .\n\
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .\n\
@prefix prov: <http://www.w3.org/ns/prov#> .\n\
prov:Entity a owl:Class .\n\
prov:Activity a owl:Class .\n\
prov:wasGeneratedBy a owl:ObjectProperty ; rdfs:domain prov:Entity ; rdfs:range prov:Activity .\n";

/// Serves a body per URL, by exact match or, for a URL with a query, by the
/// part before `?`. Anything else is a 404. Every requested URL is recorded.
#[derive(Clone, Default)]
struct FakeHttp {
    bodies: Arc<HashMap<String, Vec<u8>>>,
    requested: Arc<Mutex<Vec<String>>>,
}

impl FakeHttp {
    fn new(bodies: Vec<(String, Vec<u8>)>) -> Self {
        FakeHttp {
            bodies: Arc::new(bodies.into_iter().collect()),
            requested: Arc::default(),
        }
    }

    fn requested(&self) -> Vec<String> {
        self.requested.lock().unwrap().clone()
    }
}

impl AsyncHttpClient for FakeHttp {
    fn get<'a>(
        &'a self,
        url: &'a str,
        _timeout: Duration,
    ) -> BoxFuture<'a, Result<HttpResponse, HttpError>> {
        Box::pin(async move {
            self.requested.lock().unwrap().push(url.to_owned());
            let key = url.split('?').next().unwrap_or(url);
            let (status, body) = match self.bodies.get(url).or_else(|| self.bodies.get(key)) {
                Some(b) => (200, echo_paging(url, b)),
                None => (404, b"{\"message\":\"Not Found\"}".to_vec()),
            };
            Ok(HttpResponse {
                status,
                content_encoding: None,
                body: Ok(body),
            })
        })
    }
}

/// A search response repeats the page and page size it was asked for, as
/// Typesense does, and the client refuses one that does not.
fn echo_paging(url: &str, body: &[u8]) -> Vec<u8> {
    let Some((_, query)) = url.split_once('?') else {
        return body.to_vec();
    };
    let Ok(mut v) = serde_json::from_slice::<serde_json::Value>(body) else {
        return body.to_vec();
    };
    for pair in query.split('&') {
        if let Some((k @ ("page" | "per_page"), n)) = pair.split_once('=')
            && let Ok(n) = n.parse::<i64>()
        {
            v["request_params"][k] = n.into();
            if k == "page" {
                v["page"] = n.into();
            }
        }
    }
    v.to_string().into_bytes()
}

fn client(http: &FakeHttp) -> AsyncCatalogClient {
    AsyncCatalogClient::with_http(&CatalogConfig::default(), http.clone()).unwrap()
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn artifact(format: &str, origin: &str, file: &str, bytes: &[u8]) -> serde_json::Value {
    let url = format!("{RELEASE}{file}");
    serde_json::json!({
        "format": format, "origin": origin, "url": url, "roots": [url],
        "size_bytes": bytes.len(), "sha256": sha256(bytes),
    })
}

fn publication(artifacts: Vec<serde_json::Value>) -> Vec<u8> {
    serde_json::json!({
        "schema_version": 2,
        "base_url": RELEASE,
        "version": "2013",
        "namespace": "w3c",
        "name": "prov-o",
        "title": "PROV-O: The PROV Ontology",
        "description": "Classes and properties for provenance.",
        "keywords": ["provenance"],
        "artifacts": artifacts,
        "dependencies": [],
        "published_at": "2026-10-13T12:30:00Z",
        "publisher": "W3C",
        "authors": [{"name": "W3C Provenance Working Group"}],
        "publishers": [{"name": "W3C"}],
        "original_sources": ["https://www.w3.org/TR/prov-o/"],
        "licenses": ["W3C-20150513"],
    })
    .to_string()
    .into_bytes()
}

/// The six files ohi.dev lists for PROV-O, in the order it lists them.
fn prov_o_artifacts() -> Vec<serde_json::Value> {
    vec![
        artifact("owl-turtle", "UPSTREAM", "prov-o.ttl", TTL.as_bytes()),
        artifact("linkml-yaml", "GENERATED", "prov-o.linkml.yaml", b"id: x"),
        artifact(
            "ossie-yaml",
            "GENERATED",
            "prov-o.ossie.yaml",
            b"ontology: x",
        ),
        artifact("shacl-turtle", "GENERATED", "prov-o.shacl.ttl", b"# shapes"),
        artifact("rdfs-turtle", "GENERATED", "prov-o.rdfs.ttl", b"# rdfs"),
        artifact("owl-rdfxml", "GENERATED", "prov-o.owl", b"<rdf:RDF/>"),
    ]
}

fn hit(name: &str, formats: &[&str], domains: &[&str]) -> serde_json::Value {
    serde_json::json!({"document": {
        "namespace": "w3c", "name": name, "version": "2013",
        "base_url": format!("https://api.ohi.dev/files/packages/w3c/{name}/2013/"),
        "title": format!("{name} title"), "description": "d",
        "authors": [], "publishers": [], "keywords": [], "licenses": ["W3C-20150513"],
        "original_sources": [], "formats": formats, "domains": domains,
        "published_at": "2026-10-13T12:30:00Z",
    }})
}

fn search_body(hits: Vec<serde_json::Value>) -> Vec<u8> {
    serde_json::json!({
        "found": hits.len(), "out_of": hits.len(), "page": 1, "search_cutoff": false,
        "request_params": {"q": "*", "per_page": 20},
        "hits": hits,
    })
    .to_string()
    .into_bytes()
}

fn search_response() -> Vec<u8> {
    search_body(vec![
        hit(
            "prov-o",
            &["owl-turtle", "linkml-yaml"],
            &["data-and-metadata"],
        ),
        hit("prov-dm", &["linkml-yaml", "ossie-yaml"], &[]),
    ])
}

/// What ohi.dev answers on the way to `w3c/prov-o@2013`. A version names its
/// latest revision, so the client asks for revisions of 2013 first (none here),
/// then for 2013 itself, and then fetches the release it found.
fn prov_o_bodies(publication_bytes: Vec<u8>) -> Vec<(String, Vec<u8>)> {
    vec![
        (SEARCH_REVISIONS.to_owned(), search_body(vec![])),
        (
            SEARCH_ALL.to_owned(),
            search_body(vec![hit("prov-o", &["owl-turtle"], &[])]),
        ),
        (RELEASE.to_owned(), publication_bytes),
    ]
}

fn prov_o_http(file_bytes: &[u8]) -> FakeHttp {
    let mut bodies = prov_o_bodies(publication(prov_o_artifacts()));
    bodies.push((format!("{RELEASE}prov-o.ttl"), file_bytes.to_vec()));
    FakeHttp::new(bodies)
}

// ─── Search ──────────────────────────────────────────────────────────────

#[tokio::test]
async fn a_search_hit_becomes_the_reference_install_takes() {
    let http = FakeHttp::new(vec![(SEARCH_LATEST.to_owned(), search_response())]);
    let v = ohi_source::search(&client(&http), "provenance", None)
        .await
        .unwrap();

    assert_eq!(v["count"], 2);
    let first = &v["hits"][0];
    assert_eq!(first["id"], "w3c/prov-o@2013");
    assert_eq!(first["source"], "ohi");
    assert_eq!(first["release_page"], "https://ohi.dev/o/w3c/prov-o@2013");
    assert_eq!(
        first["formats"],
        serde_json::json!(["owl-turtle", "linkml-yaml"])
    );
    assert_eq!(first["installable"], true);
    assert_eq!(first["domains"], serde_json::json!(["data-and-metadata"]));
    // LinkML and Ossie only: listed, and marked as nothing `install` can load.
    assert_eq!(v["hits"][1]["installable"], false);

    let asked = http.requested();
    assert_eq!(asked.len(), 1);
    assert!(
        asked[0].starts_with(SEARCH_LATEST),
        "searched the latest releases: {asked:?}"
    );
    assert!(
        asked[0].contains("q=provenance") && asked[0].contains("per_page=20"),
        "{asked:?}"
    );
    assert!(
        !asked[0].contains("filter_by"),
        "no domain, no filter: {asked:?}"
    );
}

#[tokio::test]
async fn a_domain_becomes_an_ohi_domain_filter_and_an_empty_query_browses() {
    let http = FakeHttp::new(vec![(SEARCH_LATEST.to_owned(), search_response())]);
    ohi_source::search(&client(&http), "  ", Some("health-and-medicine"))
        .await
        .unwrap();
    let asked = http.requested();
    assert!(
        asked[0].contains("q=%2A") || asked[0].contains("q=*"),
        "{asked:?}"
    );
    assert!(asked[0].contains("filter_by=domains"), "{asked:?}");
    assert!(asked[0].contains("health-and-medicine"), "{asked:?}");
}

#[tokio::test]
async fn a_search_that_fails_says_so() {
    let http = FakeHttp::new(vec![]);
    let e = ohi_source::search(&client(&http), "provenance", None)
        .await
        .unwrap_err();
    assert!(e.starts_with("ohi search failed"), "{e}");
    assert!(e.contains("404"), "{e}");
}

// ─── Choosing the file ───────────────────────────────────────────────────

#[tokio::test]
async fn install_takes_the_upstream_turtle_file_of_prov_o() {
    let http = prov_o_http(TTL.as_bytes());
    let file = ohi_source::resolve(&client(&http), "w3c/prov-o@2013")
        .await
        .unwrap();
    assert_eq!(file.reference, "w3c/prov-o@2013");
    assert_eq!(file.url, format!("{RELEASE}prov-o.ttl"));
    assert_eq!(file.ohi_format, "owl-turtle");
    assert!(file.upstream);
    assert!(matches!(file.format, RdfFormat::Turtle));
    assert_eq!(file.sha256, sha256(TTL.as_bytes()));
    assert_eq!(file.release_page, "https://ohi.dev/o/w3c/prov-o@2013");
    let asked = http.requested();
    assert_eq!(asked.last().map(String::as_str), Some(RELEASE), "{asked:?}");
    assert!(
        asked.iter().any(|u| u.contains("version%3A%3D%602013%60")),
        "{asked:?}"
    );
}

fn chosen(artifacts: Vec<serde_json::Value>) -> Option<String> {
    let text = String::from_utf8(publication(artifacts)).unwrap();
    let p = ohi::decode_publication(&text).unwrap();
    ohi_source::choose_artifact(&p).map(|(a, _)| a.url.rsplit('/').next().unwrap().to_owned())
}

#[test]
fn upstream_bytes_come_before_a_generated_file_in_a_better_format() {
    let got = chosen(vec![
        artifact("owl-turtle", "GENERATED", "gen.ttl", b"a"),
        artifact("owl-rdfxml", "UPSTREAM", "up.owl", b"b"),
    ]);
    assert_eq!(got.as_deref(), Some("up.owl"));
}

#[test]
fn among_generated_files_owl_turtle_then_owl_rdfxml() {
    let xml = artifact("owl-rdfxml", "GENERATED", "x.owl", b"b");
    let ttl = artifact("owl-turtle", "GENERATED", "x.ttl", b"c");
    assert_eq!(chosen(vec![xml.clone(), ttl]).as_deref(), Some("x.ttl"));
    assert_eq!(chosen(vec![xml]).as_deref(), Some("x.owl"));
}

#[test]
fn rdfs_shapes_linkml_and_ossie_are_never_loaded_as_the_ontology() {
    let got = chosen(vec![
        artifact("rdfs-turtle", "UPSTREAM", "x.rdfs.ttl", b"d"),
        artifact("shacl-turtle", "UPSTREAM", "x.shacl.ttl", b"a"),
        artifact("linkml-yaml", "UPSTREAM", "x.yaml", b"b"),
        artifact("ossie-yaml", "GENERATED", "x.ossie.yaml", b"c"),
    ]);
    assert_eq!(got, None);
}

#[test]
fn a_file_loaded_from_several_roots_is_skipped() {
    let mut multi = artifact("owl-turtle", "UPSTREAM", "bundle.ttl", b"a");
    multi["roots"] = serde_json::json!([format!("{RELEASE}a.ttl"), format!("{RELEASE}b.ttl")]);
    let single = artifact("owl-rdfxml", "GENERATED", "x.owl", b"b");
    assert_eq!(
        chosen(vec![multi.clone(), single]).as_deref(),
        Some("x.owl")
    );
    assert_eq!(chosen(vec![multi]), None);
}

#[test]
fn the_same_release_always_gives_the_same_file() {
    let a = artifact("owl-turtle", "GENERATED", "b.ttl", b"a");
    let b = artifact("owl-turtle", "GENERATED", "a.ttl", b"b");
    assert_eq!(chosen(vec![a.clone(), b.clone()]).as_deref(), Some("a.ttl"));
    assert_eq!(chosen(vec![b, a]).as_deref(), Some("a.ttl"));
}

#[tokio::test]
async fn a_release_with_nothing_to_load_names_the_files_it_has() {
    let http = FakeHttp::new(prov_o_bodies(publication(vec![artifact(
        "linkml-yaml",
        "UPSTREAM",
        "x.yaml",
        b"id: x",
    )])));
    let e = ohi_source::resolve(&client(&http), "w3c/prov-o@2013")
        .await
        .unwrap_err();
    assert!(
        e.contains("w3c/prov-o@2013") && e.contains("linkml-yaml"),
        "{e}"
    );
}

#[tokio::test]
async fn an_unknown_release_is_an_error_that_names_it() {
    let http = FakeHttp::new(vec![]);
    let e = ohi_source::resolve(&client(&http), "w3c/nope@1")
        .await
        .unwrap_err();
    assert!(e.contains("w3c/nope@1"), "{e}");
}

// ─── The download is checked before it is loaded ─────────────────────────

#[tokio::test]
async fn matching_bytes_load_and_declare_the_prov_o_terms() {
    let http = prov_o_http(TTL.as_bytes());
    let c = client(&http);
    let file = ohi_source::resolve(&c, "w3c/prov-o@2013").await.unwrap();
    let content = ohi_source::fetch(&c, &file).await.unwrap();
    assert_eq!(content, TTL);

    let graph = GraphStore::new();
    let count = graph
        .load_content_with_base(&content, file.format, Some(&file.url))
        .unwrap();
    assert_eq!(count, 5);
    let stats: serde_json::Value = serde_json::from_str(&graph.get_stats().unwrap()).unwrap();
    assert!(marketplace::declares_terms(
        stats["classes"].as_u64().unwrap(),
        stats["properties"].as_u64().unwrap()
    ));
    assert_eq!(file.json()["sha256_matches_release_metadata"], true);
}

#[tokio::test]
async fn one_changed_byte_is_refused_by_its_sha256() {
    let mut forged = TTL.as_bytes().to_vec();
    let at = forged.iter().position(|&b| b == b'E').unwrap();
    forged[at] = b'F'; // prov:Entity -> prov:Fntity, same length
    let http = prov_o_http(&forged);
    let c = client(&http);
    let file = ohi_source::resolve(&c, "w3c/prov-o@2013").await.unwrap();
    let e = ohi_source::fetch(&c, &file).await.unwrap_err();
    assert!(
        e.contains("sha256") && e.contains("Nothing was loaded"),
        "{e}"
    );
    assert!(
        e.contains(&sha256(&forged)) && e.contains(&file.sha256),
        "{e}"
    );
}

#[tokio::test]
async fn a_file_of_another_size_is_refused_before_hashing() {
    let mut longer = TTL.as_bytes().to_vec();
    longer.push(b'\n');
    let http = prov_o_http(&longer);
    let c = client(&http);
    let file = ohi_source::resolve(&c, "w3c/prov-o@2013").await.unwrap();
    let e = ohi_source::fetch(&c, &file).await.unwrap_err();
    assert!(e.contains(&format!("{} bytes", longer.len())), "{e}");
    assert!(e.contains(&TTL.len().to_string()), "{e}");
}

#[tokio::test]
async fn a_missing_file_is_a_download_error() {
    let http = FakeHttp::new(prov_o_bodies(publication(prov_o_artifacts())));
    let c = client(&http);
    let file = ohi_source::resolve(&c, "w3c/prov-o@2013").await.unwrap();
    let e = ohi_source::fetch(&c, &file).await.unwrap_err();
    assert!(e.starts_with("ohi download failed"), "{e}");
}

// ─── Ids and the switch ──────────────────────────────────────────────────

#[test]
fn no_curated_or_shipped_community_id_reads_as_an_ohi_reference() {
    for e in marketplace::CATALOGUE {
        assert!(
            !ohi_source::is_reference(e.id),
            "curated id '{}' contains a '/'",
            e.id
        );
    }
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/community/registry.json");
    let json = std::fs::read_to_string(path).unwrap();
    let (packs, _) = marketplace::parse_community_registry(&json).unwrap();
    for p in packs {
        assert!(
            !ohi_source::is_reference(&p.id),
            "community id '{}' contains a '/'",
            p.id
        );
    }
    // The registry rejects a '/', so future packs can't clash either.
    let slash = r#"{"version":1,"packs":[{"id":"w3c/x","name":"x","description":"x","domain":"x","url":"https://e.org/x","format":"turtle"}]}"#;
    assert!(marketplace::parse_community_registry(slash).is_err());

    assert!(ohi_source::is_reference("w3c/prov-o@2013"));
    assert!(ohi_source::is_reference("w3c/prov-o"));
}

#[test]
fn the_switch_is_on_unless_it_says_off() {
    for off in ["0", "false", "off", "no", " OFF ", "False"] {
        assert!(
            !ohi_source::switch_is_on(Some(off)),
            "{off:?} should turn ohi off"
        );
    }
    for on in [None, Some(""), Some("1"), Some("true"), Some("on")] {
        assert!(ohi_source::switch_is_on(on), "{on:?} should leave ohi on");
    }
}

// ─── The MCP tool ────────────────────────────────────────────────────────

fn marketplace_input(
    action: &str,
    id: Option<&str>,
) -> open_ontologies::inputs::OntoMarketplaceInput {
    open_ontologies::inputs::OntoMarketplaceInput {
        action: action.into(),
        id: id.map(Into::into),
        domain: None,
        community: Some(false),
        query: Some("provenance".into()),
        ohi: Some(false),
    }
}

#[tokio::test]
async fn ohi_false_refuses_search_and_references_and_loads_nothing() {
    use open_ontologies::server::OpenOntologiesServer;
    use open_ontologies::state::StateDb;
    use rmcp::handler::server::wrapper::Parameters;

    let tmp = tempfile::tempdir().unwrap();
    let db = StateDb::open(&tmp.path().join("state.db")).unwrap();
    let graph = Arc::new(GraphStore::new());
    let server = OpenOntologiesServer::new_with_graph(db, graph.clone());

    let search: serde_json::Value = serde_json::from_str(
        &server
            .onto_marketplace(Parameters(marketplace_input("search", None)))
            .await,
    )
    .unwrap();
    assert_eq!(
        search["error"], "the ohi source is turned off (ohi=false)",
        "{search}"
    );

    let install: serde_json::Value = serde_json::from_str(
        &server
            .onto_marketplace(Parameters(marketplace_input(
                "install",
                Some("w3c/prov-o@2013"),
            )))
            .await,
    )
    .unwrap();
    assert_eq!(
        install["error"], "the ohi source is turned off (ohi=false)",
        "{install}"
    );
    assert_eq!(graph.triple_count(), 0);

    // `list` ignores the switch and still shows the curated packs.
    let list: serde_json::Value = serde_json::from_str(
        &server
            .onto_marketplace(Parameters(marketplace_input("list", None)))
            .await,
    )
    .unwrap();
    assert_eq!(list["ok"], true, "{list}");
    assert!(
        list["ontologies"]
            .as_array()
            .unwrap()
            .iter()
            .all(|o| o["source"] == "curated")
    );
}
