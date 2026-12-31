// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! Text out of `.txt`, `.md`, `.html`, `.docx` and `.pdf` files.
//!
//! Each reader returns the document's extracted text, which is what every
//! offset, chunk and quote check downstream is measured against, and the
//! SHA-256 of the file's bytes, which is what makes a chunk id stale when the
//! file changes. Nothing is truncated. A PDF is read page by page from its
//! text layer, and a PDF without one is reported as such rather than read as
//! empty: there is no OCR here.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use serde::Serialize;
use sha2::{Digest, Sha256};

/// The formats this module reads, by file extension.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Txt,
    Markdown,
    Html,
    Docx,
    Pdf,
}

impl Format {
    /// The format a path's extension names, case ignored.
    pub fn of(path: &Path) -> Option<Format> {
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        match ext.as_str() {
            "txt" => Some(Format::Txt),
            "md" | "markdown" => Some(Format::Markdown),
            "html" | "htm" => Some(Format::Html),
            "docx" => Some(Format::Docx),
            "pdf" => Some(Format::Pdf),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Format::Txt => "txt",
            Format::Markdown => "markdown",
            Format::Html => "html",
            Format::Docx => "docx",
            Format::Pdf => "pdf",
        }
    }
}

/// One page of a PDF, as a span of the document's extracted text, in
/// characters.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Page {
    pub number: u32,
    pub start: usize,
    pub end: usize,
}

/// A document as read: where it is, what its bytes hash to, and its text.
#[derive(Clone, Debug)]
pub struct Document {
    /// Absolute path.
    pub path: PathBuf,
    /// SHA-256 of the file's bytes, lower-case hex.
    pub sha256: String,
    pub format: Format,
    pub text: String,
    /// Empty except for a PDF.
    pub pages: Vec<Page>,
}

/// Why a file was not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadError {
    /// The extension is not one this module reads.
    Unsupported,
    /// A PDF whose pages carry no text.
    NoTextLayer,
    /// The file could not be opened or parsed.
    Unreadable(String),
}

impl std::fmt::Display for ReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReadError::Unsupported => {
                write!(
                    f,
                    "not a format this reads (.txt, .md, .markdown, .html, .htm, .docx, .pdf)"
                )
            }
            ReadError::NoTextLayer => write!(f, "no text layer, not read"),
            ReadError::Unreadable(why) => write!(f, "{why}"),
        }
    }
}

/// SHA-256 of `bytes`, lower-case hex.
pub fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// Read one file.
pub fn read_document(path: &Path) -> Result<Document, ReadError> {
    let format = Format::of(path).ok_or(ReadError::Unsupported)?;
    let bytes = std::fs::read(path)
        .map_err(|e| ReadError::Unreadable(format!("cannot read {}: {e}", path.display())))?;
    read_bytes(path, &bytes, format)
}

/// Read a file's bytes as `format`, with `path` recorded as where they came
/// from.
pub fn read_bytes(path: &Path, bytes: &[u8], format: Format) -> Result<Document, ReadError> {
    let sha256 = sha256_hex(bytes);
    let (text, pages) = match format {
        Format::Txt | Format::Markdown => (decode_text(bytes), Vec::new()),
        Format::Html => (html_to_text(&decode_text(bytes)), Vec::new()),
        Format::Docx => (docx_text(bytes)?, Vec::new()),
        Format::Pdf => pdf_text(bytes)?,
    };
    Ok(Document {
        path: path.to_path_buf(),
        sha256,
        format,
        text,
        pages,
    })
}

/// A path that was given or found and not read, with the reason.
#[derive(Clone, Debug, Serialize)]
pub struct Skipped {
    pub path: String,
    pub reason: String,
}

/// The documents under some paths, and the files among them that are not
/// documents.
#[derive(Clone, Debug, Default)]
pub struct Listing {
    /// Absolute paths, in the order given, each folder's files in sorted
    /// order, without duplicates.
    pub files: Vec<PathBuf>,
    pub skipped: Vec<Skipped>,
}

