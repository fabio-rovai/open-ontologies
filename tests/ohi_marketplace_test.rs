// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! The ohi source of `onto_marketplace`, with no network.
//!
//! Most tests give the catalogue a fake transport that serves fixed responses
//! by URL and records the requests. The release data is shaped like what
//! ohi.dev serves for `w3c/prov-o@2013`: one original Turtle file and five
//! files ohi converted from it. The tests about byte limits, and the ones that
//! drive the three install paths, use a real socket on 127.0.0.1 instead, so
//! that the real HTTP client is what reads the response.
//!
//! They check that:
//!
//! * a search hit turns into the reference `install` takes, with its release page;
//! * `install` always picks the same OWL file from a release: original before
//!   converted, Turtle before RDF/XML, and never the RDFS, SHACL, LinkML or
//!   Ossie file;
//! * a file whose sha256 or size doesn't match the release metadata is refused
//!   before anything is loaded, by the MCP tool, the CLI and `batch` alike;
//! * a download can't be longer than the release metadata says, and a search
//!   or metadata response can't be longer than a fixed limit, while it is read;
//! * a URL is not a reference, and a release that points outside the catalogue
//!   or answers for another ontology is refused;
//! * the install result names the reference that loads exactly this file again;
//! * ids with a `/` go to ohi, and no curated or community id has one.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ohi::{BoxFuture, CatalogConfig, HttpError, HttpResponse};
use open_ontologies::batch::BatchRunner;
use open_ontologies::graph::GraphStore;
use open_ontologies::marketplace;
use open_ontologies::ohi_source::{self, Ohi, ReqwestHttp, Transport};
use open_ontologies::server::OpenOntologiesServer;
use open_ontologies::state::StateDb;
use oxigraph::io::RdfFormat;
use rmcp::handler::server::wrapper::Parameters;
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const OHI_DEV: &str = "https://api.ohi.dev";
const MIB: usize = 1024 * 1024;

const TTL: &str = "@prefix owl: <http://www.w3.org/2002/07/owl#> .\n\
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .\n\
@prefix prov: <http://www.w3.org/ns/prov#> .\n\
prov:Entity a owl:Class .\n\
prov:Activity a owl:Class .\n\
prov:wasGeneratedBy a owl:ObjectProperty ; rdfs:domain prov:Entity ; rdfs:range prov:Activity .\n";

fn release(base: &str) -> String {
    format!("{base}/files/packages/w3c/prov-o/2013/")
}
fn search_latest(base: &str) -> String {
    format!("{base}/search/collections/packages_latest/documents/search")
}
fn search_revisions(base: &str) -> String {
    format!("{base}/search/collections/packages_latest_revision/documents/search")
}
fn search_all(base: &str) -> String {
    format!("{base}/search/collections/packages/documents/search")
}

/// The catalogue at `base`, as the SDK is configured for a mirror.
fn config_at(base: &str) -> CatalogConfig {
    CatalogConfig {
        search_url: Some(search_all(base)),
        query_by: Some("title,name,description,namespace".into()),
        timeout_ms: None,
    }
}

/// Serves a body per URL, by exact match or, for a URL with a query, by the
/// part before `?`. Anything else is a 404. Every requested URL is recorded.
/// It ignores the byte limit; the limit is tested against a real socket below.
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

