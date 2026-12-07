// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! ohi releases, the third source of `onto_marketplace`.
//!
//! The curated catalogue and the community registry only store a URL, with no
//! version or hash, so the same id can load a different file next time.
//! [ohi](https://ohi.dev) is an open catalogue of ontology releases. Each
//! release has a reference like `w3c/prov-o@2013`, and ohi says a release
//! doesn't change after it's published. Its metadata lists the sha256 and size
//! of every file. This module searches ohi, picks one file from a release, and
//! checks its sha256 and size before anything is loaded.
//!
//! We trust the release metadata as ohi serves it. A matching hash means we got
//! the file ohi published, not that the ontology is correct; use
//! `onto_defects` and `onto_dlp_boundary` for that.
//!
//! Curated and community ids are `[a-z0-9-]` and never contain a `/`, so an id
//! with a `/` goes to ohi ([`is_for_ohi`]). There it must be a reference
//! ([`is_reference`]); anything else, a URL above all, is refused before any
//! request, because the SDK would otherwise fetch release metadata from
//! whatever URL it was given.
//!
//! HTTP goes through the `reqwest` client this crate already uses, so the SDK's
//! own `ureq` and `reqwest 0.13` clients are turned off. Every response has a
//! byte limit that is enforced while it is read ([`Transport`]).

use std::sync::Arc;
use std::time::Duration;

use ohi::{
    Artifact, ArtifactOrigin, AsyncCatalogClient, AsyncHttpClient, BoxFuture, CatalogConfig,
    Format, HttpError, HttpResponse, Publication, SearchHit, SearchRequest,
};
use oxigraph::io::RdfFormat;
use sha2::{Digest, Sha256};

/// Turns the ohi source off for every surface when set to `0`, `false` or `off`.
pub const ENV_SWITCH: &str = "OPEN_ONTOLOGIES_OHI";
/// A different ohi search endpoint, such as a mirror. It must end with
/// `/search/collections/packages/documents/search`.
pub const ENV_SEARCH_URL: &str = "OPEN_ONTOLOGIES_OHI_SEARCH_URL";
/// The fields searched at [`ENV_SEARCH_URL`]. Read only when that is set.
pub const ENV_QUERY_BY: &str = "OPEN_ONTOLOGIES_OHI_QUERY_BY";
/// The fields ohi.dev searches by default.
const DEFAULT_QUERY_BY: &str = "title,name,description,namespace";
/// Hits returned by one search.
pub const SEARCH_LIMIT: i64 = 20;
/// The search endpoint the SDK uses when none is set.
const OHI_DEV_SEARCH_URL: &str = "https://api.ohi.dev/search/collections/packages/documents/search";
/// The path every ohi search endpoint ends with. The SDK refuses any other, and
/// the release files live under the same base, at `/files/packages/`.
const SEARCH_PATH: &str = "/search/collections/packages/documents/search";
/// The most a search response or a release's metadata may be. ohi.dev's are a
/// few KiB; this leaves room for any catalogue without letting a broken or
/// hostile server fill memory.
pub const METADATA_LIMIT: u64 = 8 * 1024 * 1024;
/// In ohi, `@1.0-revision-<id>` names one revision of 1.0.
const REVISION_SEPARATOR: &str = "-revision-";
/// In ohi, `@1.0-no-revision` names 1.0 itself, without its revisions.
const NO_REVISION_SUFFIX: &str = "-no-revision";

/// Whether an install id goes to ohi rather than to the curated catalogue or
/// the community registry. Those ids never contain a `/`, so every id that does
/// is for ohi: a reference, or something [`Ohi::resolve`] refuses with the
/// reason.
pub fn is_for_ohi(id: &str) -> bool {
    id.contains('/')
}

/// Whether `id` is an ohi reference: `namespace/name` or
/// `namespace/name@version`, each part made of ASCII letters, digits, `.`, `_`
/// and `-`. Every one of the 3,634 releases on ohi.dev fits (December 2026).
/// A URL, a path with a second `/`, or anything with whitespace does not.
pub fn is_reference(id: &str) -> bool {
    let part = |p: &str| {
        !p.is_empty()
            && p.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    };
    let Some((namespace, rest)) = id.split_once('/') else {
        return false;
    };
    let (name, version) = match rest.split_once('@') {
        Some((name, version)) => (name, Some(version)),
        None => (rest, None),
    };
    part(namespace) && part(name) && version.is_none_or(part)
}