/// List the documents under `inputs`: each file named, and every file under
/// each folder named, recursively and in sorted order. A file of another
/// format is listed as skipped, never dropped in silence. A symbolic link to
/// a folder is not followed, so a link cycle cannot make this loop.
pub fn list_documents(inputs: &[PathBuf]) -> Listing {
    let mut listing = Listing::default();
    let mut seen = std::collections::BTreeSet::new();
    for input in inputs {
        let absolute = std::path::absolute(input).unwrap_or_else(|_| input.clone());
        visit(&absolute, true, &mut listing, &mut seen);
    }
    listing
}

fn visit(
    p: &Path,
    named: bool,
    listing: &mut Listing,
    seen: &mut std::collections::BTreeSet<PathBuf>,
) {
    let skip = |listing: &mut Listing, reason: String| {
        listing.skipped.push(Skipped {
            path: p.display().to_string(),
            reason,
        });
    };
    let link = std::fs::symlink_metadata(p)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false);
    let meta = match std::fs::metadata(p) {
        Ok(m) => m,
        Err(e) => return skip(listing, format!("cannot read: {e}")),
    };
    if meta.is_dir() {
        if link && !named {
            return skip(listing, "a link to a folder, not followed".to_string());
        }
        let mut entries: Vec<PathBuf> = match std::fs::read_dir(p) {
            Ok(rd) => rd.filter_map(|e| e.ok().map(|e| e.path())).collect(),
            Err(e) => return skip(listing, format!("cannot list: {e}")),
        };
        entries.sort();
        for e in entries {
            visit(&e, false, listing, seen);
        }
    } else if Format::of(p).is_none() {
        skip(listing, ReadError::Unsupported.to_string());
    } else if seen.insert(p.to_path_buf()) {
        listing.files.push(p.to_path_buf());
    }
}

/// Bytes as text: UTF-8, or UTF-16 with a byte-order mark, with a UTF-8
/// byte-order mark dropped and line endings made `\n`. Invalid UTF-8 is
/// replaced, not refused, so one bad byte does not lose a document.
fn decode_text(bytes: &[u8]) -> String {
    let text = if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        let units: Vec<u16> = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        String::from_utf16_lossy(&units)
    } else if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        let units: Vec<u16> = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_be_bytes(*c))
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        let rest = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
        String::from_utf8_lossy(rest).into_owned()
    };
    unify_line_endings(&text)
}

fn unify_line_endings(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// Elements whose content is not text a reader sees.
const DROPPED_ELEMENTS: [&str; 4] = ["script", "style", "template", "noscript"];

/// Elements that start and end a block, so their text becomes a paragraph.
const BLOCK_ELEMENTS: [&str; 33] = [
    "address",
    "article",
    "aside",
    "blockquote",
    "body",
    "caption",
    "dd",
    "div",
    "dl",
    "dt",
    "figcaption",
    "figure",
    "footer",
    "form",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hr",
    "li",
    "main",
    "nav",
    "ol",
    "p",
    "pre",
    "section",
    "table",
    "title",
    "tr",
    "ul",
];

/// HTML as text: tags dropped, `script` and `style` removed with their
/// content, comments removed, common entities decoded, whitespace collapsed
/// as a browser would, and each block element its own paragraph.
pub fn html_to_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len() / 2);
    let lower = html.to_ascii_lowercase();
    let bytes = html.as_bytes();
    let mut i = 0;
    let mut text_start = 0;
    let flush = |out: &mut String, s: &str| push_collapsed(out, &decode_entities(s));
    while i < bytes.len() {
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        flush(&mut out, &html[text_start..i]);
        if lower[i..].starts_with("<!--") {
            i = lower[i..]
                .find("-->")
                .map(|j| i + j + 3)
                .unwrap_or(bytes.len());
            text_start = i;
            continue;
        }
        let end = tag_end(bytes, i);
        let tag = lower[i + 1..end].trim_end_matches('>');
        let closing = tag.starts_with('/');
        let name: String = tag
            .trim_start_matches('/')
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect();
        i = end;
        if !closing && DROPPED_ELEMENTS.contains(&name.as_str()) {
            let close = format!("</{name}");
            i = lower[i..]
                .find(&close)
                .map(|j| tag_end(bytes, i + j))
                .unwrap_or(bytes.len());
        } else if name == "br" {
            out.push('\n');
        } else if BLOCK_ELEMENTS.contains(&name.as_str()) {
            out.push_str("\n\n");
        } else if name == "td" || name == "th" {
            out.push(' ');
        }
        text_start = i;
    }
    flush(&mut out, &html[text_start.min(html.len())..]);
    tidy_paragraphs(&out)
}

