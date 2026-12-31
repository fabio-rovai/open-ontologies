// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A single field-to-predicate mapping within a `MappingConfig`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldMapping {
    pub field: String,
    pub predicate: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub datatype: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    #[serde(default)]
    pub lookup: bool,
}

/// Configuration that describes how structured data rows map to RDF triples.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MappingConfig {
    pub base_iri: String,
    pub id_field: String,
    pub class: String,
    pub mappings: Vec<FieldMapping>,
}

const RDF_TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
const XSD_STRING: &str = "http://www.w3.org/2001/XMLSchema#string";
const XSD_BOOLEAN: &str = "http://www.w3.org/2001/XMLSchema#boolean";

impl MappingConfig {
    /// Generate a naive 1:1 mapping from column headers.
    ///
    /// The first column becomes the `id_field`. Every column gets an
    /// `xsd:string` predicate under `{base_iri}ont#`.
    pub fn from_headers(headers: &[String], base_iri: &str, class: &str) -> Self {
        let id_field = headers
            .first()
            .cloned()
            .unwrap_or_else(|| "id".to_string());

        let mappings = headers
            .iter()
            .map(|h| FieldMapping {
                field: h.clone(),
                predicate: format!("{}ont#{}", base_iri, sanitize_iri(h)),
                datatype: Some(XSD_STRING.to_string()),
                class: None,
                lookup: false,
            })
            .collect();

        Self {
            base_iri: base_iri.to_string(),
            id_field,
            class: class.to_string(),
            mappings,
        }
    }

    /// Generate a 1:1 mapping for `rows` that keeps different rows apart.
    ///
    /// The first column stays the `id_field` unless two different rows share a
    /// value in it. Then it is the first column named like an identifier that
    /// is filled and different in every row. With no such column, every row
    /// gets an ID in a new field, made as `induce` makes it: the stem of `path`,
    /// a hyphen and the 1-based row number.
    ///
    /// The mapping alone cannot make those IDs again. Used on rows without the
    /// field, it gives each row a random subject.
    pub fn from_rows(
        rows: &mut [HashMap<String, String>],
        headers: &[String],
        path: &str,
        base_iri: &str,
        class: &str,
    ) -> Self {
        let mut mapping = Self::from_headers(headers, base_iri, class);
        if keeps_rows_apart(rows, &mapping.id_field) {
            return mapping;
        }
        let identifier = headers.iter().find(|h| {
            crate::induce::named_like_identifier(h)
                && rows.iter().all(|row| row.get(*h).is_some_and(|v| !v.trim().is_empty()))
                && keeps_rows_apart(rows, h)
        });
        mapping.id_field = match identifier {
            Some(header) => header.clone(),
            None => {
                let field = crate::induce::row_number_field(rows, headers);
                let stem = std::path::Path::new(path)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Row");
                let prefix = crate::induce::source_id_prefix(stem);
                for (index, row) in rows.iter_mut().enumerate() {
                    row.insert(field.clone(), format!("{prefix}-{}", index + 1));
                }
                field
            }
        };
        mapping
    }

    /// Convert a single data row to a list of N-Triples lines.
    ///
    /// Produces:
    /// - An `rdf:type` triple linking the subject to `self.class`
    /// - One triple per mapped field that has a non-empty value in the row
    ///
    /// Lookup fields produce IRI objects; typed fields produce typed literals;
    /// everything else produces plain literals.
    pub fn row_to_triples(&self, row: &HashMap<String, String>) -> Vec<String> {
        let subject_id = row
            .get(&self.id_field)
            .filter(|v| !v.is_empty())
            .map(|v| sanitize_iri(v))
            .unwrap_or_else(rand_id);

        let subject = format!("<{}{}>", self.base_iri, subject_id);
        let mut triples = Vec::new();

        // rdf:type triple
        triples.push(format!("{} <{}> <{}> .", subject, RDF_TYPE, self.class));

        for mapping in &self.mappings {
            let value = match row.get(&mapping.field) {
                Some(v) if !v.is_empty() => v,
                _ => continue,
            };

            let object = if mapping.lookup {
                // Lookup field: produce an IRI object
                format!("<{}{}>", self.base_iri, sanitize_iri(value))
            } else if let Some(ref dt) = mapping.datatype {
                // Typed literal, when the cell is in the datatype's lexical
                // space. A cell that is not is minted as a plain string rather
                // than an ill-typed literal: `"cheap"^^xsd:integer` answers
                // xsd:integer to DATATYPE() and slips past every sh:datatype
                // check, `"cheap"` is caught by the first one. Datatypes this
                // crate cannot parse keep the declared type.
                let ok = crate::induce::Dt::from_iri(dt).is_none_or(|d| d.accepts(value));
                if ok {
                    // The probe admits spreadsheet-style Boolean words, but
                    // their RDF lexical spelling is lowercase.
                    let lexical = match (dt.as_str(), value.trim()) {
                        (XSD_BOOLEAN, "true" | "True" | "TRUE") => "true",
                        (XSD_BOOLEAN, "false" | "False" | "FALSE") => "false",
                        _ => value.as_str(),
                    };
                    format!("\"{}\"^^<{}>", escape_ntriples(lexical), dt)
                } else {
                    format!("\"{}\"", escape_ntriples(value))
                }
            } else {
                // Plain literal
                format!("\"{}\"", escape_ntriples(value))
            };

            triples.push(format!("{} <{}> {} .", subject, mapping.predicate, object));
        }

        triples
    }

