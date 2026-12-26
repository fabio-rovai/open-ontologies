// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! `open-ontologies read`: every chunk still to extract goes to the
//! endpoint, a few at a time, and what comes back goes through the gates into
//! the store. The report covers the documents named.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};

use super::client::{Client, ModelSettings};
use super::readers::list_documents;
use super::resolve::{ChunkCache, Extracted};
use super::session::{self, Status};
use super::store::{self, DocumentRecord};
use super::vocab::Vocabulary;
use super::{Scope, extract, names, report_on};
use crate::graph::GraphStore;

/// How `read` runs.
pub struct ReadOptions {
    pub settings: ModelSettings,
    /// Base IRI entities are named under.
    pub base: String,
    /// Chunks sent at a time.
    pub jobs: usize,
    /// How long to wait for each reply.
    pub timeout: Duration,
    pub max_tokens: u32,
    /// Print a line to stderr as each chunk comes back.
    pub progress: bool,
}

/// Read the documents under `paths` into `graph` and report on them.
pub async fn read(
    graph: &Arc<GraphStore>,
    paths: &[PathBuf],
    opts: &ReadOptions,
) -> anyhow::Result<Value> {
    let cache = ChunkCache::new();
    let listing = list_documents(paths);
    let mut scope = Scope {
        only: Some(BTreeSet::new()),
        skipped: listing
            .skipped
            .iter()
            .map(|s| json!({"path": s.path, "reason": s.reason}))
            .collect(),
        ..Default::default()
    };
    let mut work: Vec<(DocumentRecord, Arc<Extracted>, usize)> = Vec::new();
    for file in &listing.files {
        match session::open(graph, &cache, file) {
            Ok(opened) => {
                if opened.status == Status::AlreadyRead {
                    scope.already_read += 1;
                }
                scope
                    .statuses
                    .insert(opened.record.path.clone(), opened.status.words());
                if let Some(only) = scope.only.as_mut() {
                    only.insert(opened.record.path.clone());
                }
                for index in opened.pending() {
                    work.push((opened.record.clone(), opened.extracted.clone(), index));
                }
            }
            Err(e) => scope
                .skipped
                .push(json!({"path": file.display().to_string(), "reason": e.to_string()})),
        }
    }
    let vocab = Vocabulary::load(graph, &names::terms_namespace(&opts.base))?;
    if !work.is_empty() {
        extract_all(graph, &vocab, &work, opts).await?;
    }
    let mut out = report_on(graph, &scope)?;
    out["checks"] = session::checks(graph, &vocab);
    Ok(out)
}

async fn extract_all(
    graph: &Arc<GraphStore>,
    vocab: &Vocabulary,
    work: &[(DocumentRecord, Arc<Extracted>, usize)],
    opts: &ReadOptions,
) -> anyhow::Result<()> {
    let client = Arc::new(Client::new(
        opts.settings.clone(),
        opts.timeout,
        opts.max_tokens,
    )?);
    let instructions = Arc::new(extract::instructions(graph, vocab));
    let permits = Arc::new(tokio::sync::Semaphore::new(opts.jobs.max(1)));
    let mut tasks = tokio::task::JoinSet::new();
    for (k, (record, extracted, index)) in work.iter().enumerate() {
        let passage = extract::passage(&record.file_name(), &extracted.chunks[*index]);
        let (client, instructions, permits) =
            (client.clone(), instructions.clone(), permits.clone());
        tasks.spawn(async move {
            let _permit = permits.acquire_owned().await;
            (k, client.extract(&instructions, &passage).await)
        });
    }
    if opts.progress {
        eprintln!(
            "Extracting {} through {}, {} at a time.",
            super::report::plural(work.len(), "chunk", "chunks"),
            opts.settings.base_url,
            opts.jobs.max(1)
        );
    }
    let mut done = 0usize;
    while let Some(joined) = tasks.join_next().await {
        let (k, result) = joined?;
        let (record, extracted, index) = &work[k];
        let chunk = &extracted.chunks[*index];
        let note = match result {
            Ok(facts) => {
                let outcome = store::add_chunk(graph, vocab, &opts.base, record, chunk, &facts)?;
                format!(
                    "{} kept, {} dropped",
                    outcome.accepted.len(),
                    outcome.rejected.len()
                )
            }
            Err(why) => {
                store::mark_failed(graph, record, *index, &why)?;
                format!("failed: {why}")
            }
        };
        done += 1;
        if opts.progress {
            let mut err = std::io::stderr().lock();
            let _ = writeln!(
                err,
                "  {done}/{} {} chunk {}: {note}",
                work.len(),
                record.file_name(),
                index
            );
        }
    }
    Ok(())
}

/// What `--out` writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutFormat {
    /// `.ttl`: Turtle, the facts alone.
    Turtle,
    /// `.trig`: TriG, the facts and the sources graph.
    TriG,
}

/// The format `--out` writes for `path`, from its extension.
pub fn out_format(path: &std::path::Path) -> Result<OutFormat, String> {
    match path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .as_deref()
    {
        Some("ttl") => Ok(OutFormat::Turtle),
        Some("trig") => Ok(OutFormat::TriG),
        _ => Err(format!(
            "--out writes Turtle to a .ttl file (the facts alone) or TriG to a .trig file (the facts and their sources), and {} is neither",
            path.display()
        )),
    }
}

/// Write the graph to `path` as `--out` does: the default graph alone as
/// Turtle, or the default graph and the sources graph as TriG.
pub fn write_out(graph: &GraphStore, path: &std::path::Path) -> anyhow::Result<OutFormat> {
    let format = out_format(path).map_err(anyhow::Error::msg)?;
    let text = match format {
        OutFormat::Turtle => graph.serialize_selected(&[], "turtle")?,
        OutFormat::TriG => graph.serialize_selected(&[crate::graph::SOURCES_GRAPH], "trig")?,
    };
    std::fs::write(path, text)?;
    Ok(format)
}
