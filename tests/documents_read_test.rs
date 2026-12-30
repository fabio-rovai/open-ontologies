// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! Reading documents: each format on a tiny synthetic file, the chunker's
//! offsets, and chunk ids that go stale when their file changes.
//!
//! The `.docx` is written here with `zip` and the PDF is assembled by hand, so
//! no fixture is a binary nobody can read.

use std::io::Write;
use std::path::{Path, PathBuf};

use open_ontologies::documents::chunk::{
    CHUNK_CHARS, chunk_document, chunk_id, chunk_text, parse_chunk_id,
};
use open_ontologies::documents::readers::{
    Format, ReadError, list_documents, read_document, sha256_hex,
};
use open_ontologies::documents::resolve::{ChunkCache, ResolveError};

fn write(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let p = dir.join(name);
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(&p, bytes).unwrap();
    p
}

/// A `.docx` holding `document_xml` as `word/document.xml`.
fn docx(document_xml: &str) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut zip = zip::ZipWriter::new(&mut buf);
        let options: zip::write::SimpleFileOptions = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        zip.start_file("[Content_Types].xml", options).unwrap();
        zip.write_all(b"<?xml version=\"1.0\"?><Types/>").unwrap();
        zip.start_file("word/document.xml", options).unwrap();
        zip.write_all(document_xml.as_bytes()).unwrap();
        zip.finish().unwrap();
    }
    buf.into_inner()
}

/// A PDF with one page per content stream, Helvetica, and a correct xref.
fn pdf(pages: &[&str]) -> Vec<u8> {
    let helvetica = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>";
    pdf_with_font(helvetica, &[], pages)
}

/// The same with `font` as its font, and `extra` as the objects after the
/// pages. With one page the first of them is object 6.
fn pdf_with_font(font: &str, extra: &[&str], pages: &[&str]) -> Vec<u8> {
    let n = pages.len();
    // 1 catalog, 2 pages, 3 font, then a page object and a content object per page.
    let mut objects: Vec<String> = Vec::new();
    objects.push("<< /Type /Catalog /Pages 2 0 R >>".to_string());
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 4 + 2 * i)).collect();
    objects.push(format!(
        "<< /Type /Pages /Kids [{}] /Count {n} >>",
        kids.join(" ")
    ));
    objects.push(font.to_string());
    for (i, content) in pages.iter().enumerate() {
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>",
            5 + 2 * i
        ));
        objects.push(format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len() + 1
        ));
    }
    objects.extend(extra.iter().map(|o| o.to_string()));
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for o in offsets {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

#[test]
fn a_text_file_is_read_whole_with_its_hash() {
    let dir = tempfile::tempdir().unwrap();
    let bytes =
        "\u{feff}Brindle Works Ltd makes kettles.\r\nIts chair is Ada Quill.\r\n".as_bytes();
    let p = write(dir.path(), "a.txt", bytes);
    let doc = read_document(&p).unwrap();
    assert_eq!(doc.format, Format::Txt);
    assert_eq!(doc.sha256, sha256_hex(bytes));
    assert_eq!(
        doc.text,
        "Brindle Works Ltd makes kettles.\nIts chair is Ada Quill.\n"
    );
    assert!(doc.pages.is_empty());
}

#[test]
fn markdown_is_read_as_written() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["notes.md", "notes.markdown"] {
        let p = write(dir.path(), name, b"# Minutes\n\nThe board met on 3 May.\n");
        let doc = read_document(&p).unwrap();
        assert_eq!(doc.format, Format::Markdown);
        assert_eq!(doc.text, "# Minutes\n\nThe board met on 3 May.\n");
    }
}

#[test]
fn a_long_document_is_not_cut() {
    let dir = tempfile::tempdir().unwrap();
    let para = "Orrin Harbour Trust keeps ledgers in good order. ".repeat(20);
    let text: String = (0..60).map(|i| format!("{i} {para}\n\n")).collect();
    assert!(text.chars().count() > 50_000);
    let p = write(dir.path(), "long.txt", text.as_bytes());
    let doc = read_document(&p).unwrap();
    assert_eq!(doc.text, text);
    let chunks = chunk_document(&doc);
    let last = chunks.last().unwrap();
    assert_eq!(
        last.end,
        text.trim_end().chars().count(),
        "the last chunk reaches the end of the text"
    );
}