/// The index just past the `>` that closes the tag opened at `start`, quoted
/// attribute values skipped.
fn tag_end(bytes: &[u8], start: usize) -> usize {
    let mut quote = None;
    let mut j = start + 1;
    while j < bytes.len() {
        let b = bytes[j];
        match quote {
            Some(q) if b == q => quote = None,
            Some(_) => {}
            None if b == b'"' || b == b'\'' => quote = Some(b),
            None if b == b'>' => return j + 1,
            None => {}
        }
        j += 1;
    }
    bytes.len()
}

/// Append `s` with every run of whitespace made one space.
fn push_collapsed(out: &mut String, s: &str) {
    for c in s.chars() {
        if c.is_whitespace() && c != '\u{a0}' {
            if !out.ends_with([' ', '\n']) && !out.is_empty() {
                out.push(' ');
            }
        } else {
            out.push(c);
        }
    }
}

/// Lines trimmed, and blank lines between paragraphs made exactly one.
fn tidy_paragraphs(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut blank = 0usize;
    for line in text.split('\n') {
        let line = line.trim_matches(|c: char| c == ' ' || c == '\t');
        if line.is_empty() {
            blank += 1;
            continue;
        }
        if !out.is_empty() {
            out.push_str(if blank > 0 { "\n\n" } else { "\n" });
        }
        out.push_str(line);
        blank = 0;
    }
    out
}

/// The named entities a document is likely to carry, and numeric references.
/// An entity not listed is left as written.
pub fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        let decoded = tail.find(';').filter(|&j| j <= 12).and_then(|j| {
            let name = &tail[1..j];
            let c = if let Some(num) = name.strip_prefix("#x").or_else(|| name.strip_prefix("#X")) {
                u32::from_str_radix(num, 16).ok().and_then(char::from_u32)
            } else if let Some(num) = name.strip_prefix('#') {
                num.parse::<u32>().ok().and_then(char::from_u32)
            } else {
                named_entity(name)
            };
            c.map(|c| (c, j + 1))
        });
        match decoded {
            Some((c, len)) => {
                out.push(c);
                rest = &tail[len..];
            }
            None => {
                out.push('&');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn named_entity(name: &str) -> Option<char> {
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{a0}',
        "ndash" => '\u{2013}',
        "mdash" => '\u{2014}',
        "lsquo" => '\u{2018}',
        "rsquo" => '\u{2019}',
        "ldquo" => '\u{201c}',
        "rdquo" => '\u{201d}',
        "hellip" => '\u{2026}',
        "copy" => '\u{a9}',
        "reg" => '\u{ae}',
        "trade" => '\u{2122}',
        "euro" => '\u{20ac}',
        "pound" => '\u{a3}',
        "yen" => '\u{a5}',
        "cent" => '\u{a2}',
        "sect" => '\u{a7}',
        "deg" => '\u{b0}',
        "middot" => '\u{b7}',
        "bull" => '\u{2022}',
        "shy" => '\u{ad}',
        _ => return None,
    })
}

/// The text of a `.docx`: the runs of `word/document.xml`, one paragraph per
/// `w:p`, with tabs and line breaks kept. Deleted text in tracked changes
/// (`w:delText`) and field instructions are not text and are left out.
pub fn docx_text(bytes: &[u8]) -> Result<String, ReadError> {
    docx_text_within(bytes, DOCX_XML_LIMIT)
}

/// The most `word/document.xml` may decompress to, the same as one PDF page.
/// A few kilobytes of zip can expand to gigabytes, and reading that whole
/// would take the process down with it.
const DOCX_XML_LIMIT: usize = 64 * 1024 * 1024;

