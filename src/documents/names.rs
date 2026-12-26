// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! Names to IRIs: entities by their normalised label, and terms minted from
//! the text when no ontology is loaded.
//!
//! Two surface forms are one entity when their labels are equal after NFKC,
//! case folding, collapsing whitespace and trimming punctuation at the ends,
//! once a trailing legal form is set aside: "Acme Ltd", "Acme Limited" and
//! "Acme" are one entity, by [`entity_key`]. Anything looser is for the
//! settling pass to propose and its gate to check; there is no fuzzy matching
//! here.

use unicode_normalization::UnicodeNormalization;

/// The legal forms a name may end with. The two-letter ones are matched with
/// their case as written here, or in capitals, so that a name ending in a word
/// such as "ag" or "sa" keeps it; the others are matched in any case.
pub const LEGAL_FORMS: [&str; 14] = [
    "Ltd",
    "Limited",
    "plc",
    "PLC",
    "Inc",
    "Incorporated",
    "LLC",
    "LLP",
    "GmbH",
    "AG",
    "SA",
    "Corp",
    "Corporation",
    "Co",
];

fn is_legal_form(word: &str) -> bool {
    LEGAL_FORMS.iter().any(|form| {
        if form.chars().count() <= 2 {
            word == *form || word == form.to_uppercase()
        } else {
            word.eq_ignore_ascii_case(form)
        }
    })
}

/// `label` without the legal form it ends with, if it ends with one, with or
/// without a full stop and after a comma or not: "Acme Ltd.", "Acme, Inc"
/// and "Acme" all give "Acme". A label that is a legal form and nothing else
/// is given back whole.
pub fn strip_legal_form(label: &str) -> &str {
    let core = label.trim_end_matches(|c: char| !c.is_alphanumeric());
    let Some((cut, sep)) = core
        .char_indices()
        .rev()
        .find(|(_, c)| c.is_whitespace() || *c == ',')
    else {
        return label;
    };
    let word = &core[cut + sep.len_utf8()..];
    if !is_legal_form(word) {
        return label;
    }
    let rest = core[..cut].trim_end_matches(|c: char| c.is_whitespace() || c == ',');
    if rest.chars().any(char::is_alphanumeric) {
        rest
    } else {
        label
    }
}

/// Whether `label` ends with a legal form.
pub fn has_legal_form(label: &str) -> bool {
    strip_legal_form(label).len() != label.len()
}

/// What entity resolution compares: the label normalised, its legal form set
/// aside.
pub fn entity_key(label: &str) -> String {
    normalise_label(strip_legal_form(label))
}

/// A label as entity resolution compares it.
pub fn normalise_label(label: &str) -> String {
    let folded: String = label.nfkc().collect::<String>().to_lowercase();
    let collapsed = folded.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_string()
}

/// The path segment for a normalised label: letters and digits kept, a space
/// written `-`, and every other character percent-encoded, `-` included, so two
/// different labels never share a segment.
pub fn slug(normalised: &str) -> String {
    let mut out = String::with_capacity(normalised.len());
    for c in normalised.chars() {
        if c.is_alphanumeric() {
            out.push(c);
        } else if c == ' ' {
            out.push('-');
        } else {
            let mut buf = [0u8; 4];
            for b in c.encode_utf8(&mut buf).bytes() {
                out.push_str(&format!("%{b:02X}"));
            }
        }
    }
    out
}

/// The IRI of the entity a surface form names, under `base`, or `None` when
/// the form has no letter or digit in it.
pub fn entity_iri(base: &str, surface: &str) -> Option<String> {
    let n = normalise_label(surface);
    (!n.is_empty()).then(|| format!("{base}{}", slug(&n)))
}

/// The namespace minted terms go in, under `base`. A `#` cannot occur in an
/// entity's segment, so a term never takes an entity's IRI.
pub fn terms_namespace(base: &str) -> String {
    format!("{base}terms#")
}