#[test]
fn html_drops_tags_scripts_and_styles_and_decodes_entities() {
    let dir = tempfile::tempdir().unwrap();
    let html = r#"<!DOCTYPE html><html><head><title>Notice</title>
<style>p { color: red; }</style><script type="text/javascript">var x = "<p>not text</p>";</script></head>
<body><!-- a comment <p>hidden</p> -->
<h1>Quarterly&nbsp;notice</h1>
<p>Fennick &amp; Daughters Ltd   appointed
   <b>Ines Marlow</b> as &ldquo;finance director&rdquo; on 4&#160;June&#x2E;</p>
<p data-x="a > b">Second&#8217;s paragraph &unknown; stays.<br>New line.</p>
<noscript>enable scripts</noscript>
</body></html>"#;
    let p = write(dir.path(), "notice.html", html.as_bytes());
    let doc = read_document(&p).unwrap();
    assert_eq!(doc.format, Format::Html);
    assert_eq!(
        doc.text,
        "Notice\n\nQuarterly\u{a0}notice\n\nFennick & Daughters Ltd appointed Ines Marlow as \u{201c}finance director\u{201d} on 4\u{a0}June.\n\nSecond\u{2019}s paragraph &unknown; stays.\nNew line."
    );
    let htm = write(dir.path(), "x.HTM", b"<p>a</p>");
    assert_eq!(read_document(&htm).unwrap().format, Format::Html);
}

#[test]
fn a_docx_is_read_from_word_document_xml() {
    let dir = tempfile::tempdir().unwrap();
    let xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>
<w:p><w:r><w:t>Tallis Freight plc</w:t></w:r><w:r><w:t xml:space="preserve"> named a new </w:t></w:r><w:r><w:t>chief executive.</w:t></w:r></w:p>
<w:p><w:r><w:t>Name:</w:t><w:tab/><w:t>Odile Brack &amp; partners</w:t></w:r><w:r><w:delText>struck out</w:delText></w:r><w:r><w:br/><w:t>From 2021.</w:t></w:r></w:p>
</w:body></w:document>"#;
    let p = write(dir.path(), "letter.docx", &docx(xml));
    let doc = read_document(&p).unwrap();
    assert_eq!(doc.format, Format::Docx);
    assert_eq!(
        doc.text,
        "Tallis Freight plc named a new chief executive.\n\nName:\tOdile Brack & partners\nFrom 2021."
    );
}

#[test]
fn a_file_that_is_not_a_docx_is_unreadable_not_empty() {
    let dir = tempfile::tempdir().unwrap();
    let p = write(dir.path(), "broken.docx", b"not a zip file");
    match read_document(&p) {
        Err(ReadError::Unreadable(why)) => assert!(why.contains(".docx"), "{why}"),
        other => panic!("expected Unreadable, got {other:?}"),
    }
}

#[test]
fn a_pdf_is_read_page_by_page() {
    let dir = tempfile::tempdir().unwrap();
    let page1 = "BT /F1 12 Tf 72 720 Td (Harrow Vale Ltd reported that its manage-) Tj 0 -14 Td (ment board met twice.) Tj ET";
    let page2 =
        "BT /F1 12 Tf 72 720 Td [(Its) -250 (auditor) -250 (is) -250 (Penrose) -250 (LLP.)] TJ ET";
    let p = write(dir.path(), "report.pdf", &pdf(&[page1, page2]));
    let doc = read_document(&p).unwrap();
    assert_eq!(doc.format, Format::Pdf);
    assert_eq!(
        doc.text,
        "Harrow Vale Ltd reported that its manage-\nment board met twice.\n\nIts auditor is Penrose LLP."
    );
    assert_eq!(doc.pages.len(), 2);
    let chars: Vec<char> = doc.text.chars().collect();
    let slice = |s: usize, e: usize| chars[s..e].iter().collect::<String>();
    assert_eq!(doc.pages[0].number, 1);
    assert_eq!(
        slice(doc.pages[0].start, doc.pages[0].end),
        "Harrow Vale Ltd reported that its manage-\nment board met twice."
    );
    assert_eq!(doc.pages[1].number, 2);
    assert_eq!(
        slice(doc.pages[1].start, doc.pages[1].end),
        "Its auditor is Penrose LLP."
    );
    let chunks = chunk_document(&doc);
    assert_eq!(
        chunks.iter().map(|c| c.page).collect::<Vec<_>>(),
        [Some(1), Some(2)],
        "a chunk never crosses a page"
    );
}