/// Refuses an id that is not an ohi reference, before anything is requested.
pub fn check_reference(id: &str) -> Result<(), String> {
    if is_reference(id) {
        return Ok(());
    }
    let what = if id.contains("://") {
        "a URL, not an ohi reference"
    } else {
        "not an ohi reference"
    };
    Err(format!(
        "'{id}' is {what}. install takes namespace/name or namespace/name@version, \
         such as w3c/prov-o@2013. To load an ontology from a URL, use onto_pull \
         (open-ontologies pull)."
    ))
}

/// Whether the ohi source is on. It is on unless [`ENV_SWITCH`] turns it off.
pub fn enabled() -> bool {
    switch_is_on(std::env::var(ENV_SWITCH).ok().as_deref())
}

/// How a value of [`ENV_SWITCH`] reads: unset or anything else is on.
pub fn switch_is_on(value: Option<&str>) -> bool {
    !value.is_some_and(|v| {
        matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "0" | "false" | "off" | "no"
        )
    })
}

/// HTTP GET with a limit on the body, which the SDK's [`AsyncHttpClient`] has
/// no way to ask for. [`ReqwestHttp`] is the real one; tests pass their own.
pub trait Transport: Send + Sync {
    /// GET `url` as [`AsyncHttpClient::get`] does (`Accept-Encoding: identity`,
    /// no redirects, no retries, `timeout` over the whole response, `Ok` for any
    /// status), with a body of at most `limit` bytes. A longer body is an error,
    /// raised as soon as `Content-Length` or the bytes read so far exceed
    /// `limit`, so no more than `limit` bytes and one chunk are ever held.
    fn get<'a>(
        &'a self,
        url: &'a str,
        timeout: Duration,
        limit: u64,
    ) -> BoxFuture<'a, Result<HttpResponse, HttpError>>;
}

/// [`Transport`] over the `reqwest` client of this crate.
#[derive(Clone)]
pub struct ReqwestHttp {
    client: reqwest::Client,
}

impl ReqwestHttp {
    pub fn new() -> Result<Self, String> {
        reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map(|client| ReqwestHttp { client })
            .map_err(|e| format!("could not set up the HTTP client for ohi: {e}"))
    }
}

impl Transport for ReqwestHttp {
    fn get<'a>(
        &'a self,
        url: &'a str,
        timeout: Duration,
        limit: u64,
    ) -> BoxFuture<'a, Result<HttpResponse, HttpError>> {
        Box::pin(async move {
            let response = self
                .client
                .get(url)
                .header("Accept-Encoding", "identity")
                .timeout(timeout)
                .send()
                .await
                .map_err(http_error)?;
            let status = response.status().as_u16();
            let content_encoding = response
                .headers()
                .get("Content-Encoding")
                .map(|v| v.to_str().unwrap_or_default().to_owned());
            let body = read_limited(response, limit).await;
            Ok(HttpResponse {
                status,
                content_encoding,
                body,
            })
        })
    }
}