fn docx_text_within(bytes: &[u8], limit: usize) -> Result<String, ReadError> {
    use quick_xml::events::Event;
    use std::io::Read;
    let unreadable = |what: String| ReadError::Unreadable(format!("not a readable .docx: {what}"));
    let mut archive =
        zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| unreadable(e.to_string()))?;
    let mut xml = String::new();
    archive
        .by_name("word/document.xml")
        .map_err(|e| unreadable(format!("word/document.xml: {e}")))?
        .take(limit as u64 + 1)
        .read_to_string(&mut xml)
        .map_err(|e| unreadable(format!("word/document.xml: {e}")))?;
    if xml.len() > limit {
        return Err(unreadable(format!(
            "word/document.xml decompresses to more than {} MB",
            limit / (1024 * 1024)
        )));
    }
    let mut reader = quick_xml::Reader::from_str(&xml);
    let mut out = String::new();
    let mut in_text = false;
    loop {
        match reader.read_event().map_err(|e| unreadable(e.to_string()))? {
            Event::Start(e) if e.local_name().as_ref() == b"t" => in_text = true,
            Event::End(e) if e.local_name().as_ref() == b"t" => in_text = false,
            Event::Empty(e) => match e.local_name().as_ref() {
                b"tab" => out.push('\t'),
                b"br" | b"cr" => out.push('\n'),
                _ => {}
            },
            Event::End(e) if e.local_name().as_ref() == b"p" => out.push_str("\n\n"),
            Event::Text(t) if in_text => {
                out.push_str(&t.unescape().map_err(|e| unreadable(e.to_string()))?);
            }
            Event::CData(t) if in_text => out.push_str(&String::from_utf8_lossy(&t)),
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(tidy_paragraphs(&unify_line_endings(&out)))
}

/// The most content one PDF page may decompress to.
const PDF_PAGE_LIMIT: usize = 64 * 1024 * 1024;

/// The text layer of a PDF, page by page, and the span each page has in the
/// text. Pages are separated by a blank line, so no paragraph runs across a
/// page break.
pub fn pdf_text(bytes: &[u8]) -> Result<(String, Vec<Page>), ReadError> {
    // A malformed file can panic deep inside a parser. That is one unreadable
    // document, not a reason to lose the rest of a folder.
    let parsed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| pdf_pages(bytes)))
        .map_err(|_| ReadError::Unreadable("the PDF parser failed on this file".to_string()))??;
    let mut text = String::new();
    let mut pages = Vec::new();
    let mut chars = 0usize;
    for (number, page_text) in parsed {
        let page_text = tidy_paragraphs(&unify_line_endings(&page_text));
        if page_text.is_empty() {
            continue;
        }
        if !text.is_empty() {
            text.push_str("\n\n");
            chars += 2;
        }
        let start = chars;
        chars += page_text.chars().count();
        text.push_str(&page_text);
        pages.push(Page {
            number,
            start,
            end: chars,
        });
    }
    if pages.is_empty() {
        return Err(ReadError::NoTextLayer);
    }
    Ok((text, pages))
}

/// The widest gap between two pieces of text that still leaves them one word,
/// in ems. A `TJ` adjustment past this is a word space too.
const WORD_GAP: f64 = 0.1;

/// The text state that decides how far a string moves the pen. `q` saves it
/// and `Q` restores it.
#[derive(Clone, Copy)]
struct TextState<'a> {
    font: Option<&'a PdfFont<'a>>,
    size: f64,
    char_space: f64,
    word_space: f64,
    /// `Tz` over 100.
    stretch: f64,
}

struct PdfFont<'a> {
    encoding: lopdf::Encoding<'a>,
    /// `None` when the file does not say how wide the font's characters are.
    widths: Option<Rc<Widths>>,
}

/// The advance widths a font dictionary declares.
struct Widths {
    /// First code of a range to its last code and the width of each code in it.
    /// Ranges are kept whole, so a small file cannot ask for a huge table.
    ranges: std::collections::BTreeMap<u32, (u32, f64)>,
    /// The width of a code no range holds.
    default: Option<f64>,
    /// What turns a width into ems.
    scale: f64,
    /// Bytes in one code: 1 for a simple font, 2 for a composite one.
    code_len: usize,
}