/// The text of a one-page PDF in `font` that shows `content` at 10 points.
fn pdf_line(font: &str, extra: &[&str], content: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let page = format!("BT /F1 10 Tf {content} ET");
    let p = write(
        dir.path(),
        "line.pdf",
        &pdf_with_font(font, extra, &[&page]),
    );
    read_document(&p).unwrap().text
}

/// Every character from the space to `~` is half an em wide, 5 points here.
fn half_em_font() -> String {
    format!(
        "<< /Type /Font /Subtype /Type1 /BaseFont /Courier /FirstChar 32 /LastChar 126 /Widths [{}] >>",
        "500 ".repeat(95)
    )
}

#[test]
fn a_pdf_word_placed_letter_by_letter_is_one_word() {
    let font = half_em_font();
    for (what, content, expected) in [
        (
            "a letter where the last one ended",
            "72 720 Td (H) Tj 5 0 Td (a) Tj 5 0 Td (r) Tj 5 0 Td ( ) Tj 5 0 Td (V) Tj",
            "Har V",
        ),
        (
            "kerning, and a gap under a tenth of an em",
            "72 720 Td (A) Tj 4.2 0 Td (V) Tj 5.9 0 Td (o) Tj",
            "AVo",
        ),
        (
            "a word gap that is only a move",
            "72 720 Td (Harrow) Tj 32.5 0 Td (Vale) Tj 60 0 Td (15) Tj",
            "Harrow Vale 15",
        ),
        (
            "text placed further left on the same line",
            "300 720 Td (right) Tj -200 0 Td (left) Tj",
            "right left",
        ),
        (
            "a right-to-left line, each letter before the last",
            "300 720 Td (a) Tj -5 0 Td (b) Tj -5 0 Td (c) Tj -8 0 Td (d) Tj",
            "abc d",
        ),
        (
            "character and word spacing",
            "2 Tc 3 Tw 72 720 Td (a b) Tj 24 0 Td (c) Tj",
            "a bc",
        ),
        (
            "horizontal scaling",
            "50 Tz 72 720 Td (ab) Tj 5 0 Td (c) Tj 5 0 Td (d) Tj",
            "abc d",
        ),
        (
            "adjustments inside TJ",
            "72 720 Td [(a) -90 (b) -90 (c) -90] TJ 17.7 0 Td (d) Tj",
            "abcd",
        ),
        (
            "spacing that ends with its graphics state",
            "q 9 Tc Q 72 720 Td (a) Tj 5 0 Td (b) Tj 14 0 Td (c) Tj",
            "ab c",
        ),
        (
            "a new line after a letter",
            "72 720 Td (a) Tj 5 0 Td (b) Tj -5 -12 Td (c) Tj 5 0 Td (d) Tj",
            "ab\ncd",
        ),
    ] {
        assert_eq!(pdf_line(&font, &[], content), expected, "{what}");
    }
}

#[test]
fn a_pdf_font_without_widths_still_gets_a_space_at_every_move() {
    let helvetica = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>";
    let content = "72 720 Td (Harrow) Tj 40 0 Td (Vale) Tj";
    assert_eq!(pdf_line(helvetica, &[], content), "Harrow Vale");
}

#[test]
fn a_pdf_composite_font_is_measured_by_its_cid_widths() {
    // CIDs 1 to 5 read "a" to "e". The first is 600 wide, the next two 400,
    // and the others take the default, 1000.
    let cmap = "/CIDInit /ProcSet findresource begin
12 dict begin
begincmap
/CMapName /X def
/CMapType 2 def
1 begincodespacerange
<0000> <FFFF>
endcodespacerange
1 beginbfrange
<0001> <0005> <0061>
endbfrange
endcmap
CMapName currentdict /CMap defineresource pop
end
end";
    let cmap = format!("<< /Length {} >>\nstream\n{cmap}\nendstream", cmap.len());
    let font = |w: &str| {
        format!(
            "<< /Type /Font /Subtype /Type0 /BaseFont /X /Encoding /Identity-H /ToUnicode 6 0 R /DescendantFonts [<< /Type /Font /Subtype /CIDFontType2 /BaseFont /X /W {w} >>] >>"
        )
    };
    let content = "72 720 Td <0001> Tj 6 0 Td <0002> Tj 4 0 Td <0003> Tj 4 0 Td <0004> Tj 10 0 Td <0005> Tj 12 0 Td <0001> Tj";
    for w in ["[1 [600] 2 3 400]", "[1 [600 400 400]]"] {
        assert_eq!(pdf_line(&font(w), &[&cmap], content), "abcde a", "{w}");
    }
    // A width table that cannot be read leaves the text as it was.
    for w in ["[1 (x) 2]", "[1 [600 (x)]]"] {
        assert_eq!(pdf_line(&font(w), &[&cmap], content), "a b c d e a", "{w}");
    }
}

