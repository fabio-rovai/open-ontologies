// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! Limits checked before a recursive parser sees its input.
//!
//! A stack overflow aborts the process and cannot be caught, so one request
//! would end a server that others are using. The SPARQL parser recurses once
//! per bracket and once per operator, and the RDF/XML parser expands the entities a document
//! declares with no limit of its own.

use std::collections::HashMap;

use oxigraph::io::RdfFormat;
use oxigraph::sparql::{PreparedSparqlQuery, SparqlEvaluator};

/// The deepest nesting accepted. Real queries and class expressions stay far
/// below it, and a 2 MiB worker stack holds several times as much.
pub const MAX_NESTING: usize = 128;

/// The longest text one XML entity may expand to. Entities in published
/// ontologies hold a namespace IRI.
const MAX_ENTITY: usize = 64 * 1024;

/// Entity text a document may expand to: this many times its own length, and
/// at least a mebibyte.
const MAX_EXPANSION: usize = 64;

/// The most operations one query may chain. The parser, the optimiser and the
/// evaluator each recurse once per operation, so `?a || ?a || ...` is as deep
/// as it is long. [`STACK_SIZE`] holds this many of the costliest one.
pub const MAX_CHAINED: usize = 1000;

/// The stack of each thread that runs queries. It is reserved, not used, until
/// a query needs it.
pub const STACK_SIZE: usize = 64 * 1024 * 1024;

/// How often one blank node may be read inside one expression.
const MAX_READS: usize = 16;

/// The class expression or data range being read, outermost node first.
///
/// RDF can write an expression that contains itself, one nested thousands deep,
/// or one that shares its parts so that forty nodes unfold to a trillion. OWL
/// has none of them, and a reader that follows them never returns.
#[derive(Default)]
pub struct ExpressionPath {
    open: Vec<String>,
    reads: HashMap<String, usize>,
}

impl ExpressionPath {
    /// Start reading `node`. `false` means it must not be read.
    pub fn enter(&mut self, node: &str) -> bool {
        if self.open.is_empty() {
            self.reads.clear();
        }
        if self.open.len() >= MAX_NESTING || self.open.iter().any(|n| n == node) {
            return false;
        }
        // A named class may be used any number of times. A blank node is a part
        // of one expression.
        if node.starts_with("_:") {
            let reads = self.reads.entry(node.to_string()).or_default();
            *reads += 1;
            if *reads > MAX_READS {
                return false;
            }
        }
        self.open.push(node.to_string());
        true
    }

    /// Finish the node entered last.
    pub fn leave(&mut self) {
        self.open.pop();
    }
}

