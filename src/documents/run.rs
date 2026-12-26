// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! `open-ontologies read`: every chunk still to extract goes to the
//! endpoint, a few at a time, each with the terms already in use. Once every
//! chunk is back, one settling request asks which of the new predicates and
//! names mean the same as another, the gate checks the answer, and what
//! passes goes into the store under the settled terms. The report covers the
//! documents named.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};

use super::client::{Client, ModelSettings};
use super::normalise::normalise;
use super::readers::list_documents;
use super::report::plural;
use super::resolve::{ChunkCache, Extracted};
use super::session::{self, Status};
use super::settle::{self, Resolver, Settling, Taken, Terms};
use super::store::{self, DocumentRecord};
use super::vocab::Vocabulary;
use super::{Scope, extract, gates, names, report_on};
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
    /// Ask which new predicates and names mean the same as another before
    /// the facts are stored.
    pub settle: bool,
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
        scope.settling = Some(extract_all(graph, &vocab, &work, opts).await?);
    }
    let mut out = report_on(graph, &scope)?;
    out["checks"] = session::checks(graph, &vocab);
    Ok(out)
}

type Done = (usize, Result<Vec<Value>, String>, (usize, usize));

async fn extract_all(
    graph: &Arc<GraphStore>,
    vocab: &Vocabulary,
    work: &[(DocumentRecord, Arc<Extracted>, usize)],
    opts: &ReadOptions,
) -> anyhow::Result<Settling> {
    let client = Arc::new(Client::new(
        opts.settings.clone(),
        opts.timeout,
        opts.max_tokens,
    )?);
    let instructions = Arc::new(extract::instructions(graph, vocab));
    // The store's terms, and each chunk's as it comes back, so that a chunk
    // sent later is shown the terms the earlier ones used.
    let terms = Arc::new(Mutex::new(Terms::from_store(graph)?));
    let shared_vocab = Arc::new(vocab.clone());
    let permits = Arc::new(tokio::sync::Semaphore::new(opts.jobs.max(1)));
    let mut tasks = tokio::task::JoinSet::new();
    for (k, (record, extracted, index)) in work.iter().enumerate() {
        let passage = extract::passage(&record.file_name(), &extracted.chunks[*index]);
        let (client, instructions, permits, terms, vocab, extracted) = (
            client.clone(),
            instructions.clone(),
            permits.clone(),
            terms.clone(),
            shared_vocab.clone(),
            extracted.clone(),
        );
        let (index, base) = (*index, opts.base.clone());
        tasks.spawn(async move {
            let _permit = permits.acquire_owned().await;
            let prompt = {
                let t = terms.lock().unwrap_or_else(|e| e.into_inner());
                format!("{instructions}{}", extract::terms_section(&t))
            };
            let result = client.extract(&prompt, &passage).await;
            let mut tally: (usize, usize) = (0, 0);
            if let Ok(facts) = &result {
                let normalised = normalise(&extracted.chunks[index].text);
                let mut t = terms.lock().unwrap_or_else(|e| e.into_inner());
                for raw in facts {
                    match gates::check(raw, &normalised, &vocab, &base) {
                        Ok(acc) => {
                            t.add(&acc);
                            tally.0 += 1;
                        }
                        Err(_) => tally.1 += 1,
                    }
                }
            }
            let done: Done = (k, result, tally);
            done
        });
    }
    if opts.progress {
        eprintln!(
            "Extracting {} through {}, {} at a time.",
            plural(work.len(), "chunk", "chunks"),
            opts.settings.base_url,
            opts.jobs.max(1)
        );
    }
    let mut replies: Vec<Option<Vec<Value>>> = vec![None; work.len()];
    let mut done = 0usize;
    while let Some(joined) = tasks.join_next().await {
        let (k, result, (kept, dropped)) = joined?;
        let (record, _, index) = &work[k];
        let note = match result {
            Ok(facts) => {
                replies[k] = Some(facts);
                format!("{kept} kept, {dropped} dropped")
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
    let terms = terms.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let settling = if opts.settle {
        settle_terms(&client, &terms, vocab, opts).await
    } else {
        Settling {
            off: true,
            ..Default::default()
        }
    };
    let resolver = Resolver::build(&opts.base, &terms, &settling.gated);
    for (k, facts) in replies.iter().enumerate() {
        if let Some(facts) = facts {
            let (record, extracted, index) = &work[k];
            store::add_chunk_settled(
                graph,
                vocab,
                &opts.base,
                record,
                &extracted.chunks[*index],
                facts,
                &resolver,
            )?;
        }
    }
    Ok(settling)
}

/// Ask which new predicates and names mean the same as another, and gate
/// each answer. A failed request or an answer that cannot be read settles
/// nothing and is recorded; it never stops the reading.
async fn settle_terms(
    client: &Client,
    terms: &Terms,
    vocab: &Vocabulary,
    opts: &ReadOptions,
) -> Settling {
    let entities_only = matches!(vocab, Vocabulary::Ontology(_));
    let requests = settle::requests(terms, entities_only);
    let mut settling = Settling::default();
    if requests.is_empty() {
        return settling;
    }
    if opts.progress {
        let (p, e) = requests.iter().fold((0, 0), |(p, e), r| {
            let (rp, re) = r.asks();
            (p + rp, e + re)
        });
        eprintln!(
            "Asking whether any of {} and {} mean the same as another term.",
            plural(p, "new predicate", "new predicates"),
            plural(e, "new name", "new names")
        );
    }
    let mut taken = Taken::default();
    for r in &requests {
        settling.requests += 1;
        match client.ask(settle::SETTLE_RULES, &settle::message(r)).await {
            Ok(reply) => settling.gated.extend(settle::gate(&reply, r, &mut taken)),
            Err(why) => settling.failed.push(why),
        }
    }
    if opts.progress {
        let g = &settling.gated;
        eprintln!(
            "  {} accepted, {} refused{}",
            plural(g.relations.len() + g.entities.len(), "group", "groups"),
            g.refused.len(),
            settling
                .not_settled()
                .first()
                .map(|w| format!("; not settled: {w}"))
                .unwrap_or_default()
        );
    }
    settling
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