fn words(text: &str) -> Vec<String> {
    let nfkc: String = text.nfkc().collect();
    nfkc.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

fn upper_first(w: &str) -> String {
    let mut cs = w.chars();
    match cs.next() {
        Some(f) => f.to_uppercase().chain(cs).collect(),
        None => String::new(),
    }
}

/// `chief executive` as `chiefExecutive`. A first word written all in capitals
/// is lowered whole, so `CEO` becomes `ceo` and not `cEO`.
pub fn lower_camel(text: &str) -> String {
    let ws = words(text);
    let mut out = String::new();
    for (i, w) in ws.iter().enumerate() {
        if i == 0 {
            if w.chars().all(|c| !c.is_lowercase()) {
                out.push_str(&w.to_lowercase());
            } else {
                let mut cs = w.chars();
                if let Some(f) = cs.next() {
                    out.extend(f.to_lowercase());
                    out.extend(cs);
                }
            }
        } else {
            out.push_str(&upper_first(w));
        }
    }
    out
}

/// `limited company` as `LimitedCompany`.
pub fn upper_camel(text: &str) -> String {
    words(text).iter().map(|w| upper_first(w)).collect()
}

/// A name as the vocabulary gate compares it with a term's local name or
/// label: letters and digits only, lower case.
pub fn term_key(text: &str) -> String {
    let nfkc: String = text.nfkc().collect();
    nfkc.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// The part of an IRI after its last `#` or `/`.
pub fn local_name(iri: &str) -> &str {
    iri.rsplit(['#', '/']).next().unwrap_or(iri)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_normalise_by_nfkc_case_whitespace_and_end_punctuation() {
        assert_eq!(normalise_label("  Acme   LTD. "), "acme ltd");
        assert_eq!(normalise_label("\u{201c}Acme Ltd\u{201d},"), "acme ltd");
        assert_eq!(
            normalise_label("\u{ff21}cme"),
            "acme",
            "NFKC folds a full-width letter"
        );
        assert_eq!(normalise_label("..."), "");
    }

    #[test]
    fn the_same_normalised_label_gives_the_same_iri_and_different_ones_never_collide() {
        let b = "http://example.org/data/";
        assert_eq!(entity_iri(b, "Acme Ltd"), entity_iri(b, " acme  ltd."));
        assert_eq!(
            entity_iri(b, "Acme Ltd").unwrap(),
            "http://example.org/data/acme-ltd"
        );
        assert_ne!(entity_iri(b, "acme-ltd"), entity_iri(b, "acme ltd"));
        assert_eq!(
            entity_iri(b, "O'Neil & Co").unwrap(),
            "http://example.org/data/o%27neil-%26-co"
        );
        assert_eq!(entity_iri(b, "?!"), None);
    }

    #[test]
    fn a_trailing_legal_form_is_set_aside_with_or_without_a_full_stop_or_comma() {
        for name in [
            "Acme Ltd",
            "Acme Ltd.",
            "Acme Limited",
            "ACME LIMITED",
            "Acme plc",
            "Acme PLC",
            "Acme, Inc.",
            "Acme Inc",
            "Acme Incorporated",
            "Acme LLC",
            "Acme LLP",
            "Acme GmbH",
            "Acme AG",
            "Acme SA",
            "Acme Corp.",
            "Acme Corporation",
            "Acme Co",
            "Acme & Co.",
            "Acme",
        ] {
            assert_eq!(entity_key(name), "acme", "{name}");
        }
        assert!(has_legal_form("Acme, Inc."));
        assert!(!has_legal_form("Acme"));
        assert_eq!(strip_legal_form("Acme Ltd."), "Acme");
        // A comma separates the form with no space after it, and goes with it.
        assert_eq!(entity_key("Acme,Inc"), "acme");
        assert_eq!(strip_legal_form("Acme, Inc."), "Acme");
        // A word that only looks like one is kept: two-letter forms keep
        // their case, and a legal form alone is a name.
        assert_eq!(entity_key("Precision ag"), "precision ag");
        assert_eq!(entity_key("Casa sa"), "casa sa");
        assert_eq!(entity_key("Limited"), "limited");
        assert_eq!(entity_key("Ltd."), "ltd");
        assert_eq!(strip_legal_form("& Co"), "& Co");
        assert_eq!(entity_key("& Co"), "co");
        // Only the last word is a legal form, and only one is set aside.
        assert_eq!(entity_key("Limited Editions Ltd"), "limited editions");
        assert_eq!(entity_key("Acme Co Ltd"), "acme co");
        assert_ne!(entity_key("Acme Holdings"), entity_key("Acme"));
    }

    #[test]
    fn terms_are_minted_in_camel_case() {
        assert_eq!(lower_camel("chief executive"), "chiefExecutive");
        assert_eq!(lower_camel("CEO"), "ceo");
        assert_eq!(lower_camel("founded in"), "foundedIn");
        assert_eq!(lower_camel("chiefExecutive"), "chiefExecutive");
        assert_eq!(upper_camel("limited company"), "LimitedCompany");
        assert_eq!(upper_camel("Person"), "Person");
        assert_eq!(term_key("Chief Executive"), term_key("chiefExecutive"));
    }
}
