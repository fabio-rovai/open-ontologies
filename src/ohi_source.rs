// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! ohi releases, the third source of `onto_marketplace`.
//!
//! The curated catalogue and the community registry only store a URL, with no
//! version or hash, so the same id can load a different file next time.
//! [ohi](https://ohi.dev) is an open catalogue of ontology releases. Each
//! release has a reference like `w3c/prov-o@2013`, doesn't change after it's
//! published, and lists the sha256 and size of every file. This module searches
//! ohi, picks one file from a release, and checks its sha256 and size before
//! anything is loaded.
//!
//! We trust the release metadata as ohi serves it. A matching hash means we got
//! the file ohi published, not that the ontology is correct; use
//! `onto_defects` and `onto_dlp_boundary` for that.
//!
//! Curated and community ids are `[a-z0-9-]` and ohi references always contain
//! a `/`, so an id with a `/` is an ohi reference.
//!
//! HTTP goes through the `reqwest` client this crate already uses, so the SDK's
//! own `ureq` and `reqwest 0.13` clients are turned off.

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

/// Whether `id` is an ohi reference rather than a curated or community id.
pub fn is_reference(id: &str) -> bool {
    id.contains('/')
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

/// [`AsyncHttpClient`] over the `reqwest` client of this crate.
///
/// The SDK asks for no redirects, no retries and `Accept-Encoding: identity`, so
/// that we hash exactly what the server sent.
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

impl AsyncHttpClient for ReqwestHttp {
    fn get<'a>(
        &'a self,
        url: &'a str,
        timeout: Duration,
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
            let body = response.bytes().await.map(Vec::from).map_err(http_error);
            Ok(HttpResponse {
                status,
                content_encoding,
                body,
            })
        })
    }
}

fn http_error(e: reqwest::Error) -> HttpError {
    if e.is_timeout() {
        HttpError::Timeout(e.into())
    } else {
        HttpError::Transfer(e.into())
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

/// A client for the configured catalog, or the reason there is none.
pub fn client() -> Result<AsyncCatalogClient, String> {
    if !enabled() {
        return Err(format!("the ohi source is turned off ({ENV_SWITCH})"));
    }
    AsyncCatalogClient::with_http(&config_from_env(), ReqwestHttp::new()?)
        .map_err(|e| format!("invalid ohi settings: {e}"))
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

/// Searches the latest release of each ontology. `domain` is an ohi domain id
/// such as `health-and-medicine`; these differ from the curated catalogue's
/// domains.
pub async fn search(
    client: &AsyncCatalogClient,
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
    let result = client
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

/// One release resolved to the file `install` loads.
#[derive(Debug, Clone)]
pub struct OhiFile {
    /// `namespace/name@version` of the exact release that was picked. It can
    /// differ from the request: no version means the latest release, and
    /// `@2013` means the latest revision of 2013. Use this to get the same
    /// file again.
    pub reference: String,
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
            "base_url": self.base_url,
            "release_page": self.release_page,
            "file": self.url,
            "format": self.ohi_format,
            "origin": if self.upstream { "UPSTREAM" } else { "GENERATED" },
            "sha256": self.sha256,
            "size_bytes": self.size_bytes,
            "sha256_matches_release_metadata": true,
        })
    }
}

/// Resolves a reference, with or without a version, to one file of the release.
pub async fn resolve(client: &AsyncCatalogClient, reference_text: &str) -> Result<OhiFile, String> {
    let publication = client
        .inspect(reference_text)
        .await
        .map_err(|e| format!("ohi could not resolve '{reference_text}': {e}"))?;
    let reference = reference(
        &publication.namespace,
        &publication.name,
        &publication.version,
    );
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
        reference,
    })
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

/// Downloads the file and returns its text once [`check_bytes`] accepts it.
pub async fn fetch(client: &AsyncCatalogClient, file: &OhiFile) -> Result<String, String> {
    let bytes = client
        .get(&file.url)
        .await
        .map_err(|e| format!("ohi download failed: {e}"))?;
    check_bytes(file, &bytes)?;
    String::from_utf8(bytes).map_err(|e| format!("{} is not UTF-8: {e}", file.url))
}