impl Widths {
    /// `/Widths` of a simple font, or `/W` and `/DW` of a composite font whose
    /// codes are its CIDs. Any other font has none.
    fn of(font: &lopdf::Dictionary, doc: &lopdf::Document) -> Option<Widths> {
        let number = |d: &lopdf::Dictionary, key: &[u8]| {
            d.get_deref(key, doc)
                .and_then(lopdf::Object::as_float_f64)
                .ok()
        };
        let deref = |o| doc.dereference(o).map(|(_, o)| o).ok();
        // No code or CID is past 65535, and `as` keeps any other number in range.
        let code = |o: &lopdf::Object| o.as_float_f64().map(|n| u32::from(n as u16)).ok();
        let mut ranges = std::collections::BTreeMap::new();
        let subtype = font.get_deref(b"Subtype", doc).ok()?.as_name().ok()?;
        if subtype != b"Type0" {
            let first = code(font.get_deref(b"FirstChar", doc).ok()?)?;
            let widths = font.get_deref(b"Widths", doc).ok()?.as_array().ok()?;
            for (n, w) in (first..).zip(widths) {
                if let Some(w) = deref(w).and_then(|w| w.as_float_f64().ok()) {
                    ranges.insert(n, (n, w));
                }
            }
            let scale = if subtype == b"Type3" {
                let matrix = font.get_deref(b"FontMatrix", doc).ok()?.as_array().ok()?;
                deref(matrix.first()?)?.as_float_f64().ok()?
            } else {
                0.001
            };
            let default = font
                .get_deref(b"FontDescriptor", doc)
                .and_then(lopdf::Object::as_dict)
                .ok()
                .and_then(|d| number(d, b"MissingWidth"));
            return Some(Widths {
                ranges,
                default,
                scale,
                code_len: 1,
            });
        }
        if font.get_deref(b"Encoding", doc).ok()?.as_name().ok()? != b"Identity-H" {
            return None;
        }
        let descendants = font.get_deref(b"DescendantFonts", doc).ok()?;
        let cid_font = deref(descendants.as_array().ok()?.first()?)?
            .as_dict()
            .ok()?;
        // `first [w w w]` gives consecutive codes, `first last w` a range.
        let w = cid_font.get_deref(b"W", doc).and_then(|w| w.as_array());
        let mut items = w.map(Vec::as_slice).unwrap_or(&[]).iter().map_while(deref);
        while let (Some(first), Some(next)) = (items.next(), items.next()) {
            let first = code(first)?;
            if let Ok(widths) = next.as_array() {
                for (n, w) in (first..).zip(widths) {
                    ranges.insert(n, (n, deref(w)?.as_float_f64().ok()?));
                }
            } else {
                let w = items.next()?.as_float_f64().ok()?;
                ranges.insert(first, (code(next)?, w));
            }
        }
        Some(Widths {
            ranges,
            default: Some(number(cid_font, b"DW").unwrap_or(1000.0)),
            scale: 0.001,
            code_len: 2,
        })
    }

    /// The width of one code, in ems.
    fn width(&self, code: &[u8]) -> Option<f64> {
        let code = code.iter().fold(0, |n, b| n << 8 | u32::from(*b));
        let range = self.ranges.range(..=code).next_back();
        let width = range.filter(|(_, (last, _))| code <= *last);
        Some(width.map(|(_, (_, w))| *w).or(self.default)? * self.scale)
    }
}

impl TextState<'_> {
    /// How far the operands of `Tj` or `TJ` move the pen along the line, or
    /// `None` when a width is not known.
    fn advance(&self, operands: &[lopdf::Object]) -> Option<f64> {
        use lopdf::Object;
        let widths = self.font?.widths.as_ref()?;
        let mut pen = 0.0;
        let items = operands.iter().flat_map(|o| match o {
            Object::Array(items) => items.as_slice(),
            other => std::slice::from_ref(other),
        });
        for item in items {
            if let Object::String(bytes, _) = item {
                for code in bytes.chunks(widths.code_len) {
                    pen += widths.width(code)? * self.size + self.char_space;
                    if code == b" " {
                        pen += self.word_space;
                    }
                }
            } else if let Ok(n) = item.as_float_f64() {
                pen -= n / 1000.0 * self.size;
            }
        }
        Some(pen * self.stretch)
    }
}

/// Where text goes on the current line, in the units of `Td`.
struct Pen {
    line_start: f64,
    /// Unknown after text in a font without widths.
    x: Option<f64>,
    /// What the word being written covers so far.
    word: Option<(f64, f64)>,
    /// Whether `Td` has moved along the line since the last text.
    moved: bool,
}