/// The body of `response`, or an error as soon as it is known to be longer
/// than `limit`: from `Content-Length` before anything is read, or else from
/// the chunks read so far. Dropping the response then closes the connection.
async fn read_limited(mut response: reqwest::Response, limit: u64) -> Result<Vec<u8>, HttpError> {
    let over = |what: String| {
        HttpError::Transfer(
            format!("the response is over its limit of {limit} bytes ({what})").into(),
        )
    };
    if let Some(length) = response.content_length()
        && length > limit
    {
        return Err(over(format!("Content-Length is {length}")));
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(http_error)? {
        if (body.len() + chunk.len()) as u64 > limit {
            return Err(over(format!("more than {limit} bytes arrived")));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

fn http_error(e: reqwest::Error) -> HttpError {
    if e.is_timeout() {
        HttpError::Timeout(e.into())
    } else {
        HttpError::Transfer(e.into())
    }
}

/// The SDK's HTTP client over a [`Transport`], with one limit for every
/// response it fetches.
struct Limited {
    transport: Arc<dyn Transport>,
    limit: u64,
}

impl AsyncHttpClient for Limited {
    fn get<'a>(
        &'a self,
        url: &'a str,
        timeout: Duration,
    ) -> BoxFuture<'a, Result<HttpResponse, HttpError>> {
        self.transport.get(url, timeout, self.limit)
    }
}

/// The catalog settings: ohi.dev, or the endpoint in [`ENV_SEARCH_URL`].
pub fn config_from_env() -> CatalogConfig {
    match std::env::var(ENV_SEARCH_URL) {
        Ok(url) if !url.trim().is_empty() => CatalogConfig {
            search_url: Some(url.trim().to_owned()),
            query_by: Some(
                std::env::var(ENV_QUERY_BY)
                    .ok()
                    .filter(|q| !q.trim().is_empty())
                    .unwrap_or_else(|| DEFAULT_QUERY_BY.to_owned()),
            ),
            timeout_ms: None,
        },
        _ => CatalogConfig::default(),
    }
}

/// The ohi catalogue that `search` and `install` use.
///
/// [`Ohi::from_env`] is ohi.dev, or the mirror in [`ENV_SEARCH_URL`], over
/// [`ReqwestHttp`]. [`Ohi::new`] takes any catalogue and [`Transport`], which is
/// how the MCP tool, the CLI and `batch` can each be handed a forged file in a
/// test.
#[derive(Clone)]
pub struct Ohi {
    config: CatalogConfig,
    transport: Arc<dyn Transport>,
    /// Searches and release metadata, each response at most [`METADATA_LIMIT`].
    catalog: AsyncCatalogClient,
    /// The URL every file `install` loads must start with, such as
    /// `https://api.ohi.dev/files/packages/`.
    files_prefix: String,
}

impl Ohi {
    pub fn new(config: CatalogConfig, transport: Arc<dyn Transport>) -> Result<Self, String> {
        let catalog = AsyncCatalogClient::with_http(
            &config,
            Limited {
                transport: transport.clone(),
                limit: METADATA_LIMIT,
            },
        )
        .map_err(|e| format!("invalid ohi settings: {e}"))?;
        // The SDK has just refused a search URL that doesn't end with SEARCH_PATH.
        let search_url = config.search_url.as_deref().unwrap_or(OHI_DEV_SEARCH_URL);
        let base = search_url.strip_suffix(SEARCH_PATH).unwrap_or(search_url);
        Ok(Ohi {
            files_prefix: format!("{base}/files/packages/"),
            config,
            transport,
            catalog,
        })
    }

    /// ohi.dev, or the mirror in [`ENV_SEARCH_URL`], unless [`ENV_SWITCH`]
    /// turns ohi off.
    pub fn from_env() -> Result<Self, String> {
        if !enabled() {
            return Err(format!("the ohi source is turned off ({ENV_SWITCH})"));
        }
        Ohi::new(config_from_env(), Arc::new(ReqwestHttp::new()?))
    }

    /// The URL every file `install` loads must start with.
    pub fn files_prefix(&self) -> &str {
        &self.files_prefix
    }

    /// Searches the latest release of each ontology. `domain` is an ohi domain
    /// id such as `health-and-medicine`; these differ from the curated
    /// catalogue's domains.
    pub async fn search(
        &self,
        query: &str,
        domain: Option<&str>,
    ) -> Result<serde_json::Value, String> {
        let q = if query.trim().is_empty() {
            "*"
        } else {
            query.trim()
        };
        let request = SearchRequest {
            per_page: Some(SEARCH_LIMIT),
            filter_by: domain.map(|d| format!("domains:=`{}`", d.replace('`', ""))),
            ..SearchRequest::new(q.to_owned())
        };
        let result = self
            .catalog
            .search(&request)
            .await
            .map_err(|e| format!("ohi search failed: {e}"))?;
        let hits: Vec<serde_json::Value> = result.hits.iter().map(hit_json).collect();
        Ok(serde_json::json!({
            "count": hits.len(),
            "total": result.total,
            "search_cutoff": result.search_cutoff,
            "hits": hits,
        }))
    }

    /// Resolves a reference, with or without a version, to one file of the
    /// release.
    ///
    /// Refused before any request: an id that is not a reference. Refused after
    /// the metadata arrives: a release of another ontology than the one asked
    /// for, and a file outside this catalogue's files.
    pub async fn resolve(&self, reference_text: &str) -> Result<OhiFile, String> {
        check_reference(reference_text)?;
        let publication = self
            .catalog
            .inspect(reference_text)
            .await
            .map_err(|e| format!("ohi could not resolve '{reference_text}': {e}"))?;
        let reference = reference(
            &publication.namespace,
            &publication.name,
            &publication.version,
        );
        let asked = reference_text.split('@').next().unwrap_or(reference_text);
        if asked != format!("{}/{}", publication.namespace, publication.name) {
            return Err(format!(
                "ohi answered '{reference_text}' with the release '{reference}', which is \
                 another ontology. Nothing was loaded."
            ));
        }
        let Some((artifact, format)) = choose_artifact(&publication) else {
            let formats: Vec<String> = publication
                .artifacts
                .iter()
                .map(|a| format_label(&a.format))
                .collect();
            return Err(format!(
                "ohi release '{reference}' has no standalone OWL file in Turtle or RDF/XML \
                 (it has: {})",
                formats.join(", ")
            ));
        };
        if !artifact.url.starts_with(&self.files_prefix) {
            return Err(format!(
                "ohi release '{reference}' lists its file at {}, outside the catalogue's \
                 files ({}). Nothing was loaded.",
                artifact.url, self.files_prefix
            ));
        }
        Ok(OhiFile {
            release_page: ohi::ohi_release_page(&publication),
            title: publication.title.clone(),
            base_url: publication.base_url.clone(),
            url: artifact.url.clone(),
            format,
            ohi_format: format_label(&artifact.format),
            upstream: artifact.origin == ArtifactOrigin::Upstream,
            sha256: artifact.sha256.to_ascii_lowercase(),
            size_bytes: artifact.size_bytes,
            licenses: publication.licenses.clone(),
            pin: pinned_reference(
                &publication.namespace,
                &publication.name,
                &publication.version,
            ),
            reference,
        })
    }

    /// Downloads the file and returns its text once [`check_bytes`] accepts it.
    ///
    /// The download may be no longer than the release metadata says: a
    /// `Content-Length` above `size_bytes` is refused before the body is read,
    /// and a body without one is read only until it passes `size_bytes`.
    pub async fn fetch(&self, file: &OhiFile) -> Result<String, String> {
        let download = AsyncCatalogClient::with_http(
            &self.config,
            Limited {
                transport: self.transport.clone(),
                limit: u64::try_from(file.size_bytes).unwrap_or(0),
            },
        )
        .map_err(|e| format!("invalid ohi settings: {e}"))?;
        let bytes = download
            .get(&file.url)
            .await
            .map_err(|e| format!("ohi download failed: {e}. Nothing was loaded."))?;
        check_bytes(file, &bytes)?;
        String::from_utf8(bytes).map_err(|e| format!("{} is not UTF-8: {e}", file.url))
    }
}

/// The name ohi gives a format, such as `owl-turtle`.
pub fn format_label(format: &Format) -> String {
    serde_json::to_value(format)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_else(|| format!("{format:?}"))
}

/// The RDF syntax to load a format with, or `None` if we don't load it as the
/// ontology. Only the OWL files are loaded: the RDFS file is a cut-down version
/// of the OWL one, SHACL shapes aren't a vocabulary, and LinkML and Ossie aren't
/// RDF.
pub fn loadable(format: &Format) -> Option<RdfFormat> {
    match format {
        Format::OwlTurtle => Some(RdfFormat::Turtle),
        Format::OwlRdfxml => Some(RdfFormat::RdfXml),
        _ => None,
    }
}

/// Turtle before RDF/XML, just to break the tie.
fn format_rank(format: &Format) -> u8 {
    match format {
        Format::OwlTurtle => 0,
        _ => 1,
    }
}

/// The file of a release that `install` loads, or `None` when it has none.
///
/// Only files that stand on their own count: an artifact whose `roots` list
/// other files needs those files too, and `install` loads just one. Then the
/// publisher's original (`UPSTREAM`) beats a file ohi converted, Turtle beats
/// RDF/XML, and the URL breaks any tie, so a release always gives the same
/// file.
pub fn choose_artifact(publication: &Publication) -> Option<(&Artifact, RdfFormat)> {
    publication
        .artifacts
        .iter()
        .filter(|a| a.roots.len() == 1 && a.roots[0] == a.url)
        .filter_map(|a| loadable(&a.format).map(|f| (a, f)))
        .min_by(|(a, _), (b, _)| {
            let key = |x: &Artifact| (x.origin != ArtifactOrigin::Upstream, format_rank(&x.format));
            key(a).cmp(&key(b)).then_with(|| a.url.cmp(&b.url))
        })
}

/// The reference of a release, such as `w3c/prov-o@2013`.
pub fn reference(namespace: &str, name: &str, version: &str) -> String {
    format!("{namespace}/{name}@{version}")
}

/// The reference that names exactly this release, now and after ohi publishes
/// a revision of it.
///
/// In ohi, `@2013` means the latest revision of 2013, so it moves when a
/// revision appears; `@2013-no-revision` is 2013 itself, and
/// `@2013-revision-<id>` is already exact. This follows the SDK's version-tag
/// rules.
pub fn pinned_reference(namespace: &str, name: &str, version: &str) -> String {
    let exact = version.find(REVISION_SEPARATOR).is_some_and(|at| at > 0)
        && !version.ends_with(NO_REVISION_SUFFIX);
    if exact {
        reference(namespace, name, version)
    } else {
        reference(namespace, name, &format!("{version}{NO_REVISION_SUFFIX}"))
    }
}

/// One search hit as `onto_marketplace search` reports it.
pub fn hit_json(hit: &SearchHit) -> serde_json::Value {
    let formats: Vec<String> = hit.formats.iter().map(format_label).collect();
    serde_json::json!({
        "id": reference(&hit.namespace, &hit.name, &hit.version),
        "name": hit.title,
        "description": hit.description,
        "domains": hit.domains.clone().unwrap_or_default(),
        "formats": formats,
        "installable": hit.formats.iter().any(|f| loadable(f).is_some()),
        "licenses": hit.licenses,
        "release_page": ohi::ohi_release_page(hit),
        "source": "ohi",
    })
}

/// One release resolved to the file `install` loads.
#[derive(Debug, Clone)]
pub struct OhiFile {
    /// `namespace/name@version` of the release that was picked, as ohi labels
    /// it. It can differ from the request: no version means the latest
    /// release, and `@2013` means the latest revision of 2013.
    pub reference: String,
    /// The reference that loads exactly this release again, even after ohi
    /// publishes a revision of it, such as `w3c/prov-o@2013-no-revision`
    /// ([`pinned_reference`]). Compare [`OhiFile::sha256`] to be sure of the
    /// file.
    pub pin: String,
    pub title: String,
    pub base_url: String,
    pub release_page: String,
    pub url: String,
    pub format: RdfFormat,
    pub ohi_format: String,
    pub upstream: bool,
    pub sha256: String,
    pub size_bytes: i64,
    pub licenses: Vec<String>,
}

impl OhiFile {
    /// The fields an install result carries about the file.
    pub fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "reference": self.reference,
            "pin": self.pin,
            "base_url": self.base_url,
            "release_page": self.release_page,
            "file": self.url,
            "format": self.ohi_format,
            "origin": if self.upstream { "UPSTREAM" } else { "GENERATED" },
            "sha256": self.sha256,
            "size_bytes": self.size_bytes,
            "licenses": self.licenses,
            "sha256_matches_release_metadata": true,
        })
    }

    /// The licences as one string, the shape `license` has for curated and
    /// community packs, or `None` when the release names none.
    pub fn license(&self) -> Option<String> {
        (!self.licenses.is_empty()).then(|| self.licenses.join(", "))
    }
}

/// Refuses bytes whose size or sha256 differ from the release metadata.
pub fn check_bytes(file: &OhiFile, bytes: &[u8]) -> Result<(), String> {
    if i64::try_from(bytes.len()).ok() != Some(file.size_bytes) {
        return Err(format!(
            "{} is {} bytes, but ohi release '{}' says it should be {}. Nothing was loaded.",
            file.url,
            bytes.len(),
            file.reference,
            file.size_bytes
        ));
    }
    let actual = hex(&Sha256::digest(bytes));
    if actual != file.sha256 {
        return Err(format!(
            "the sha256 of {} is {actual}, but ohi release '{}' says it should be {}. \
             Nothing was loaded.",
            file.url, file.reference, file.sha256
        ));
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