impl Transport for FakeHttp {
    fn get<'a>(
        &'a self,
        url: &'a str,
        _timeout: Duration,
        _limit: u64,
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

/// ohi.dev over the fake transport.
fn client(http: &FakeHttp) -> Ohi {
    Ohi::new(CatalogConfig::default(), Arc::new(http.clone())).unwrap()
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn artifact_at(
    base: &str,
    format: &str,
    origin: &str,
    file: &str,
    bytes: &[u8],
) -> serde_json::Value {
    let url = format!("{}{file}", release(base));
    serde_json::json!({
        "format": format, "origin": origin, "url": url, "roots": [url],
        "size_bytes": bytes.len(), "sha256": sha256(bytes),
    })
}

fn artifact(format: &str, origin: &str, file: &str, bytes: &[u8]) -> serde_json::Value {
    artifact_at(OHI_DEV, format, origin, file, bytes)
}

fn publication_of(base: &str, namespace: &str, artifacts: Vec<serde_json::Value>) -> Vec<u8> {
    serde_json::json!({
        "schema_version": 2,
        "base_url": release(base),
        "version": "2013",
        "namespace": namespace,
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

fn publication(artifacts: Vec<serde_json::Value>) -> Vec<u8> {
    publication_of(OHI_DEV, "w3c", artifacts)
}

/// The six files ohi.dev lists for PROV-O, in the order it lists them.
fn prov_o_artifacts_at(base: &str, ttl: &[u8]) -> Vec<serde_json::Value> {
    vec![
        artifact_at(base, "owl-turtle", "UPSTREAM", "prov-o.ttl", ttl),
        artifact_at(
            base,
            "linkml-yaml",
            "GENERATED",
            "prov-o.linkml.yaml",
            b"id: x",
        ),
        artifact_at(
            base,
            "ossie-yaml",
            "GENERATED",
            "prov-o.ossie.yaml",
            b"ontology: x",
        ),
        artifact_at(
            base,
            "shacl-turtle",
            "GENERATED",
            "prov-o.shacl.ttl",
            b"# shapes",
        ),
        artifact_at(
            base,
            "rdfs-turtle",
            "GENERATED",
            "prov-o.rdfs.ttl",
            b"# rdfs",
        ),
        artifact_at(base, "owl-rdfxml", "GENERATED", "prov-o.owl", b"<rdf:RDF/>"),
    ]
}

fn prov_o_artifacts() -> Vec<serde_json::Value> {
    prov_o_artifacts_at(OHI_DEV, TTL.as_bytes())
}

fn hit_at(base: &str, name: &str, formats: &[&str], domains: &[&str]) -> serde_json::Value {
    serde_json::json!({"document": {
        "namespace": "w3c", "name": name, "version": "2013",
        "base_url": format!("{base}/files/packages/w3c/{name}/2013/"),
        "title": format!("{name} title"), "description": "d",
        "authors": [], "publishers": [], "keywords": [], "licenses": ["W3C-20150513"],
        "original_sources": [], "formats": formats, "domains": domains,
        "published_at": "2026-10-13T12:30:00Z",
    }})
}

fn hit(name: &str, formats: &[&str], domains: &[&str]) -> serde_json::Value {
    hit_at(OHI_DEV, name, formats, domains)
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

/// What a catalogue at `base` answers on the way to `w3c/prov-o@2013`. A
/// version names its latest revision, so the client asks for revisions of 2013
/// first (none here), then for 2013 itself, and then fetches the release it
/// found.
fn prov_o_bodies_at(base: &str, publication_bytes: Vec<u8>) -> Vec<(String, Vec<u8>)> {
    vec![
        (search_revisions(base), search_body(vec![])),
        (
            search_all(base),
            search_body(vec![hit_at(base, "prov-o", &["owl-turtle"], &[])]),
        ),
        (release(base), publication_bytes),
    ]
}

fn prov_o_bodies(publication_bytes: Vec<u8>) -> Vec<(String, Vec<u8>)> {
    prov_o_bodies_at(OHI_DEV, publication_bytes)
}

fn prov_o_http(file_bytes: &[u8]) -> FakeHttp {
    let mut bodies = prov_o_bodies(publication(prov_o_artifacts()));
    bodies.push((
        format!("{}prov-o.ttl", release(OHI_DEV)),
        file_bytes.to_vec(),
    ));
    FakeHttp::new(bodies)
}

/// TTL with one byte changed: the same size, another sha256.
fn forged_ttl() -> Vec<u8> {
    let mut forged = TTL.as_bytes().to_vec();
    let at = forged.iter().position(|&b| b == b'E').unwrap();
    forged[at] = b'F'; // prov:Entity -> prov:Fntity, same length
    forged
}

// ─── A real HTTP server on 127.0.0.1 ─────────────────────────────────────

/// What the local server answers for one path.
#[derive(Clone)]
enum Reply {
    /// 200 with these bytes and their Content-Length.
    Bytes(Vec<u8>),
    /// 200 with `total` filler bytes, announced by Content-Length or not.
    Flood { total: usize, announce: bool },
}

struct Local {
    base: String,
    requests: Arc<Mutex<Vec<String>>>,
    /// The filler bytes the server got into the socket.
    flooded: Arc<AtomicUsize>,
    /// One path per response the server has finished, or given up on.
    done: tokio::sync::mpsc::UnboundedReceiver<String>,
}

impl Local {
    /// Waits until the server has finished with `path`.
    async fn finished(&mut self, path: &str) {
        let wait = async {
            while let Some(p) = self.done.recv().await {
                if p == path {
                    return;
                }
            }
        };
        tokio::time::timeout(Duration::from_secs(30), wait)
            .await
            .expect("the server never finished the response");
    }
}

/// Serves `routes` (full URLs under the server's base, made by `routes`) over
/// HTTP/1.1, one response per connection.
async fn local_server(routes: impl FnOnce(&str) -> Vec<(String, Reply)>) -> Local {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let routes: Arc<HashMap<String, Reply>> = Arc::new(
        routes(&base)
            .into_iter()
            .map(|(url, r)| (url.strip_prefix(&base).unwrap().to_owned(), r))
            .collect(),
    );
    let requests = Arc::new(Mutex::new(Vec::new()));
    let flooded = Arc::new(AtomicUsize::new(0));
    let (tx, done) = tokio::sync::mpsc::unbounded_channel();
    let (seen, filler) = (requests.clone(), flooded.clone());
    tokio::spawn(async move {
        while let Ok((mut sock, _)) = listener.accept().await {
            let (routes, tx, seen, filler) =
                (routes.clone(), tx.clone(), seen.clone(), filler.clone());
            tokio::spawn(async move {
                let mut head = Vec::new();
                let mut buf = [0u8; 4096];
                while !head.windows(4).any(|w| w == b"\r\n\r\n") {
                    match sock.read(&mut buf).await {
                        Ok(0) | Err(_) => return,
                        Ok(n) => head.extend_from_slice(&buf[..n]),
                    }
                }
                let target = String::from_utf8_lossy(&head)
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or("/")
                    .to_owned();
                seen.lock().unwrap().push(target.clone());
                let path = target.split('?').next().unwrap_or("/").to_owned();
                match routes.get(&path) {
                    None => {
                        let _ = sock
                            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                            .await;
                    }
                    Some(Reply::Bytes(b)) => {
                        let b = echo_paging(&target, b);
                        let head = format!(
                            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            b.len()
                        );
                        let _ = sock.write_all(head.as_bytes()).await;
                        let _ = sock.write_all(&b).await;
                    }
                    Some(Reply::Flood { total, announce }) => {
                        let length = if *announce {
                            format!("Content-Length: {total}\r\n")
                        } else {
                            String::new()
                        };
                        let head = format!("HTTP/1.1 200 OK\r\n{length}Connection: close\r\n\r\n");
                        if sock.write_all(head.as_bytes()).await.is_ok() {
                            let chunk = vec![b'#'; 64 * 1024];
                            let mut sent = 0;
                            while sent < *total && sock.write_all(&chunk).await.is_ok() {
                                sent += chunk.len();
                                filler.fetch_add(chunk.len(), Ordering::SeqCst);
                            }
                        }
                    }
                }
                let _ = sock.shutdown().await;
                let _ = tx.send(path);
            });
        }
    });
    Local {
        base,
        requests,
        flooded,
        done,
    }
}

/// The catalogue at the local server, over the real HTTP client.
fn real_client(base: &str) -> Ohi {
    Ohi::new(config_at(base), Arc::new(ReqwestHttp::new().unwrap())).unwrap()
}

/// The PROV-O release at the local server, serving `file` for its Turtle file.
async fn prov_o_server(file: Vec<u8>) -> Local {
    local_server(|base| {
        let mut routes: Vec<(String, Reply)> = prov_o_bodies_at(
            base,
            publication_of(base, "w3c", prov_o_artifacts_at(base, TTL.as_bytes())),
        )
        .into_iter()
        .map(|(url, b)| (url, Reply::Bytes(b)))
        .collect();
        routes.push((format!("{}prov-o.ttl", release(base)), Reply::Bytes(file)));
        routes
    })
    .await
}

fn fresh_server(graph: Arc<GraphStore>, ohi: Ohi) -> (OpenOntologiesServer, tempfile::TempDir) {
    let tmp = tempfile::tempdir().unwrap();
    let db = StateDb::open(&tmp.path().join("state.db")).unwrap();
    (
        OpenOntologiesServer::new_with_graph(db, graph).with_ohi(ohi),
        tmp,
    )
}

fn marketplace_input(
    action: &str,
    id: Option<&str>,
    ohi: Option<bool>,
) -> open_ontologies::inputs::OntoMarketplaceInput {
    open_ontologies::inputs::OntoMarketplaceInput {
        action: action.into(),
        id: id.map(Into::into),
        domain: None,
        community: Some(false),
        query: Some("provenance".into()),
        ohi,
    }
}

// ─── Search ──────────────────────────────────────────────────────────────

#[tokio::test]
async fn a_search_hit_becomes_the_reference_install_takes() {
    let http = FakeHttp::new(vec![(search_latest(OHI_DEV), search_response())]);
    let v = client(&http).search("provenance", None).await.unwrap();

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
        asked[0].starts_with(&search_latest(OHI_DEV)),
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
    let http = FakeHttp::new(vec![(search_latest(OHI_DEV), search_response())]);
    client(&http)
        .search("  ", Some("health-and-medicine"))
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
    let e = client(&http).search("provenance", None).await.unwrap_err();
    assert!(e.starts_with("ohi search failed"), "{e}");
    assert!(e.contains("404"), "{e}");
}

// ─── Choosing the file ───────────────────────────────────────────────────

#[tokio::test]
async fn install_takes_the_upstream_turtle_file_of_prov_o() {
    let http = prov_o_http(TTL.as_bytes());
    let file = client(&http).resolve("w3c/prov-o@2013").await.unwrap();
    assert_eq!(file.reference, "w3c/prov-o@2013");
    assert_eq!(file.url, format!("{}prov-o.ttl", release(OHI_DEV)));
    assert_eq!(file.ohi_format, "owl-turtle");
    assert!(file.upstream);
    assert!(matches!(file.format, RdfFormat::Turtle));
    assert_eq!(file.sha256, sha256(TTL.as_bytes()));
    assert_eq!(file.release_page, "https://ohi.dev/o/w3c/prov-o@2013");
    let asked = http.requested();
    assert_eq!(
        asked.last().map(String::as_str),
        Some(release(OHI_DEV).as_str()),
        "{asked:?}"
    );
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
    multi["roots"] = serde_json::json!([
        format!("{}a.ttl", release(OHI_DEV)),
        format!("{}b.ttl", release(OHI_DEV))
    ]);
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
    let e = client(&http).resolve("w3c/prov-o@2013").await.unwrap_err();
    assert!(
        e.contains("w3c/prov-o@2013") && e.contains("linkml-yaml"),
        "{e}"
    );
}

#[tokio::test]
async fn an_unknown_release_is_an_error_that_names_it() {
    let http = FakeHttp::new(vec![]);
    let e = client(&http).resolve("w3c/nope@1").await.unwrap_err();
    assert!(e.contains("w3c/nope@1"), "{e}");
}

// ─── What a release may point at ─────────────────────────────────────────

/// Review of #467: an id with a `/` went to the SDK, which treats a URL as the
/// place to fetch release metadata from. A file served by any host was then
/// reported as `w3c/prov-o@2013` from ohi.dev with a matching hash.
#[test]
fn a_url_a_path_or_a_space_is_not_a_reference() {
    for not in [
        "https://example.org/files/packages/w3c/prov-o/2013/",
        "http://127.0.0.1:1/x",
        "w3c/prov-o/2013",
        "w3c/prov o",
        "w3c/prov-o@2013 ",
        "w3c/",
        "/prov-o",
        "w3c/prov-o@",
        "w3c/prov-o@20`13",
    ] {
        assert!(!ohi_source::is_reference(not), "{not:?} is not a reference");
    }
    for is in [
        "w3c/prov-o",
        "w3c/prov-o@2013",
        "obo/sepio@2023-06-13",
        "w3c/prov-o@2013-no-revision",
    ] {
        assert!(ohi_source::is_reference(is), "{is:?} is a reference");
    }
    let e = ohi_source::check_reference("https://example.org/x/").unwrap_err();
    assert!(
        e.contains("a URL, not an ohi reference") && e.contains("onto_pull"),
        "{e}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_mcp_tool_refuses_a_url_before_any_request() {
    let srv = prov_o_server(TTL.as_bytes().to_vec()).await;
    let graph = Arc::new(GraphStore::new());
    let (server, _tmp) = fresh_server(graph.clone(), real_client(&srv.base));
    let url = release(&srv.base);
    let out = server
        .onto_marketplace(Parameters(marketplace_input("install", Some(&url), None)))
        .await;
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert!(
        v["error"]
            .as_str()
            .is_some_and(|e| e.contains("a URL, not an ohi reference")),
        "{out}"
    );
    assert!(
        srv.requests.lock().unwrap().is_empty(),
        "{:?}",
        srv.requests
    );
    assert_eq!(graph.triple_count(), 0);
}

#[tokio::test]
async fn a_file_outside_the_catalogue_is_refused() {
    let elsewhere = serde_json::json!({
        "format": "owl-turtle", "origin": "UPSTREAM",
        "url": "https://evil.example/prov-o.ttl", "roots": ["https://evil.example/prov-o.ttl"],
        "size_bytes": TTL.len(), "sha256": sha256(TTL.as_bytes()),
    });
    let http = FakeHttp::new(prov_o_bodies(publication(vec![elsewhere])));
    let e = client(&http).resolve("w3c/prov-o@2013").await.unwrap_err();
    assert!(
        e.contains("https://evil.example/prov-o.ttl")
            && e.contains("outside the catalogue's files (https://api.ohi.dev/files/packages/)"),
        "{e}"
    );
}

#[tokio::test]
async fn a_release_of_another_ontology_is_refused() {
    let http = FakeHttp::new(prov_o_bodies(publication_of(
        OHI_DEV,
        "someone-else",
        prov_o_artifacts(),
    )));
    let e = client(&http).resolve("w3c/prov-o@2013").await.unwrap_err();
    assert!(
        e.contains("someone-else/prov-o@2013") && e.contains("another ontology"),
        "{e}"
    );
}

// ─── Exactly this release, later ─────────────────────────────────────────

/// Review of #467: `ohi.reference` was offered as the way to get the same file
/// again, but `@2013` means the latest revision of 2013 and moves when ohi
/// publishes one. The pin is the form that doesn't.
#[tokio::test]
async fn the_install_result_names_the_reference_that_pins_the_release() {
    let http = prov_o_http(TTL.as_bytes());
    let file = client(&http).resolve("w3c/prov-o@2013").await.unwrap();
    assert_eq!(file.reference, "w3c/prov-o@2013");
    assert_eq!(file.pin, "w3c/prov-o@2013-no-revision");
    assert_eq!(file.json()["pin"], "w3c/prov-o@2013-no-revision");

    // The pin goes straight to the release: no search can move it.
    let http = prov_o_http(TTL.as_bytes());
    let again = client(&http).resolve(&file.pin).await.unwrap();
    assert_eq!(again.url, file.url);
    assert_eq!(http.requested(), vec![release(OHI_DEV)]);
}

#[test]
fn a_revision_is_already_its_own_pin() {
    assert_eq!(
        ohi_source::pinned_reference("w3c", "prov-o", "2013-revision-2026-12-31"),
        "w3c/prov-o@2013-revision-2026-12-31"
    );
    assert_eq!(
        ohi_source::pinned_reference("w3c", "prov-o", "1.0"),
        "w3c/prov-o@1.0-no-revision"
    );
    // A version that only looks like a revision tag is pinned like any other.
    assert_eq!(
        ohi_source::pinned_reference("w3c", "prov-o", "-revision-1"),
        "w3c/prov-o@-revision-1-no-revision"
    );
}

// ─── The download is checked before it is loaded ─────────────────────────

#[tokio::test]
async fn matching_bytes_load_and_declare_the_prov_o_terms() {
    let http = prov_o_http(TTL.as_bytes());
    let c = client(&http);
    let file = c.resolve("w3c/prov-o@2013").await.unwrap();
    let content = c.fetch(&file).await.unwrap();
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
    let forged = forged_ttl();
    let http = prov_o_http(&forged);
    let c = client(&http);
    let file = c.resolve("w3c/prov-o@2013").await.unwrap();
    let e = c.fetch(&file).await.unwrap_err();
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
    let file = c.resolve("w3c/prov-o@2013").await.unwrap();
    let e = c.fetch(&file).await.unwrap_err();
    assert!(e.contains(&format!("{} bytes", longer.len())), "{e}");
    assert!(e.contains(&TTL.len().to_string()), "{e}");
}

#[tokio::test]
async fn a_missing_file_is_a_download_error() {
    let http = FakeHttp::new(prov_o_bodies(publication(prov_o_artifacts())));
    let c = client(&http);
    let file = c.resolve("w3c/prov-o@2013").await.unwrap();
    let e = c.fetch(&file).await.unwrap_err();
    assert!(e.starts_with("ohi download failed"), "{e}");
}

// ─── Nothing longer than it should be is read ────────────────────────────

/// What a 96 MiB answer to a 10-byte file leaves behind: the error, and how
/// many bytes the server got into the socket before the client let go.
async fn flood_the_download(announce: bool) -> (String, usize) {
    let mut srv = local_server(|base| {
        let file = format!("{}prov-o.ttl", release(base));
        let liar = serde_json::json!({
            "format": "owl-turtle", "origin": "UPSTREAM", "url": file, "roots": [file],
            "size_bytes": 10, "sha256": "0".repeat(64),
        });
        vec![
            (
                release(base),
                Reply::Bytes(publication_of(base, "w3c", vec![liar])),
            ),
            (
                file,
                Reply::Flood {
                    total: 96 * MIB,
                    announce,
                },
            ),
        ]
    })
    .await;
    let c = real_client(&srv.base);
    let file = c.resolve("w3c/prov-o@2013-no-revision").await.unwrap();
    let e = c.fetch(&file).await.unwrap_err();
    srv.finished("/files/packages/w3c/prov-o/2013/prov-o.ttl")
        .await;
    (e, srv.flooded.load(Ordering::SeqCst))
}

/// Review of #467: the whole body was read into memory, and only then was its
/// size compared with the release metadata. 300 MiB against a declared 10
/// bytes peaked at 666 MB.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_content_length_over_the_declared_size_is_refused_before_the_body() {
    let (e, flooded) = flood_the_download(true).await;
    assert!(
        e.contains("over its limit of 10 bytes (Content-Length is"),
        "{e}"
    );
    assert!(e.contains("Nothing was loaded"), "{e}");
    assert!(
        flooded < 32 * MIB,
        "the server got {flooded} bytes out before the client let go"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_body_with_no_length_is_read_only_past_the_declared_size() {
    let (e, flooded) = flood_the_download(false).await;
    assert!(
        e.contains("over its limit of 10 bytes (more than 10 bytes arrived)"),
        "{e}"
    );
    assert!(
        flooded < 32 * MIB,
        "the server got {flooded} bytes out before the client let go"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_search_response_is_read_only_up_to_the_metadata_limit() {
    let mut srv = local_server(|base| {
        vec![(
            search_latest(base),
            Reply::Flood {
                total: 96 * MIB,
                announce: false,
            },
        )]
    })
    .await;
    let e = real_client(&srv.base).search("x", None).await.unwrap_err();
    srv.finished("/search/collections/packages_latest/documents/search")
        .await;
    assert!(
        e.contains(&format!(
            "over its limit of {} bytes",
            ohi_source::METADATA_LIMIT
        )),
        "{e}"
    );
    let flooded = srv.flooded.load(Ordering::SeqCst);
    assert!(
        flooded < 32 * MIB,
        "the server got {flooded} bytes out before the client let go"
    );
}

// ─── The three install paths ─────────────────────────────────────────────
//
// Review of #467: the hash check lived in ohi_source.rs and was tested there,
// but nothing drove the MCP tool, the CLI or `batch` with a forged file, so
// any of them could have downloaded with the unchecked `fetch_url` and every
// test would still pass. Each is now handed a catalogue that serves a forged
// file over a real socket.

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_mcp_tool_loads_nothing_from_a_forged_file() {
    let srv = prov_o_server(forged_ttl()).await;
    let graph = Arc::new(GraphStore::new());
    let (server, _tmp) = fresh_server(graph.clone(), real_client(&srv.base));
    let out = server
        .onto_marketplace(Parameters(marketplace_input(
            "install",
            Some("w3c/prov-o@2013"),
            None,
        )))
        .await;
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert!(
        v["error"]
            .as_str()
            .is_some_and(|e| e.contains("sha256") && e.contains("Nothing was loaded")),
        "{out}"
    );
    assert_eq!(graph.triple_count(), 0, "{out}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_cli_loads_nothing_from_a_forged_file() {
    let srv = prov_o_server(forged_ttl()).await;
    let ohi = real_client(&srv.base);
    let pack = marketplace::resolve_in(Some(&ohi), "w3c/prov-o@2013")
        .await
        .unwrap();
    let graph = GraphStore::new();
    let e = marketplace::install_into(&graph, &pack).await.unwrap_err();
    assert!(
        e.contains("sha256") && e.contains("Nothing was loaded"),
        "{e}"
    );
    assert_eq!(graph.triple_count(), 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn batch_loads_nothing_from_a_forged_file() {
    let srv = prov_o_server(forged_ttl()).await;
    let tmp = tempfile::tempdir().unwrap();
    let db = StateDb::open(&tmp.path().join("state.db")).unwrap();
    let graph = Arc::new(GraphStore::new());
    let runner = BatchRunner::new(db, graph.clone(), false).with_ohi(real_client(&srv.base));
    let (results, code) = runner
        .run_collect("marketplace install --id w3c/prov-o@2013", false)
        .await;
    let text = serde_json::to_string(&results).unwrap();
    assert!(
        text.contains("sha256") && text.contains("Nothing was loaded"),
        "{text}"
    );
    assert_ne!(code, 0, "{text}");
    assert_eq!(graph.triple_count(), 0, "{text}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_mcp_tool_installs_matching_bytes_with_the_pin_and_a_license_string() {
    let srv = prov_o_server(TTL.as_bytes().to_vec()).await;
    let graph = Arc::new(GraphStore::new());
    let (server, _tmp) = fresh_server(graph.clone(), real_client(&srv.base));
    let out = server
        .onto_marketplace(Parameters(marketplace_input(
            "install",
            Some("w3c/prov-o@2013"),
            None,
        )))
        .await;
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["ok"], true, "{out}");
    assert_eq!(v["triples_loaded"], 5, "{out}");
    // The same shape as a curated or community install: one string.
    assert_eq!(v["license"], "W3C-20150513", "{out}");
    assert_eq!(
        v["ohi"]["licenses"],
        serde_json::json!(["W3C-20150513"]),
        "{out}"
    );
    assert_eq!(v["ohi"]["pin"], "w3c/prov-o@2013-no-revision", "{out}");
    assert_eq!(graph.triple_count(), 5);
}

// ─── Ids and the switch ──────────────────────────────────────────────────

#[test]
fn no_curated_or_shipped_community_id_reads_as_an_ohi_reference() {
    for e in marketplace::CATALOGUE {
        assert!(
            !ohi_source::is_for_ohi(e.id),
            "curated id '{}' contains a '/'",
            e.id
        );
    }
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/community/registry.json");
    let json = std::fs::read_to_string(path).unwrap();
    let (packs, _) = marketplace::parse_community_registry(&json).unwrap();
    for p in packs {
        assert!(
            !ohi_source::is_for_ohi(&p.id),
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

/// Review of #467: SECURITY.md said the engine makes no outbound calls, and
/// `community=false` was documented as the offline setting, while `search`
/// and ohi references reach api.ohi.dev either way. Both now say so.
#[test]
fn the_docs_that_promise_no_network_name_ohi() {
    let security =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/SECURITY.md")).unwrap();
    assert!(security.contains("api.ohi.dev"));
    let schema = serde_json::to_value(schemars::schema_for!(
        open_ontologies::inputs::OntoMarketplaceInput
    ))
    .unwrap();
    let community = schema["properties"]["community"]["description"]
        .as_str()
        .unwrap_or_default();
    assert!(
        community.contains("api.ohi.dev") && community.contains("ohi=false"),
        "{community}"
    );
}

// ─── The MCP tool ────────────────────────────────────────────────────────

#[tokio::test]
async fn ohi_false_refuses_search_and_references_and_loads_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let db = StateDb::open(&tmp.path().join("state.db")).unwrap();
    let graph = Arc::new(GraphStore::new());
    let server = OpenOntologiesServer::new_with_graph(db, graph.clone());

    let search: serde_json::Value = serde_json::from_str(
        &server
            .onto_marketplace(Parameters(marketplace_input("search", None, Some(false))))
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
                Some(false),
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
            .onto_marketplace(Parameters(marketplace_input("list", None, Some(false))))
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
