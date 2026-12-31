// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! The translated front pages are the same page as the English one.
//!
//! Word counts mean nothing across English, Chinese, Korean and Japanese, so each
//! translation is held to structural parity instead: the same sections, the
//! same figures (translated where a translated figure exists), and a language
//! switcher that reaches every other page.

use std::path::PathBuf;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(name: &str) -> String {
    std::fs::read_to_string(repo().join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// Every translation of the front page, by file and by the tag its figures carry.
///
/// Another language is one row here. Each check below runs once for each row,
/// so a translation added without its figures fails the same way the Chinese
/// page would.
const TRANSLATIONS: [(&str, &str); 3] = [
    ("README.zh-CN.md", "zh-CN"),
    ("README.ko.md", "ko"),
    ("README.ja.md", "ja"),
];

/// The translated page is the same product, not a shorter one.
#[test]
fn the_translated_page_carries_the_same_structure() {
    let en = read("README.md");
    let heads = |s: &str| -> usize { s.lines().filter(|l| l.starts_with("## ")).count() };
    let he = heads(&en);
    for (file, tag) in TRANSLATIONS {
        let tr = read(file);
        let ht = heads(&tr);
        assert_eq!(
            ht, he,
            "the English page has {he} sections and {file} has {ht}. The translation \
             is a different product, not the same one in another language."
        );

        // Each figure, by stem: the translated page is expected to use the
        // TRANSLATED variant where one exists, and the same file where it does not.
        for (stem, translated) in [
            ("knowledge-graph", true),
            ("certified-claims", true),
            ("demo-certify", false),
            ("pixel-intro.webp", false),
        ] {
            assert!(
                en.contains(stem),
                "README.md no longer shows {stem:?}; remove it from this list"
            );
            assert!(
                tr.contains(stem),
                "{file} is missing the figure {stem:?}. Every page shows the same front \
                 page, or the translation is a different product."
            );
            if translated {
                let tr_file = format!("{stem}.{tag}.svg");
                assert!(
                    repo().join("docs/assets").join(&tr_file).exists(),
                    "{tr_file} does not exist, and {file} is expected to use it"
                );
                assert!(
                    tr.contains(&tr_file),
                    "{file} uses the English {stem:?} figure. The generator emits a {tag} \
                     one, and a page that shows English words inside a translated figure is \
                     the translation that was not finished."
                );
                assert!(!en.contains(&tr_file), "the English page uses the {tag} figure {tr_file:?}");
            }
        }
        // The hosted try page was taken down on 22 December 2026, so a link to
        // it on any front page leads nowhere.
        for (page, text) in [("README.md", &en), (file, &tr)] {
            assert!(
                !text.contains("open-ontologies-try.vercel.app"),
                "{page} links the try page, which no longer exists"
            );
        }
    }
}

/// A reader who lands on one language can reach the others.
///
/// Each page carries the same switcher: its own language in bold, and a link to
/// every other page. A page that nobody links to is a page nobody finds, and a
/// switcher that forgets one language hides that translation.
#[test]
fn every_front_page_links_every_other_language() {
    let pages = [
        ("README.md", "English"),
        ("README.zh-CN.md", "简体中文"),
        ("README.ko.md", "한국어"),
        ("README.ja.md", "日本語"),
        ("README.ar.md", "العربية"),
    ];
    for (file, own) in pages {
        let md = read(file);
        assert!(
            md.contains(&format!("<strong>{own}</strong>")),
            "{file} does not name its own language, {own}, in the switcher"
        );
        for (other, name) in pages {
            if other == file {
                continue;
            }
            assert!(
                md.contains(&format!("<a href=\"{other}\">{name}</a>")),
                "{file} does not link {other} as {name:?}"
            );
        }
    }
}