impl Pen {
    fn at_origin() -> Pen {
        Pen {
            line_start: 0.0,
            x: Some(0.0),
            word: None,
            moved: false,
        }
    }

    /// A line that starts `dx` from where the last one did.
    fn new_line(&mut self, dx: f64) {
        self.move_along(dx);
        self.word = None;
        self.moved = false;
    }

    fn move_along(&mut self, dx: f64) {
        self.line_start += dx;
        self.x = Some(self.line_start);
        self.moved = true;
    }

    /// Move past the text of one `Tj` or `TJ`, and say whether it starts a new
    /// word. Where a width is unknown, every move starts one.
    fn show(&mut self, state: &TextState, operands: &[lopdf::Object]) -> bool {
        let start = self.x;
        self.x = start.and_then(|x| Some(x + state.advance(operands)?));
        let piece = start.zip(self.x).map(|(a, b)| (a.min(b), a.max(b)));
        // The gap after the word, or before it when the line runs right to
        // left. A small step back is kerning, or a mark placed over its letter.
        let em = (state.size * state.stretch).abs();
        let close = |gap: f64| (-em..WORD_GAP * em).contains(&gap);
        let moved = std::mem::take(&mut self.moved);
        let joined = self
            .word
            .zip(piece)
            .filter(|(w, p)| !moved || close(p.0 - w.1) || close(w.0 - p.1))
            .map(|(w, p)| (w.0.min(p.0), w.1.max(p.1)));
        self.word = joined.or(piece);
        moved && joined.is_none()
    }
}