#[test]
fn a_pdf_without_a_text_layer_is_reported_not_read() {
    let dir = tempfile::tempdir().unwrap();
    let p = write(
        dir.path(),
        "scan.pdf",
        &pdf(&["q 612 0 0 792 0 0 cm Q", "0 0 m 100 100 l S"]),
    );
    let err = read_document(&p).unwrap_err();
    assert_eq!(err, ReadError::NoTextLayer);
    assert_eq!(err.to_string(), "no text layer, not read");
}

/// A relative path with `/` between its parts on every platform, so one
/// expected list serves Windows too.
fn slashed(p: &Path) -> String {
    p.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

#[test]
fn a_folder_is_read_recursively_in_sorted_order_and_other_files_are_listed() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "b.txt", b"b");
    write(dir.path(), "a.md", b"a");
    write(dir.path(), "sub/c.html", b"<p>c</p>");
    write(dir.path(), "sub/data.csv", b"x,y");
    write(dir.path(), "sub/deeper/d.pdf", b"%PDF");
    write(dir.path(), "logo.png", b"\x89PNG");
    let listing = list_documents(&[dir.path().to_path_buf(), dir.path().join("b.txt")]);
    let names: Vec<String> = listing
        .files
        .iter()
        .map(|p| slashed(p.strip_prefix(dir.path()).unwrap()))
        .collect();
    assert_eq!(
        names,
        ["a.md", "b.txt", "sub/c.html", "sub/deeper/d.pdf"],
        "sorted, recursive, without duplicates"
    );
    let skipped: Vec<String> = listing
        .skipped
        .iter()
        .map(|s| slashed(Path::new(&s.path).strip_prefix(dir.path()).unwrap()))
        .collect();
    assert_eq!(skipped, ["logo.png", "sub/data.csv"]);
    assert!(
        listing
            .skipped
            .iter()
            .all(|s| s.reason.starts_with("not a format this reads"))
    );
    let missing = list_documents(&[dir.path().join("absent.txt")]);
    assert!(missing.files.is_empty());
    assert_eq!(
        missing.skipped.len(),
        1,
        "a missing path is listed, not dropped"
    );
}

/// Every chunk's offsets slice the text back to the chunk, in order, with
/// nothing but whitespace between chunks.
fn assert_offsets_slice_the_text(
    text: &str,
    chunks: &[open_ontologies::documents::chunk::Chunk],
    target: usize,
) {
    let chars: Vec<char> = text.chars().collect();
    let mut previous_end = 0;
    for (i, c) in chunks.iter().enumerate() {
        assert_eq!(c.index, i);
        assert_eq!(
            chars[c.start..c.end].iter().collect::<String>(),
            c.text,
            "chunk {i}"
        );
        assert!(
            c.end - c.start <= target,
            "chunk {i} has {} characters",
            c.end - c.start
        );
        assert!(c.start >= previous_end, "chunk {i} overlaps the one before");
        assert!(
            chars[previous_end..c.start]
                .iter()
                .all(|ch| ch.is_whitespace()),
            "text lost before chunk {i}"
        );
        previous_end = c.end;
    }
    assert!(
        chars[previous_end..].iter().all(|ch| ch.is_whitespace()),
        "text lost after the last chunk"
    );
}

#[test]
fn chunk_offsets_slice_the_document_text_back_to_each_chunk() {
    // Paragraphs of mixed length, one far longer than a chunk, a sentence longer
    // than a chunk, and characters outside ASCII so a byte offset would be wrong.
    let mut text = String::new();
    for i in 0..30 {
        text.push_str(&format!(
            "Paragraph {i}: Quorn & Pellow Ltd \u{2014} caf\u{e9} owner. "
        ));
        text.push_str(&"Ledger entry é. ".repeat(i * 7));
        text.push_str("\n\n");
    }
    text.push_str(&"One very long sentence without a full stop ".repeat(150));
    text.push_str("\n   \n");
    text.push_str("Last.");
    for target in [CHUNK_CHARS, 500, 120] {
        let chunks = chunk_text(&text, &[], target);
        assert!(chunks.len() > 1);
        assert_offsets_slice_the_text(&text, &chunks, target);
    }
}