/// Refuse a SPARQL text nested deeper than [`MAX_NESTING`] or chaining more
/// than [`MAX_CHAINED`] operations.
///
/// Brackets and operators are counted outside strings, IRIs and comments. Data
/// blocks and templates are flat lists however long they are, so nothing is
/// chained inside one.
pub fn check_sparql(text: &str) -> anyhow::Result<()> {
    let b = text.as_bytes();
    let (mut i, mut depth, mut prefix, mut chained) = (0, 0usize, 0usize, 0usize);
    // Whether the next `{` opens a flat block, and the depth of an open one.
    let (mut flat_next, mut flat) = (false, None);
    // Whether each open bracket is a `(`, and whether a term was just read: two
    // terms side by side in a `(` are members of an RDF list.
    let (mut parens, mut after_term) = (Vec::new(), false);
    let mut quoted_iri = false;
    while i < b.len() {
        let c = b[i];
        let mut term = false;
        let mut cost = 0;
        match c {
            b'(' | b'{' | b'[' => {
                cost = 1;
                depth += 1;
                parens.push(c == b'(');
                if c == b'{' && flat_next && flat.is_none() {
                    flat = Some(depth);
                    flat_next = false;
                }
            }
            b')' | b'}' | b']' => {
                if flat == Some(depth) {
                    flat = None;
                }
                depth = depth.saturating_sub(1);
                parens.pop();
                term = c != b'}';
            }
            b'!' | b'^' => prefix += 1,
            b'-' | b'+' => {
                prefix += 1;
                cost = 1;
            }
            b'|' | b'&' => {
                cost = 1;
                i += usize::from(b.get(i + 1) == Some(&c));
            }
            b'*' | b'/' | b'.' | b';' => cost = 1,
            b',' => cost = usize::from(parens.last() != Some(&true)),
            b'#' => {
                while i < b.len() && b[i] != b'\n' && b[i] != b'\r' {
                    i += 1;
                }
            }
            b'"' | b'\'' => {
                i = end_of_string(b, i);
                term = true;
            }
            b'<' => {
                if let Some(end) = end_of_iri(b, i) {
                    let iri = &b[i + 1..end];
                    // `?a<(1)&&(2)>?b` compares, and nothing short of parsing
                    // tells it from an IRI. One with these characters is
                    // counted as if it were not an IRI.
                    if iri.iter().any(|c| matches!(c, b'(' | b')' | b'[' | b']' | b',' | b'&')) {
                        for c in iri {
                            match c {
                                b'(' | b'[' => {
                                    depth += 1;
                                    parens.push(true);
                                    cost += 1;
                                }
                                b')' | b']' => {
                                    depth = depth.saturating_sub(1);
                                    parens.pop();
                                }
                                _ => cost += usize::from(is_operator(*c)),
                            }
                        }
                    }
                    quoted_iri |= iri.contains(&b'\'');
                    i = end;
                    term = true;
                }
            }
            c if is_word(c) => {
                let start = i;
                while i + 1 < b.len() && (is_word(b[i + 1]) || matches!(b[i + 1], b'-' | b'.' | b':' | b'%' | b'\\')) {
                    // `ex:a\'` is a name that holds a quote, not a string.
                    i += 1 + usize::from(b[i + 1] == b'\\');
                }
                i = i.min(b.len() - 1);
                while !text.is_char_boundary(i + 1) {
                    i += 1;
                }
                let word = &text[start..=i];
                if word.contains(':') {
                    cost = usize::from(word.ends_with('.'));
                } else {
                    cost = word.bytes().filter(|c| matches!(c, b'-' | b'.')).count();
                }
                term = true;
                match word.to_ascii_uppercase().as_str() {
                    "DATA" | "VALUES" | "CONSTRUCT" | "INSERT" | "DELETE" => flat_next = true,
                    "WHERE" => flat_next = false,
                    "FILTER" => cost += 1,
                    // `(?a AS ?b)` is one operation and not a list.
                    "AS" => {
                        cost += 1;
                        (term, after_term) = (false, false);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        if term && after_term && parens.last() == Some(&true) {
            cost += 2;
        }
        if !c.is_ascii_whitespace() && c != b'#' {
            after_term = term;
            if !matches!(c, b'!' | b'-' | b'+' | b'^') {
                prefix = 0;
            }
        }
        if flat.is_none() {
            chained += cost;
        }
        if depth > MAX_NESTING || prefix > MAX_NESTING {
            anyhow::bail!("the SPARQL text is nested more than {MAX_NESTING} levels deep");
        }
        if chained > MAX_CHAINED {
            anyhow::bail!("the SPARQL text chains more than {MAX_CHAINED} operations");
        }
        i += 1;
    }
    // In `?a<'>'+(1)+''` the quote opens a string, and in `<urn:o'b>` it does
    // not. Such a text must also pass with nothing taken for a string.
    if quoted_iri {
        let opened = b.iter().filter(|c| matches!(c, b'(' | b'{' | b'[' | b'!' | b'^')).count();
        let operators = b.iter().filter(|c| is_operator(**c)).count();
        if opened > MAX_NESTING || operators > MAX_CHAINED {
            anyhow::bail!("the SPARQL text has an IRI with a quote in it and is too long to check");
        }
    }
    Ok(())
}

fn is_operator(c: u8) -> bool {
    matches!(c, b'+' | b'-' | b'*' | b'/' | b'|' | b'&' | b'.' | b';')
}

/// A byte of a keyword, a variable, a number or a prefixed name.
fn is_word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, b'_' | b':' | b'?' | b'$' | b'@') || !c.is_ascii()
}

/// The last byte of the string that opens at `i`. An unclosed string ends
/// where it opens, so the brackets after it are still counted.
fn end_of_string(b: &[u8], i: usize) -> usize {
    let q = b[i];
    let long = b[i..].starts_with(&[q, q, q]);
    let mut j = if long { i + 3 } else { i + 1 };
    while j < b.len() {
        match b[j] {
            b'\\' => j += 1,
            b'\n' | b'\r' if !long => return i,
            c if c == q && !long => return j,
            c if c == q && b[j..].starts_with(&[q, q, q]) => return j + 2,
            _ => {}
        }
        j += 1;
    }
    i
}

/// The closing `>` of an IRI that opens at `i`, or `None` for a less-than sign.
fn end_of_iri(b: &[u8], i: usize) -> Option<usize> {
    for (j, c) in b.iter().enumerate().skip(i + 1) {
        match c {
            b'>' => return Some(j),
            0..=b' ' | b'<' | b'"' | b'{' | b'}' | b'|' | b'^' | b'`' => return None,
            _ => {}
        }
    }
    None
}

/// Parse a query after [`check_sparql`]. Every query goes through here.
pub fn parse_query(query: &str) -> anyhow::Result<PreparedSparqlQuery> {
    check_sparql(query)?;
    Ok(SparqlEvaluator::new().parse_query(query)?)
}

/// [`check_xml_entities`] for a document in a format that has them.
pub fn check_rdf(text: &str, format: RdfFormat) -> anyhow::Result<()> {
    if format == RdfFormat::RdfXml { check_xml_entities(text) } else { Ok(()) }
}

/// Refuse an RDF/XML document whose entities expand to far more text than it
/// holds ("billion laughs"). An entity may use the ones declared before it, as
/// in the parser.
pub fn check_xml_entities(text: &str) -> anyhow::Result<()> {
    if !text.contains("<!ENTITY") {
        return Ok(());
    }
    let mut sizes: HashMap<&str, usize> = HashMap::new();
    let mut body = 0;
    for (at, _) in text.match_indices("<!ENTITY") {
        let rest = text[at + "<!ENTITY".len()..].trim_start();
        let Some((name, rest)) = rest.split_once(|c: char| c.is_ascii_whitespace()) else { continue };
        let Some(value) = rest.trim_start().strip_prefix('"').and_then(|r| r.split_once('"')) else {
            continue;
        };
        let size = expanded(value.0, &sizes);
        if size > MAX_ENTITY {
            anyhow::bail!("the XML entity &{name}; expands to more than {MAX_ENTITY} bytes");
        }
        sizes.insert(name, size);
        body = text.len() - value.1.len();
    }
    let limit = text.len().saturating_mul(MAX_EXPANSION).max(1024 * 1024);
    if expanded(&text[body..], &sizes) > limit {
        anyhow::bail!("the XML entities of this document expand to more than {limit} bytes");
    }
    Ok(())
}

/// The length of `text` once its entity references are replaced.
fn expanded(text: &str, sizes: &HashMap<&str, usize>) -> usize {
    let mut parts = text.split('&');
    let mut total = parts.next().map_or(0, str::len);
    for part in parts {
        let replaced = part
            .split_once(';')
            .and_then(|(name, tail)| Some(sizes.get(name)?.saturating_add(tail.len())));
        total = total.saturating_add(replaced.unwrap_or(part.len() + 1));
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brackets_are_counted_only_where_the_parser_nests() {
        let deep = "(".repeat(MAX_NESTING + 1);
        for text in [
            deep.clone(),
            "{".repeat(MAX_NESTING + 1),
            format!("ASK {{ FILTER({}?x) }}", "!".repeat(MAX_NESTING + 1)),
            format!("ASK {{ FILTER(?a <?b && ?c> 1 || {deep}"),
            format!("'unclosed {deep}"),
            format!("ASK {{ ?s ?p ex:a\\' FILTER({deep}1) . ?s ?p ex:b\\' }}"),
            format!("ASK {{ FILTER(?a<{deep}1>2) }}"),
            format!("ASK {{ FILTER(?a<{}1>2) }}", format!("{}1>2&&?a<", "(".repeat(9)).repeat(20)),
            format!("ASK {{ FILTER(?a<'>'+{deep}1+'') }}"),
        ] {
            assert!(check_sparql(&text).is_err(), "{}", &text[..40]);
        }
        for text in [
            format!("ASK {{ ?s ?p \"{deep}\" }}"),
            format!("ASK {{ ?s ?p '''{deep}\n''' }}"),
            format!("ASK {{ ?s ?p \"\\\"{deep}\" }}"),
            format!("ASK {{ }} # {deep}"),
            "VALUES ?x {".to_string() + &"(1)".repeat(1000) + "}",
            "ASK { ?s ?p <urn:Foo_(bar)>, <urn:o'brien> }".to_string(),
            "ASK { ?s ?p ex:caf\u{e9}\\\u{e9}, ex:a\\".to_string(),
        ] {
            assert!(check_sparql(&text).is_ok(), "{}", &text[..20.min(text.len())]);
        }
    }

    #[test]
    fn operations_are_counted_and_data_is_not() {
        let n = MAX_CHAINED + 1;
        for text in [
            format!("ASK {{ FILTER({}) }}", vec!["?a"; n].join("||")),
            format!("ASK {{ FILTER({}) }}", vec!["1"; n].join("+")),
            format!("ASK {{ FILTER({}) }}", vec!["1"; n].join("-")),
            format!("ASK {{ FILTER({}) }}", vec!["true"; n].join("-")),
            format!("ASK {{ ?s {} ?o }}", vec!["<urn:p>"; n].join("/")),
            format!("ASK {{ {} }}", vec!["{}"; n].join(" UNION ")),
            format!("ASK {{ {} }}", vec!["?s ?p ?o"; n].join(" . ")),
            format!("ASK {{ {} }}", vec!["?s a a:b"; n].join(". ")),
            format!("ASK {{ ?s ?p {} }}", vec!["?o"; n].join(", ")),
            format!("ASK {{ ?s ?p ({}) }}", vec!["1"; n].join(" ")),
            format!("SELECT {} {{}}", "(1 AS ?x) ".repeat(n)),
            format!("CONSTRUCT WHERE {{ {} }}", vec!["?s ?p ?o"; n].join(" . ")),
        ] {
            assert!(check_sparql(&text).is_err(), "{}", &text[..40]);
        }
        for text in [
            format!("INSERT DATA {{ {} }}", "<urn:a> <urn:b> 1.5 . ".repeat(n)),
            format!("ASK {{ VALUES (?a ?b) {{ {} }} }}", "(1 2) ".repeat(n)),
            format!("CONSTRUCT {{ {} }} WHERE {{}}", "?s ?p ?o . ".repeat(n)),
            format!("SELECT {} {{}}", "(1 AS ?x) ".repeat(MAX_CHAINED / 2 - 1)),
            format!("ASK {{ ?s ?p ?o FILTER(?s IN ({})) }}", vec!["a:b-c"; n].join(", ")),
        ] {
            assert!(check_sparql(&text).is_ok(), "{}", &text[..40]);
        }
    }

    #[test]
    fn an_expression_is_a_finite_tree() {
        let mut path = ExpressionPath::default();
        assert!(path.enter("_:a"));
        assert!(!path.enter("_:a"), "a node inside itself");
        for _ in 0..MAX_READS {
            assert!(path.enter("_:b"));
            path.leave();
        }
        assert!(!path.enter("_:b"), "a node shared without limit");
        for _ in 0..MAX_READS * 2 {
            assert!(path.enter("<urn:named>"), "a named class is shared freely");
            path.leave();
        }
        for i in 1..MAX_NESTING {
            assert!(path.enter(&format!("_:c{i}")));
        }
        assert!(!path.enter("_:deep"), "nested past the limit");
        for _ in 0..MAX_NESTING {
            path.leave();
        }
        assert!(path.enter("_:b"), "a new expression starts afresh");
    }

    #[test]
    fn namespace_entities_pass_and_nested_ones_do_not() {
        let namespaces = format!(
            "<!DOCTYPE r [<!ENTITY owl \"http://www.w3.org/2002/07/owl#\">]>{}",
            "<a b=\"&owl;Class\"/>".repeat(100_000)
        );
        assert!(check_xml_entities(&namespaces).is_ok());
        let mut laughs = String::from("<!DOCTYPE r [<!ENTITY e0 \"0123456789\">");
        for i in 1..9 {
            laughs += &format!("<!ENTITY e{i} \"{}\">", format!("&e{};", i - 1).repeat(10));
        }
        assert!(check_xml_entities(&(laughs + "]><r>&e8;</r>")).is_err());
        let wide = format!("<!DOCTYPE r [<!ENTITY e \"{}\">]>{}", "x".repeat(60_000), "&e;".repeat(60_000));
        assert!(check_xml_entities(&wide).is_err());
    }
}
