// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! The one normalisation the quote gate allows, and nothing looser.
//!
//! A quote counts as being in a chunk when the two are equal after: every run
//! of whitespace made one space, curly quotes made straight, every dash made
//! `-`, and a word broken by a hyphen at a line end joined again. Case,
//! punctuation, spelling and word order are compared exactly, so a quote the
//! model paraphrased or made up is not in the chunk.

/// Text after normalisation, with the index of the original character each
/// character of it came from.
#[derive(Clone, Debug)]
pub struct Normalised {
    pub text: String,
    origin: Vec<usize>,
}

/// The character a quote or dash becomes, or `None` for a soft hyphen, which
/// is not text.
fn map_char(c: char) -> Option<char> {
    match c {
        '\u{2018}' | '\u{2019}' | '\u{201a}' | '\u{201b}' => Some('\''),
        '\u{201c}' | '\u{201d}' | '\u{201e}' | '\u{201f}' => Some('"'),
        '\u{2010}'..='\u{2015}' | '\u{2212}' => Some('-'),
        '\u{ad}' => None,
        c => Some(c),
    }
}

/// Normalise `s` for the quote gate.
pub fn normalise(s: &str) -> Normalised {
    let chars: Vec<char> = s.chars().collect();
    let mut out: Vec<char> = Vec::with_capacity(chars.len());
    let mut origin: Vec<usize> = Vec::with_capacity(chars.len());
    let mut i = 0;
    while i < chars.len() {
        let raw = chars[i];
        let mapped = map_char(raw);
        let hyphen = raw == '\u{ad}' || mapped == Some('-');
        if hyphen && out.last().is_some_and(|c| c.is_alphabetic()) {
            if let Some(next) = line_end_join(&chars, i + 1) {
                i = next;
                continue;
            }
        }
        let Some(c) = mapped else {
            i += 1;
            continue;
        };
        if c.is_whitespace() {
            if out.last().is_some_and(|&last| last != ' ') {
                out.push(' ');
                origin.push(i);
            }
        } else {
            out.push(c);
            origin.push(i);
        }
        i += 1;
    }
    if out.last() == Some(&' ') {
        out.pop();
        origin.pop();
    }
    Normalised {
        text: out.into_iter().collect(),
        origin,
    }
}

/// When a hyphen just before `from` ends a line and a lower-case letter starts
/// the next one, the index of that letter: the word was broken across the line
/// and is joined again.
fn line_end_join(chars: &[char], from: usize) -> Option<usize> {
    let mut j = from;
    while j < chars.len() && chars[j] != '\n' && chars[j].is_whitespace() {
        j += 1;
    }
    if chars.get(j) != Some(&'\n') {
        return None;
    }
    j += 1;
    while j < chars.len() && chars[j].is_whitespace() {
        j += 1;
    }
    chars.get(j).filter(|c| c.is_lowercase()).map(|_| j)
}

impl Normalised {
    /// Where `needle` occurs in this text, as a span of the ORIGINAL text in
    /// characters, or `None` when it does not occur or is empty.
    pub fn find(&self, needle: &Normalised) -> Option<(usize, usize)> {
        if needle.text.is_empty() {
            return None;
        }
        let byte = self.text.find(&needle.text)?;
        let start = self.text[..byte].chars().count();
        let len = needle.text.chars().count();
        Some((self.origin[start], self.origin[start + len - 1] + 1))
    }

    pub fn contains(&self, needle: &Normalised) -> bool {
        self.find(needle).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whitespace_quotes_dashes_and_line_end_hyphens_are_normalised() {
        assert_eq!(normalise("  a \n\t b  ").text, "a b");
        assert_eq!(normalise("\u{201c}it\u{2019}s\u{201d}").text, "\"it's\"");
        assert_eq!(
            normalise("2019\u{2013}2021 \u{2014} done").text,
            "2019-2021 - done"
        );
        assert_eq!(normalise("manage-\n  ment").text, "management");
        assert_eq!(normalise("manage\u{ad}\nment").text, "management");
        assert_eq!(normalise("co\u{ad}operate").text, "cooperate");
        // Not at a line end, or not followed by a lower-case letter: kept.
        assert_eq!(normalise("well-known").text, "well-known");
        assert_eq!(normalise("Smith-\nJones").text, "Smith- Jones");
    }

    #[test]
    fn find_gives_the_span_in_the_original_text() {
        let hay = normalise("The   manage-\nment board met.");
        let (s, e) = hay.find(&normalise("management board")).unwrap();
        let original: String = "The   manage-\nment board met."
            .chars()
            .skip(s)
            .take(e - s)
            .collect();
        assert_eq!(original, "manage-\nment board");
        assert!(hay.find(&normalise("")).is_none());
        assert!(
            !hay.contains(&normalise("Management board")),
            "case is compared exactly"
        );
    }
}