#[test]
fn a_chunk_ends_at_a_paragraph_break_when_it_can() {
    let a = "A".repeat(2500);
    let b = "B".repeat(2500);
    let text = format!("{a}\n\n{b}");
    let chunks = chunk_text(&text, &[], CHUNK_CHARS);
    assert_eq!(chunks.len(), 2);
    assert_eq!(chunks[0].text, a);
    assert_eq!(chunks[1].text, b);
    // Two short paragraphs share one chunk.
    let short = chunk_text("First.\n\nSecond.", &[], CHUNK_CHARS);
    assert_eq!(short.len(), 1);
    assert_eq!(short[0].text, "First.\n\nSecond.");
}

#[test]
fn a_long_paragraph_is_cut_at_sentence_ends() {
    let sentence = format!("{}.", "word ".repeat(150).trim_end());
    let para = [sentence.as_str(); 10].join(" ");
    let chunks = chunk_text(&para, &[], CHUNK_CHARS);
    assert!(chunks.len() > 1);
    for c in &chunks {
        assert!(
            c.text.ends_with('.'),
            "cut mid-sentence: {:?}",
            &c.text[c.text.len() - 20..]
        );
    }
    assert_offsets_slice_the_text(&para, &chunks, CHUNK_CHARS);
}

#[test]
fn chunk_ids_carry_sixteen_hex_digits_of_the_hash_and_the_index() {
    let sha = sha256_hex(b"x");
    let id = chunk_id(&sha, 7);
    assert_eq!(id, format!("{}:7", &sha[..16]));
    assert_eq!(parse_chunk_id(&id), Some((sha[..16].to_string(), 7)));
    for bad in [
        "",
        "abc:1",
        &format!("{}:x", &sha[..16]),
        &format!("{}:1", &sha[..15]),
        &format!("{}1", &sha[..16]),
    ] {
        assert_eq!(parse_chunk_id(bad), None, "{bad:?}");
    }
}

#[test]
fn a_chunk_id_resolves_until_its_file_changes() {
    let dir = tempfile::tempdir().unwrap();
    let text = format!(
        "{}\n\n{}",
        "Calder Mills Ltd. ".repeat(200),
        "Second part. ".repeat(300)
    );
    let p = write(dir.path(), "minutes.txt", text.as_bytes());
    let doc = read_document(&p).unwrap();
    let sha = doc.sha256.clone();
    let chunks = chunk_document(&doc);
    assert!(chunks.len() >= 2);
    let id = chunk_id(&sha, 1);

    let cache = ChunkCache::new();
    let (got, index) = cache.resolve(&id, &p, &sha).unwrap();
    assert_eq!(index, 1);
    assert_eq!(got.chunks[1], chunks[1]);
    // A fresh cache resolves the same id to the same chunk: nothing depends on it.
    let (again, _) = ChunkCache::new().resolve(&id, &p, &sha).unwrap();
    assert_eq!(again.chunks[1], chunks[1]);

    assert_eq!(
        cache.resolve("nonsense", &p, &sha).unwrap_err(),
        ResolveError::Malformed
    );
    assert_eq!(
        cache.resolve(&chunk_id(&sha, 999), &p, &sha).unwrap_err(),
        ResolveError::NoSuchChunk(999)
    );
    let other = sha256_hex(b"other");
    assert_eq!(
        cache.resolve(&chunk_id(&other, 0), &p, &sha).unwrap_err(),
        ResolveError::Unknown
    );

    std::fs::write(&p, format!("{text} One more line.")).unwrap();
    for c in [&cache, &ChunkCache::new()] {
        match c.resolve(&id, &p, &sha) {
            Err(ResolveError::Stale(why)) => assert!(why.contains("has changed"), "{why}"),
            other => panic!("a changed file must make its chunk ids stale: {other:?}"),
        }
    }
    std::fs::remove_file(&p).unwrap();
    assert!(matches!(
        cache.resolve(&id, &p, &sha),
        Err(ResolveError::Stale(_))
    ));
}
