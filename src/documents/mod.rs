// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! Documents in, a knowledge graph out, in which every fact carries the
//! sentence it came from.
//!
//! [`readers`] turns a file into text, [`chunk`] cuts the text into chunks
//! with their offsets and pages, and [`resolve`] turns a chunk id back into
//! its chunk, refusing one whose file has changed since it was handed out.

pub mod chunk;
pub mod readers;
pub mod resolve;