/// Each page's number and the text its content stream shows, in order.
///
/// Walks the content stream itself rather than calling `extract_text`, which
/// writes nothing between two lines placed with `Td`, so the last word of one
/// line ran into the first word of the next.
///
/// A piece placed on the same line starts a new word only if there is a gap
/// before it. Chrome and wkhtmltopdf place text one letter at a time.
fn pdf_pages(bytes: &[u8]) -> Result<Vec<(u32, String)>, ReadError> {
    use lopdf::Object;
    let doc = lopdf::Document::load_mem(bytes)
        .map_err(|e| ReadError::Unreadable(format!("not a readable PDF: {e}")))?;
    // Pages share fonts, and a width table can run to thousands of entries, so
    // each font's is read once. The key is where `doc` holds the font.
    let mut read_widths: std::collections::HashMap<*const lopdf::Dictionary, _> =
        std::collections::HashMap::new();
    let mut out = Vec::new();
    for (number, page_id) in doc.get_pages() {
        let fonts = doc.get_page_fonts(page_id).unwrap_or_default();
        let fonts: std::collections::BTreeMap<Vec<u8>, PdfFont> = fonts
            .into_iter()
            .filter_map(|(name, font)| {
                let encoding = font.get_font_encoding_with_limit(&doc, PDF_PAGE_LIMIT);
                let widths = read_widths
                    .entry(std::ptr::from_ref(font))
                    .or_insert_with(|| Widths::of(font, &doc).map(Rc::new))
                    .clone();
                encoding
                    .ok()
                    .map(|encoding| (name, PdfFont { encoding, widths }))
            })
            .collect();
        let Ok(data) = doc.get_page_content_with_limit(page_id, PDF_PAGE_LIMIT) else {
            out.push((number, String::new()));
            continue;
        };
        let Ok(content) = lopdf::content::Content::decode(&data) else {
            out.push((number, String::new()));
            continue;
        };
        let mut text = String::new();
        let mut state = TextState {
            font: None,
            size: 0.0,
            char_space: 0.0,
            word_space: 0.0,
            stretch: 1.0,
        };
        let mut saved = Vec::new();
        let mut pen = Pen::at_origin();
        let newline = |text: &mut String| {
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
        };
        let show = |text: &mut String, pen: &mut Pen, state: &TextState, operands: &[Object]| {
            if pen.show(state, operands) && !text.ends_with([' ', '\t', '\n']) && !text.is_empty() {
                text.push(' ');
            }
            let Some(PdfFont { encoding, .. }) = state.font else {
                return;
            };
            for operand in operands {
                match operand {
                    Object::String(bytes, _) => {
                        let _ = encoding.write_to_string(bytes, text);
                    }
                    Object::Array(items) => {
                        for item in items {
                            match item {
                                Object::String(bytes, _) => {
                                    let _ = encoding.write_to_string(bytes, text);
                                }
                                // A large negative adjustment is a word space set by kerning.
                                Object::Integer(n) if *n < -100 => text.push(' '),
                                Object::Real(n) if *n < -100.0 => text.push(' '),
                                _ => {}
                            }
                        }
                    }
                    _ => {}
                }
            }
        };
        for op in &content.operations {
            let arg = |i: usize| {
                let operand = op.operands.get(i);
                operand.and_then(|o| o.as_float_f64().ok()).unwrap_or(0.0)
            };
            match op.operator.as_str() {
                "q" => saved.push(state),
                "Q" => state = saved.pop().unwrap_or(state),
                "Tf" => {
                    state.font = op
                        .operands
                        .first()
                        .and_then(|o| o.as_name().ok())
                        .and_then(|n| fonts.get(n));
                    state.size = arg(1);
                }
                "Tc" => state.char_space = arg(0),
                "Tw" => state.word_space = arg(0),
                "Tz" => state.stretch = arg(0) / 100.0,
                "Tj" | "TJ" => show(&mut text, &mut pen, &state, &op.operands),
                "'" => {
                    newline(&mut text);
                    pen.new_line(0.0);
                    show(&mut text, &mut pen, &state, &op.operands);
                }
                "\"" => {
                    newline(&mut text);
                    pen.new_line(0.0);
                    state.word_space = arg(0);
                    state.char_space = arg(1);
                    let string = op.operands.get(2..).unwrap_or(&[]);
                    show(&mut text, &mut pen, &state, string);
                }
                "T*" => {
                    newline(&mut text);
                    pen.new_line(0.0);
                }
                "Td" | "TD" if arg(1) == 0.0 => pen.move_along(arg(0)),
                "Td" | "TD" => {
                    newline(&mut text);
                    pen.new_line(arg(0));
                }
                "Tm" | "ET" => {
                    newline(&mut text);
                    pen = Pen::at_origin();
                }
                _ => {}
            }
        }
        out.push((number, text));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn docx_holding(document_xml: &[u8]) -> Vec<u8> {
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut zip = zip::ZipWriter::new(&mut buf);
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            zip.start_file("word/document.xml", options).unwrap();
            zip.write_all(document_xml).unwrap();
            zip.finish().unwrap();
        }
        buf.into_inner()
    }

    #[test]
    fn a_docx_that_decompresses_past_the_limit_is_unreadable_and_not_read_whole() {
        let mut xml = b"<w:document><w:body><w:p><w:r><w:t>".to_vec();
        xml.extend(std::iter::repeat_n(b'a', 4096));
        xml.extend_from_slice(b"</w:t></w:r></w:p></w:body></w:document>");
        let bytes = docx_holding(&xml);
        match docx_text_within(&bytes, 1024) {
            Err(ReadError::Unreadable(why)) => {
                assert!(why.contains("decompresses to more than"), "{why}")
            }
            other => panic!("expected the limit to refuse the file, got {other:?}"),
        }
        let text = docx_text_within(&bytes, xml.len()).expect("a file at the limit is read");
        assert_eq!(text.trim().len(), 4096);
    }

    #[test]
    fn reading_stops_at_the_limit_and_never_reaches_the_bytes_past_it() {
        // Past the limit the bytes are not UTF-8. Reading them at all would
        // fail on the encoding, so the right refusal shows that reading stopped.
        let mut xml = b"<w:document><w:body><w:p><w:r><w:t>".to_vec();
        xml.extend(std::iter::repeat_n(b'a', 4096));
        xml.extend(std::iter::repeat_n(0xFF, 4096));
        let bytes = docx_holding(&xml);
        match docx_text_within(&bytes, 1024) {
            Err(ReadError::Unreadable(why)) => {
                assert!(why.contains("decompresses to more than"), "{why}")
            }
            other => panic!("expected the limit to refuse the file, got {other:?}"),
        }
    }

    #[test]
    fn the_docx_limit_is_the_pdf_page_limit() {
        assert_eq!(DOCX_XML_LIMIT, PDF_PAGE_LIMIT);
    }
}