    /// Convert multiple rows to a single N-Triples string.
    pub fn rows_to_ntriples(&self, rows: &[HashMap<String, String>]) -> String {
        rows.iter()
            .flat_map(|row| self.row_to_triples(row))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// Whether no two different rows get the same subject from `field`. A row with
/// no value there gets a subject of its own, and a line written twice is one row.
fn keeps_rows_apart(rows: &[HashMap<String, String>], field: &str) -> bool {
    let mut seen: HashMap<String, &HashMap<String, String>> = HashMap::new();
    rows.iter().all(|row| match row.get(field) {
        Some(value) if !value.is_empty() => {
            *seen.entry(sanitize_iri(value)).or_insert(row) == row
        }
        _ => true,
    })
}

/// Replace invalid IRI characters and encode literal percent signs.
/// Existing percent escapes remain unchanged.
fn sanitize_iri(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match c {
            '%' => {
                let mut following = chars.clone();
                let encoded = matches!(following.next(), Some(c) if c.is_ascii_hexdigit())
                    && matches!(following.next(), Some(c) if c.is_ascii_hexdigit());
                if encoded {
                    out.push('%');
                } else {
                    out.push_str("%25");
                }
            }
            ' ' | '"' | '<' | '>' | '{' | '}' | '|' | '\\' | '^' | '`' | '?' => out.push('_'),
            c if c.is_ascii_control() => out.push('_'),
            _ => out.push(c),
        }
    }
    out
}

/// Escape characters that are special in N-Triples string literals.
fn escape_ntriples(s: &str) -> String {
    s.chars()
        .flat_map(|c| match c {
            '\\' => vec!['\\', '\\'],
            '"' => vec!['\\', '"'],
            '\n' => vec!['\\', 'n'],
            '\r' => vec!['\\', 'r'],
            '\t' => vec!['\\', 't'],
            _ => vec![c],
        })
        .collect()
}

/// Generate a unique fallback ID using process, wall-clock, and atomic sequence components.
fn rand_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::SystemTime;
    static NEXT_ID: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    auto_id(
        std::process::id(),
        nanos,
        NEXT_ID.fetch_add(1, Ordering::Relaxed),
    )
}

fn auto_id(process_id: u32, timestamp_nanos: u128, sequence: u64) -> String {
    format!("_auto_{process_id}_{timestamp_nanos}_{sequence}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitize_iri() {
        assert_eq!(sanitize_iri("hello world"), "hello_world");
        assert_eq!(sanitize_iri("a<b>c"), "a_b_c");
        assert_eq!(sanitize_iri("no_change"), "no_change");
        assert_eq!(sanitize_iri("PEAK_OF_PERFECTION_?"), "PEAK_OF_PERFECTION__");
    }

    #[test]
    fn test_escape_ntriples() {
        assert_eq!(escape_ntriples(r#"say "hi""#), r#"say \"hi\""#);
        assert_eq!(escape_ntriples("line\nnew"), "line\\nnew");
    }

    #[test]
    fn test_rand_id_format() {
        let id = rand_id();
        assert!(id.starts_with("_auto_"));
    }

    #[test]
    fn automatic_ids_are_distinct_even_for_the_same_timestamp() {
        let first = auto_id(7, 123, 0);
        let second = auto_id(7, 123, 1);
        assert_ne!(first, second);
    }
}
