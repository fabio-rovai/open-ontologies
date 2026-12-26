// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! A document's text cut into chunks of about 4,000 characters, each a
//! contiguous span of the text with its offsets and, for a PDF, its page.
//!
//! A chunk ends at a paragraph break where it can. A paragraph longer than a
//! chunk is cut at sentence ends, and a sentence longer than a chunk at a space.
//! Offsets count characters, not bytes, so slicing the document's text at a
//! chunk's `start` and `end` gives back exactly the chunk's text. A chunk never
//! crosses a page.

use serde::Serialize;

use super::readers::{Document, Page};

/// About how many characters a chunk holds.
pub const CHUNK_CHARS: usize = 4000;

/// How many hex digits of the document's SHA-256 a chunk id carries.
pub const ID_HEX: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Chunk {
    pub index: usize,
    /// Offset of the first character, in characters into the document's text.
    pub start: usize,
    /// Offset just past the last character.
    pub end: usize,
    /// The PDF page the chunk is on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
    pub text: String,
}

/// `<first 16 hex of the document's SHA-256>:<index>`.
pub fn chunk_id(sha256: &str, index: usize) -> String {
    format!("{}:{index}", &sha256[..ID_HEX.min(sha256.len())])
}

/// The hash prefix and index a chunk id names, or `None` when it is not one.
pub fn parse_chunk_id(id: &str) -> Option<(String, usize)> {
    let (prefix, index) = id.trim().split_once(':')?;
    let ok = prefix.len() == ID_HEX && prefix.chars().all(|c| c.is_ascii_hexdigit());
    let index = index.parse().ok()?;
    ok.then(|| (prefix.to_ascii_lowercase(), index))
}

/// The chunks of a document, at the default size.
pub fn chunk_document(doc: &Document) -> Vec<Chunk> {
    chunk_text(&doc.text, &doc.pages, CHUNK_CHARS)
}

/// Cut `text` into chunks of at most about `target` characters. With `pages`,
/// each page is cut on its own and its chunks carry its number.
pub fn chunk_text(text: &str, pages: &[Page], target: usize) -> Vec<Chunk> {
    let target = target.max(1);
    let chars: Vec<char> = text.chars().collect();
    let regions: Vec<(usize, usize, Option<u32>)> = if pages.is_empty() {
        vec![(0, chars.len(), None)]
    } else {
        pages
            .iter()
            .map(|p| {
                (
                    p.start.min(chars.len()),
                    p.end.min(chars.len()),
                    Some(p.number),
                )
            })
            .collect()
    };
    let mut chunks = Vec::new();
    for (start, end, page) in regions {
        let mut pieces = Vec::new();
        for (ps, pe) in paragraphs(&chars, start, end) {
            if pe - ps <= target {
                pieces.push((ps, pe));
            } else {
                for (ss, se) in sentences(&chars, ps, pe) {
                    if se - ss <= target {
                        pieces.push((ss, se));
                    } else {
                        pieces.extend(hard_split(&chars, ss, se, target));
                    }
                }
            }
        }
        let mut current: Option<(usize, usize)> = None;
        for (ps, pe) in pieces {
            current = match current {
                Some((cs, _)) if pe - cs <= target => Some((cs, pe)),
                Some(done) => {
                    push(&mut chunks, &chars, done, page);
                    Some((ps, pe))
                }
                None => Some((ps, pe)),
            };
        }
        if let Some(done) = current {
            push(&mut chunks, &chars, done, page);
        }
    }
    chunks
}

fn push(chunks: &mut Vec<Chunk>, chars: &[char], (start, end): (usize, usize), page: Option<u32>) {
    chunks.push(Chunk {
        index: chunks.len(),
        start,
        end,
        page,
        text: chars[start..end].iter().collect(),
    });
}

/// The span `start..end` with whitespace trimmed from both ends, or `None`
/// when nothing is left.
fn trimmed(chars: &[char], mut start: usize, mut end: usize) -> Option<(usize, usize)> {
    while start < end && chars[start].is_whitespace() {
        start += 1;
    }
    while end > start && chars[end - 1].is_whitespace() {
        end -= 1;
    }
    (start < end).then_some((start, end))
}

/// The paragraphs of `start..end`: spans separated by a line that is empty or
/// only whitespace.
fn paragraphs(chars: &[char], start: usize, end: usize) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut para_start = start;
    let mut i = start;
    while i < end {
        if chars[i] == '\n' {
            // A break is a newline, then only whitespace, then another newline.
            let mut j = i + 1;
            while j < end && chars[j] != '\n' && chars[j].is_whitespace() {
                j += 1;
            }
            if j < end && chars[j] == '\n' {
                if let Some(span) = trimmed(chars, para_start, i) {
                    out.push(span);
                }
                para_start = j + 1;
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
    if let Some(span) = trimmed(chars, para_start, end) {
        out.push(span);
    }
    out
}

/// The sentences of `start..end`: cut after `.`, `!` or `?`, and any closing
/// quotes or brackets after it, when whitespace follows.
fn sentences(chars: &[char], start: usize, end: usize) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut s = start;
    let mut i = start;
    while i < end {
        if matches!(chars[i], '.' | '!' | '?') {
            let mut j = i + 1;
            while j < end && matches!(chars[j], '"' | '\'' | ')' | ']' | '\u{2019}' | '\u{201d}') {
                j += 1;
            }
            if j < end && chars[j].is_whitespace() {
                if let Some(span) = trimmed(chars, s, j) {
                    out.push(span);
                }
                s = j;
                i = j;
                continue;
            }
        }
        i += 1;
    }
    if let Some(span) = trimmed(chars, s, end) {
        out.push(span);
    }
    out
}

/// `start..end` in pieces of at most `target` characters, each cut at the last
/// whitespace that keeps it under the limit, or at the limit when there is none.
fn hard_split(chars: &[char], start: usize, end: usize, target: usize) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut s = start;
    while end - s > target {
        let limit = s + target;
        let cut = (s + 1..limit)
            .rev()
            .find(|&k| chars[k].is_whitespace())
            .unwrap_or(limit);
        if let Some(span) = trimmed(chars, s, cut) {
            out.push(span);
        }
        s = cut;
        while s < end && chars[s].is_whitespace() {
            s += 1;
        }
    }
    if let Some(span) = trimmed(chars, s, end) {
        out.push(span);
    }
    out
}
