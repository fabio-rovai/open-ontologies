// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! A chunk id back to its text, by reading the file again.
//!
//! A chunk id names a document by the first 16 hex digits of its SHA-256 and a
//! chunk by its index. Resolving one reads the file at the path it was read
//! from and hashes its bytes: a file that has changed since makes every chunk id
//! handed out for it stale, and the id is refused with that reason rather than
//! resolved against text the facts were not drawn from. The cache keeps the
//! extracted text and chunks of each hash so a PDF is not parsed again for
//! every chunk, but nothing depends on it: an empty cache resolves the same ids
//! to the same chunks.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use super::chunk::{Chunk, chunk_document, parse_chunk_id};
use super::readers::{Document, Format, read_bytes, sha256_hex};

/// A document's text and its chunks.
#[derive(Debug)]
pub struct Extracted {
    pub doc: Document,
    pub chunks: Vec<Chunk>,
}

impl Extracted {
    pub fn new(doc: Document) -> Self {
        let chunks = chunk_document(&doc);
        Self { doc, chunks }
    }
}

/// Why a chunk id did not resolve.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResolveError {
    /// Not of the form `<16 hex>:<index>`.
    Malformed,
    /// No document read into this store has that hash.
    Unknown,
    /// The document has changed, or gone, since the chunk was handed out.
    Stale(String),
    /// The document is there and unchanged and cannot be read.
    Unreadable(String),
    /// The document has fewer chunks than the index.
    NoSuchChunk(usize),
}

impl std::fmt::Display for ResolveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ResolveError::Malformed => {
                write!(f, "not a chunk id: expected <16 hex digits>:<index>")
            }
            ResolveError::Unknown => {
                write!(f, "no document read into this store has this chunk id")
            }
            ResolveError::Stale(why) => write!(f, "stale chunk id: {why}"),
            ResolveError::Unreadable(why) => write!(f, "{why}"),
            ResolveError::NoSuchChunk(n) => write!(f, "the document has no chunk {n}"),
        }
    }
}

/// The most documents the cache keeps before it starts again.
const CACHE_DOCUMENTS: usize = 64;

/// Extracted documents by the SHA-256 of their bytes.
#[derive(Default)]
pub struct ChunkCache {
    by_sha: Mutex<HashMap<String, Arc<Extracted>>>,
}

impl ChunkCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// Keep `extracted` for later resolutions and hand it back shared.
    pub fn keep(&self, extracted: Extracted) -> Arc<Extracted> {
        let shared = Arc::new(extracted);
        let mut map = self.by_sha.lock().unwrap_or_else(|e| e.into_inner());
        if map.len() >= CACHE_DOCUMENTS {
            map.clear();
        }
        map.insert(shared.doc.sha256.clone(), shared.clone());
        shared
    }

    fn cached(&self, sha256: &str) -> Option<Arc<Extracted>> {
        self.by_sha
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(sha256)
            .cloned()
    }

    /// Resolve `chunk_id` against the document read from `path` with hash
    /// `expected_sha256`, reading the file again to check that it has not
    /// changed. Returns the document and the chunk's index in it.
    pub fn resolve(
        &self,
        chunk_id: &str,
        path: &Path,
        expected_sha256: &str,
    ) -> Result<(Arc<Extracted>, usize), ResolveError> {
        let (prefix, index) = parse_chunk_id(chunk_id).ok_or(ResolveError::Malformed)?;
        if !expected_sha256.starts_with(&prefix) {
            return Err(ResolveError::Unknown);
        }
        let bytes = std::fs::read(path).map_err(|e| {
            ResolveError::Stale(format!(
                "{} can no longer be read ({e}), so the chunk cannot be checked",
                path.display()
            ))
        })?;
        let sha256 = sha256_hex(&bytes);
        if sha256 != expected_sha256 {
            return Err(ResolveError::Stale(format!(
                "{} has changed since this chunk was handed out (its SHA-256 was {}, it is now {}); read it again",
                path.display(),
                &expected_sha256[..16.min(expected_sha256.len())],
                &sha256[..16],
            )));
        }
        let extracted = match self.cached(&sha256) {
            Some(e) if e.doc.path == path => e,
            _ => {
                let format = Format::of(path).ok_or_else(|| {
                    ResolveError::Unreadable(format!("{} is not a document format", path.display()))
                })?;
                let doc = read_bytes(path, &bytes, format)
                    .map_err(|e| ResolveError::Unreadable(e.to_string()))?;
                self.keep(Extracted::new(doc))
            }
        };
        if index >= extracted.chunks.len() {
            return Err(ResolveError::NoSuchChunk(index));
        }
        Ok((extracted, index))
    }
}
