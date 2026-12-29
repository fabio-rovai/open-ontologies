// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! The OWL 2 datatype map for the tableau (Structural Specification,
//! Section 4): datatypes, literals and their values, value sets, data ranges
//! and the datatype checker of Motik and Horrocks (*OWL Datatypes: Design and
//! Implementation*, ISWC 2008).
//!
//! Values compare by identity, as Section 4 defines it: `"1"^^xsd:integer`,
//! `"01"^^xsd:integer` and `"1.0"^^xsd:decimal` are one value,
//! `"-0.0"^^xsd:float` and `"0.0"^^xsd:float` are two, and values of
//! different value spaces are never one. Nothing here knows the tableau; it
//! sees a data node only as the set its labels name.

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use crate::automata::{Dfa, STATES};
use crate::xsd_regex::{CharSet, Re, Reading, read_pattern, spec_pattern};

pub const XSD: &str = "http://www.w3.org/2001/XMLSchema#";
pub const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
pub const OWL: &str = "http://www.w3.org/2002/07/owl#";
pub const RDFS_LITERAL: &str = "http://www.w3.org/2000/01/rdf-schema#Literal";

/// An exact rational: every value of the `owl:real` line this map can name.
pub type Q = BigRational;

/// One datatype of the OWL 2 datatype map (Section 4), or `rdfs:Literal`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Dt {
    Literal,
    Real,
    Rational,
    Decimal,
    Integer,
    NonNegativeInteger,
    NonPositiveInteger,
    PositiveInteger,
    NegativeInteger,
    Long,
    Int,
    Short,
    Byte,
    UnsignedLong,
    UnsignedInt,
    UnsignedShort,
    UnsignedByte,
    Double,
    Float,
    String,
    NormalizedString,
    Token,
    Language,
    Name,
    NCName,
    NMToken,
    PlainLiteral,
    Boolean,
    HexBinary,
    Base64Binary,
    AnyUri,
    DateTime,
    DateTimeStamp,
    XmlLiteral,
}

/// Every datatype of the map with its IRI.
pub const MAP: &[(Dt, &str)] = &[
    (Dt::Literal, "http://www.w3.org/2000/01/rdf-schema#Literal"),
    (Dt::Real, "http://www.w3.org/2002/07/owl#real"),
    (Dt::Rational, "http://www.w3.org/2002/07/owl#rational"),
    (Dt::Decimal, "http://www.w3.org/2001/XMLSchema#decimal"),
    (Dt::Integer, "http://www.w3.org/2001/XMLSchema#integer"),
    (
        Dt::NonNegativeInteger,
        "http://www.w3.org/2001/XMLSchema#nonNegativeInteger",
    ),
    (
        Dt::NonPositiveInteger,
        "http://www.w3.org/2001/XMLSchema#nonPositiveInteger",
    ),
    (
        Dt::PositiveInteger,
        "http://www.w3.org/2001/XMLSchema#positiveInteger",
    ),
    (
        Dt::NegativeInteger,
        "http://www.w3.org/2001/XMLSchema#negativeInteger",
    ),
    (Dt::Long, "http://www.w3.org/2001/XMLSchema#long"),
    (Dt::Int, "http://www.w3.org/2001/XMLSchema#int"),
    (Dt::Short, "http://www.w3.org/2001/XMLSchema#short"),
    (Dt::Byte, "http://www.w3.org/2001/XMLSchema#byte"),
    (
        Dt::UnsignedLong,
        "http://www.w3.org/2001/XMLSchema#unsignedLong",
    ),
    (
        Dt::UnsignedInt,
        "http://www.w3.org/2001/XMLSchema#unsignedInt",
    ),
    (
        Dt::UnsignedShort,
        "http://www.w3.org/2001/XMLSchema#unsignedShort",
    ),
    (
        Dt::UnsignedByte,
        "http://www.w3.org/2001/XMLSchema#unsignedByte",
    ),
    (Dt::Double, "http://www.w3.org/2001/XMLSchema#double"),
    (Dt::Float, "http://www.w3.org/2001/XMLSchema#float"),
    (Dt::String, "http://www.w3.org/2001/XMLSchema#string"),
    (
        Dt::NormalizedString,
        "http://www.w3.org/2001/XMLSchema#normalizedString",
    ),
    (Dt::Token, "http://www.w3.org/2001/XMLSchema#token"),
    (Dt::Language, "http://www.w3.org/2001/XMLSchema#language"),
    (Dt::Name, "http://www.w3.org/2001/XMLSchema#Name"),
    (Dt::NCName, "http://www.w3.org/2001/XMLSchema#NCName"),
    (Dt::NMToken, "http://www.w3.org/2001/XMLSchema#NMTOKEN"),
    (
        Dt::PlainLiteral,
        "http://www.w3.org/1999/02/22-rdf-syntax-ns#PlainLiteral",
    ),
    (Dt::Boolean, "http://www.w3.org/2001/XMLSchema#boolean"),
    (Dt::HexBinary, "http://www.w3.org/2001/XMLSchema#hexBinary"),
    (
        Dt::Base64Binary,
        "http://www.w3.org/2001/XMLSchema#base64Binary",
    ),
    (Dt::AnyUri, "http://www.w3.org/2001/XMLSchema#anyURI"),
    (Dt::DateTime, "http://www.w3.org/2001/XMLSchema#dateTime"),
    (
        Dt::DateTimeStamp,
        "http://www.w3.org/2001/XMLSchema#dateTimeStamp",
    ),
    (
        Dt::XmlLiteral,
        "http://www.w3.org/1999/02/22-rdf-syntax-ns#XMLLiteral",
    ),
];

impl Dt {
    /// The datatype an IRI names, with or without angle brackets.
    pub fn from_iri(iri: &str) -> Option<Dt> {
        let iri = iri.trim_start_matches('<').trim_end_matches('>');
        MAP.iter().find(|(_, i)| *i == iri).map(|(d, _)| *d)
    }

    pub fn iri(self) -> &'static str {
        MAP.iter()
            .find(|(d, _)| *d == self)
            .map(|(_, i)| *i)
            .expect("every datatype is in MAP")
    }

    /// The inclusive bounds of an integer type (XML Schema 1.1 Part 2,
    /// Section 3.4), `None` for a type that is not one.
    pub fn integer_bounds(self) -> Option<(Option<BigInt>, Option<BigInt>)> {
        use Dt::*;
        let b = |s: &str| Some(s.parse::<BigInt>().expect("a literal bound"));
        Some(match self {
            Integer => (None, None),
            NonNegativeInteger => (b("0"), None),
            PositiveInteger => (b("1"), None),
            NonPositiveInteger => (None, b("0")),
            NegativeInteger => (None, b("-1")),
            Long => (b("-9223372036854775808"), b("9223372036854775807")),
            Int => (b("-2147483648"), b("2147483647")),
            Short => (b("-32768"), b("32767")),
            Byte => (b("-128"), b("127")),
            UnsignedLong => (b("0"), b("18446744073709551615")),
            UnsignedInt => (b("0"), b("4294967295")),
            UnsignedShort => (b("0"), b("65535")),
            UnsignedByte => (b("0"), b("255")),
            _ => return None,
        })
    }

    /// The six string types XML Schema defines by a pattern, each with its
    /// automaton (`pattern_type`).
    pub fn by_pattern(self) -> bool {
        matches!(
            self,
            Dt::NormalizedString | Dt::Token | Dt::Language | Dt::Name | Dt::NCName | Dt::NMToken
        )
    }
}

/// A data value, compared by identity (Section 4). Floating-point values
/// are their bit patterns, with one NaN each, so `-0` and `+0` are two
/// values. A date and time is its instant in seconds and its offset in
/// minutes; one with no time zone has `tz: None` and its local instant.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Value {
    Real(Q),
    Float(u32),
    Double(u64),
    Str(String),
    Lang(String, String),
    Bool(bool),
    Hex(Vec<u8>),
    Base64(Vec<u8>),
    Uri(String),
    DateTime { instant: Q, tz: Option<i16> },
    Xml(String),
}

/// What a literal is under the map.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Read {
    /// A value, with the datatype the literal named.
    Value(Dt, Value),
    /// A datatype of the map with a lexical form outside its lexical space,
    /// or an integer outside its subtype (`"300"^^xsd:byte`).
    IllTyped,
    /// A datatype outside the map.
    Foreign,
}

/// The level of a rational on the `owl:real` line (Section 4.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Integer = 0,
    Decimal = 1,
    Rational = 2,
}

/// A `BigRational` is kept in lowest terms, so its denominator decides.
pub fn level_of(q: &Q) -> Level {
    if q.denom().is_one() {
        return Level::Integer;
    }
    let mut d = q.denom().clone();
    for p in [BigInt::from(2), BigInt::from(5)] {
        while (&d % &p).is_zero() {
            d /= &p;
        }
    }
    if d.is_one() {
        Level::Decimal
    } else {
        Level::Rational
    }
}

/// XML 1.0 `Char`: the alphabet of every string value.
pub fn is_xml_char(c: char) -> bool {
    matches!(c as u32, 0x9 | 0xA | 0xD | 0x20..=0xD7FF | 0xE000..=0xFFFD | 0x10000..=0x10FFFF)
}

pub fn f64_bits(f: f64) -> u64 {
    if f.is_nan() {
        0x7ff8_0000_0000_0000
    } else {
        f.to_bits()
    }
}

pub fn f32_bits(f: f32) -> u32 {
    if f.is_nan() { 0x7fc0_0000 } else { f.to_bits() }
}

/// The lexical form, datatype IRI and language tag of a literal in the
/// N-Triples spelling the store holds, or `None` for a term that is no
/// literal.
pub fn split_literal(term: &str) -> Option<(String, Option<String>, Option<String>)> {
    let rest = term.strip_prefix('"')?;
    let mut lex = String::new();
    let mut chars = rest.char_indices();
    let mut end = None;
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => {
                end = Some(i);
                break;
            }
            '\\' => {
                let (_, e) = chars.next()?;
                match e {
                    'n' => lex.push('\n'),
                    't' => lex.push('\t'),
                    'r' => lex.push('\r'),
                    'b' => lex.push('\u{8}'),
                    'f' => lex.push('\u{c}'),
                    '"' | '\'' | '\\' => lex.push(e),
                    'u' | 'U' => {
                        let n = if e == 'u' { 4 } else { 8 };
                        let hex: String = (0..n)
                            .filter_map(|_| chars.next().map(|(_, h)| h))
                            .collect();
                        lex.push(char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?);
                    }
                    _ => return None,
                }
            }
            c => lex.push(c),
        }
    }
    let tail = &rest[end? + 1..];
    if let Some(iri) = tail.strip_prefix("^^") {
        return Some((
            lex,
            Some(
                iri.trim_start_matches('<')
                    .trim_end_matches('>')
                    .to_string(),
            ),
            None,
        ));
    }
    if let Some(tag) = tail.strip_prefix('@') {
        return Some((lex, None, Some(tag.to_string())));
    }
    tail.is_empty().then_some((lex, None, None))
}

/// A literal under the lexical mappings of the map. A literal with a tag is
/// `rdf:PlainLiteral` (`"x"@en` is `"x@en"^^rdf:PlainLiteral`), and one with
/// neither tag nor datatype is `xsd:string`.
pub fn read_literal(lex: &str, dt: Option<&str>, lang: Option<&str>) -> Read {
    if let Some(tag) = lang {
        if !lang_tag(tag) || !lex.chars().all(is_xml_char) {
            return Read::IllTyped;
        }
        return Read::Value(
            Dt::PlainLiteral,
            Value::Lang(lex.to_string(), tag.to_ascii_lowercase()),
        );
    }
    let Some(iri) = dt else {
        return string(lex).map_or(Read::IllTyped, |v| Read::Value(Dt::String, v));
    };
    let Some(d) = Dt::from_iri(iri) else {
        return Read::Foreign;
    };
    match lexical(d, lex) {
        Some(v) => Read::Value(d, v),
        None => Read::IllTyped,
    }
}

/// The whitespace rule of a string datatype defined by a pattern (XML Schema
/// 1.1 Part 2, Section 4.3.6): `xsd:normalizedString` replaces each tab, line
/// feed and carriage return by a space, and the others then also collapse
/// each run of spaces to one and trim both ends.
pub fn white_space(d: Dt, lex: &str) -> String {
    let replaced: String = lex
        .chars()
        .map(|c| {
            if matches!(c, '\t' | '\n' | '\r') {
                ' '
            } else {
                c
            }
        })
        .collect();
    if d == Dt::NormalizedString {
        return replaced;
    }
    replaced
        .split(' ')
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// How a literal of a string datatype defined by a pattern reads: `None`
/// when its whitespace-normalised form is outside the type (it is ill-typed),
/// else its value by the specification and whether HermiT reads the literal
/// as that value too: it keeps the spelling, and reads the type its own way.
pub fn pattern_literal(d: Dt, lex: &str) -> Option<(String, bool)> {
    let t = pattern_type(d);
    let w = white_space(d, lex);
    if !t.spec.contains(&w) {
        return None;
    }
    let sure = w == lex && t.lo.contains(lex);
    Some((w, sure))
}

/// `T24:00:00`, which XML Schema 1.1 maps to the next day's midnight and
/// HermiT reads as a value of its own.
pub fn hour_24(lex: &str) -> bool {
    lex.split_once('T')
        .is_some_and(|(_, t)| t.starts_with("24:"))
}

fn lexical(d: Dt, s: &str) -> Option<Value> {
    use Dt::*;
    match d {
        // Neither has lexical forms of its own (Section 4.1, Section 4).
        Literal | Real => None,
        Rational => rational(s).map(Value::Real),
        Decimal => decimal(s).map(Value::Real),
        Double => double(s).map(|f| Value::Double(f64_bits(f))),
        Float => float(s).map(|f| Value::Float(f32_bits(f))),
        String | NormalizedString | Token | Language | Name | NCName | NMToken => string(s),
        PlainLiteral => plain(s),
        Boolean => match s {
            "true" | "1" => Some(Value::Bool(true)),
            "false" | "0" => Some(Value::Bool(false)),
            _ => None,
        },
        HexBinary => hex(s).map(Value::Hex),
        Base64Binary => base64(s).map(Value::Base64),
        AnyUri => s
            .chars()
            .all(is_xml_char)
            .then(|| Value::Uri(s.to_string())),
        DateTime => date_time(s).map(|(instant, tz)| Value::DateTime { instant, tz }),
        DateTimeStamp => date_time(s)
            .filter(|(_, tz)| tz.is_some())
            .map(|(instant, tz)| Value::DateTime { instant, tz }),
        XmlLiteral => Some(Value::Xml(s.to_string())),
        _ => {
            let n = integer(s)?;
            let (lo, hi) = d.integer_bounds()?;
            (lo.is_none_or(|lo| n >= lo) && hi.is_none_or(|hi| n <= hi))
                .then(|| Value::Real(Q::from_integer(n)))
        }
    }
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn sign(s: &str) -> (bool, &str) {
    match s.as_bytes().first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    }
}

fn integer(s: &str) -> Option<BigInt> {
    let (neg, d) = sign(s);
    if !digits(d) {
        return None;
    }
    let n: BigInt = d.parse().ok()?;
    Some(if neg { -n } else { n })
}

fn decimal(s: &str) -> Option<Q> {
    let (neg, d) = sign(s);
    let (int, frac) = d.split_once('.').unwrap_or((d, ""));
    if (int.is_empty() && frac.is_empty())
        || !(int.is_empty() || digits(int))
        || !(frac.is_empty() || digits(frac))
    {
        return None;
    }
    let all = format!("{int}{frac}");
    let num: BigInt = if all.is_empty() {
        BigInt::zero()
    } else {
        all.parse().ok()?
    };
    let q = Q::new(num, BigInt::from(10).pow(frac.len() as u32));
    Some(if neg { -q } else { q })
}

/// `owl:rational`: an integer, `/`, and a positive integer (Section 4.1).
fn rational(s: &str) -> Option<Q> {
    let (n, d) = s.split_once('/')?;
    let (n, d) = (integer(n)?, d);
    if !digits(d) {
        return None;
    }
    let d: BigInt = d.parse().ok()?;
    (!d.is_zero()).then(|| Q::new(n, d))
}

/// The lexical space of `xsd:double` and `xsd:float` (XML Schema 1.1 Part 2,
/// Section 3.3.5), which `str::parse` is wider than (it takes `inf`).
fn float_lexical(s: &str) -> bool {
    if matches!(s, "INF" | "+INF" | "-INF" | "NaN") {
        return true;
    }
    let (_, d) = sign(s);
    let (mant, exp) = match d.find(['e', 'E']) {
        Some(i) => (&d[..i], Some(&d[i + 1..])),
        None => (d, None),
    };
    let (i, f) = mant.split_once('.').unwrap_or((mant, ""));
    let mant_ok = !(i.is_empty() && f.is_empty())
        && (i.is_empty() || digits(i))
        && (f.is_empty() || digits(f));
    mant_ok && exp.is_none_or(|e| digits(sign(e).1))
}

/// `str::parse` rounds to nearest, ties to even, which is the lexical
/// mapping XML Schema 1.1 gives.
fn double(s: &str) -> Option<f64> {
    if !float_lexical(s) {
        return None;
    }
    match s {
        "INF" | "+INF" => Some(f64::INFINITY),
        "-INF" => Some(f64::NEG_INFINITY),
        "NaN" => Some(f64::NAN),
        _ => s.parse().ok(),
    }
}

fn float(s: &str) -> Option<f32> {
    if !float_lexical(s) {
        return None;
    }
    match s {
        "INF" | "+INF" => Some(f32::INFINITY),
        "-INF" => Some(f32::NEG_INFINITY),
        "NaN" => Some(f32::NAN),
        _ => s.parse().ok(),
    }
}

fn string(s: &str) -> Option<Value> {
    s.chars()
        .all(is_xml_char)
        .then(|| Value::Str(s.to_string()))
}

/// A BCP 47 tag in the shape RDF requires: letters, then sub-tags of letters
/// and digits, each of one to eight.
fn lang_tag(t: &str) -> bool {
    let mut parts = t.split('-');
    let first = parts.next().unwrap_or("");
    (1..=8).contains(&first.len())
        && first.bytes().all(|b| b.is_ascii_alphabetic())
        && parts.all(|p| (1..=8).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric()))
}

/// `rdf:PlainLiteral`: the text, `@`, and a tag that may be empty.
fn plain(s: &str) -> Option<Value> {
    let (text, tag) = s.rsplit_once('@')?;
    if !text.chars().all(is_xml_char) {
        return None;
    }
    if tag.is_empty() {
        return Some(Value::Str(text.to_string()));
    }
    lang_tag(tag).then(|| Value::Lang(text.to_string(), tag.to_ascii_lowercase()))
}

fn hex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok())
        .collect()
}

/// `xsd:base64Binary` (XML Schema 1.1 Part 2, Section 3.3.17): single spaces
/// between characters, at most two `=` at the end, and no stray bits in the
/// last character before them.
fn base64(s: &str) -> Option<Vec<u8>> {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    if s.starts_with(' ') || s.ends_with(' ') || s.contains("  ") {
        return None;
    }
    let t: Vec<u8> = s.bytes().filter(|&b| b != b' ').collect();
    if !t.len().is_multiple_of(4) {
        return None;
    }
    let pad = t.iter().rev().take_while(|&&b| b == b'=').count();
    if pad > 2 || t[..t.len() - pad].contains(&b'=') {
        return None;
    }
    let (mut acc, mut nbits, mut out) = (0u32, 0u32, Vec::new());
    for &b in &t[..t.len() - pad] {
        acc = (acc << 6) | ALPHABET.iter().position(|&a| a == b)? as u32;
        nbits += 6;
        if nbits >= 8 {
            nbits -= 8;
            out.push((acc >> nbits) as u8);
            acc &= (1 << nbits) - 1;
        }
    }
    (acc == 0).then_some(out)
}

fn leap(y: i64) -> bool {
    y.rem_euclid(4) == 0 && (y.rem_euclid(100) != 0 || y.rem_euclid(400) == 0)
}

fn days_in_month(y: i64, m: u32) -> u32 {
    match m {
        2 if leap(y) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Days from 0000-03-01 in the proleptic Gregorian calendar, year 0 being
/// 1 BCE as XML Schema 1.1 has it. Only differences are ever used.
fn days_from_civil(y: i64, m: u32, d: u32) -> i128 {
    let y = (if m <= 2 { y - 1 } else { y }) as i128;
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = ((m + 9) % 12) as i128;
    let doy = (153 * mp + 2) / 5 + d as i128 - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy
}

/// `(instant, offset)` of an `xsd:dateTime` lexical form (XML Schema 1.1
/// Part 2, Section 3.3.7): the instant in seconds with the offset taken off
/// when there is one, and the offset in minutes. A year of more than fifteen
/// digits is not read, so its literal is reported as outside the lexical
/// space, which is the safe side.
fn date_time(s: &str) -> Option<(Q, Option<i16>)> {
    let (neg, rest) = match s.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, s),
    };
    let (date, time) = rest.split_once('T')?;
    let mut d = date.splitn(3, '-');
    let (ys, ms, ds) = (d.next()?, d.next()?, d.next()?);
    if ys.len() < 4 || ys.len() > 15 || !digits(ys) || (ys.len() > 4 && ys.starts_with('0')) {
        return None;
    }
    if ms.len() != 2 || ds.len() != 2 || !digits(ms) || !digits(ds) {
        return None;
    }
    let y: i64 = ys.parse().ok()?;
    let y = if neg { -y } else { y };
    let (m, day): (u32, u32) = (ms.parse().ok()?, ds.parse().ok()?);
    if !(1..=12).contains(&m) || day < 1 || day > days_in_month(y, m) {
        return None;
    }
    let (clock, tz) = if let Some(c) = time.strip_suffix('Z') {
        (c, Some(0i16))
    } else if time.len() > 6 && matches!(time.as_bytes()[time.len() - 6], b'+' | b'-') {
        let (c, z) = time.split_at(time.len() - 6);
        let (hh, colon, mm) = (&z[1..3], &z[3..4], &z[4..6]);
        if colon != ":" || !digits(hh) || !digits(mm) {
            return None;
        }
        let (hh, mm): (i16, i16) = (hh.parse().ok()?, mm.parse().ok()?);
        if hh > 14 || mm > 59 || (hh == 14 && mm > 0) {
            return None;
        }
        let off = hh * 60 + mm;
        (c, Some(if z.starts_with('-') { -off } else { off }))
    } else {
        (time, None)
    };
    let mut t = clock.splitn(3, ':');
    let (hs, mins, ss) = (t.next()?, t.next()?, t.next()?);
    if hs.len() != 2 || mins.len() != 2 || !digits(hs) || !digits(mins) {
        return None;
    }
    let (si, sf) = ss.split_once('.').unwrap_or((ss, ""));
    if si.len() != 2 || !digits(si) || (ss.contains('.') && !digits(sf)) {
        return None;
    }
    let (h, mi): (i128, i128) = (hs.parse().ok()?, mins.parse().ok()?);
    let sec = decimal(ss)?;
    if mi > 59
        || sec >= Q::from_integer(60.into())
        || h > 24
        || (h == 24 && (mi != 0 || !sec.is_zero()))
    {
        return None;
    }
    let whole = days_from_civil(y, m, day) * 86_400 + h * 3_600 + mi * 60;
    let mut instant = Q::from_integer(BigInt::from(whole)) + sec;
    if let Some(o) = tz {
        instant -= Q::from_integer(BigInt::from(o as i64 * 60));
    }
    Some((instant, tz))
}
/// Stands for infinitely many: every count saturates here.
pub const INF: u128 = u128::MAX;

/// A cut in an ordered line: just below or just above a value, or past
/// either end. An interval is the stretch from one cut to a later one, so
/// `[a, b]` is `Below(a)..Above(b)` and `(a, b)` is `Above(a)..Below(b)`,
/// and open and closed ends need no case of their own.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Cut<T> {
    NegInf,
    Below(T),
    Above(T),
    PosInf,
}

impl<T: Ord> Ord for Cut<T> {
    fn cmp(&self, o: &Self) -> Ordering {
        use Cut::*;
        match (self, o) {
            (NegInf, NegInf) | (PosInf, PosInf) => Ordering::Equal,
            (NegInf, _) | (_, PosInf) => Ordering::Less,
            (_, NegInf) | (PosInf, _) => Ordering::Greater,
            (Below(a), Below(b)) | (Above(a), Above(b)) => a.cmp(b),
            (Below(a), Above(b)) => {
                if a <= b {
                    Ordering::Less
                } else {
                    Ordering::Greater
                }
            }
            (Above(a), Below(b)) => {
                if a < b {
                    Ordering::Less
                } else {
                    Ordering::Greater
                }
            }
        }
    }
}

impl<T: Ord> PartialOrd for Cut<T> {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

/// A finite union of intervals, sorted, disjoint and with no two touching,
/// so two equal sets are equal vectors.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Line<T>(pub Vec<(Cut<T>, Cut<T>)>);

impl<T: Ord + Clone> Line<T> {
    pub fn empty() -> Self {
        Line(Vec::new())
    }
    pub fn full() -> Self {
        Line(vec![(Cut::NegInf, Cut::PosInf)])
    }
    pub fn point(v: T) -> Self {
        Line(vec![(Cut::Below(v.clone()), Cut::Above(v))])
    }
    pub fn span(lo: Cut<T>, hi: Cut<T>) -> Self {
        if lo < hi {
            Line(vec![(lo, hi)])
        } else {
            Line::empty()
        }
    }
    pub fn contains(&self, v: &T) -> bool {
        let (b, a) = (Cut::Below(v.clone()), Cut::Above(v.clone()));
        self.0.iter().any(|(lo, hi)| *lo <= b && a <= *hi)
    }
    pub fn complement(&self) -> Self {
        let mut out = Vec::new();
        let mut at = Cut::NegInf;
        for (a, b) in &self.0 {
            if at < *a {
                out.push((at.clone(), a.clone()));
            }
            at = b.clone();
        }
        if at < Cut::PosInf {
            out.push((at, Cut::PosInf));
        }
        Line(out)
    }
    pub fn intersect(&self, o: &Self) -> Self {
        let (mut i, mut j, mut out) = (0, 0, Vec::new());
        while i < self.0.len() && j < o.0.len() {
            let lo = (&self.0[i].0).max(&o.0[j].0).clone();
            let hi = (&self.0[i].1).min(&o.0[j].1).clone();
            if lo < hi {
                out.push((lo, hi));
            }
            if self.0[i].1 < o.0[j].1 {
                i += 1
            } else {
                j += 1
            }
        }
        Line(out)
    }
    pub fn union(&self, o: &Self) -> Self {
        self.complement().intersect(&o.complement()).complement()
    }
}

/// The first and last integer of an interval over the rationals, `None`
/// when it is unbounded.
fn int_span_q(lo: &Cut<Q>, hi: &Cut<Q>) -> Option<(BigInt, BigInt)> {
    let first = match lo {
        Cut::Below(v) => v.ceil().to_integer(),
        Cut::Above(v) => v.floor().to_integer() + 1,
        _ => return None,
    };
    let last = match hi {
        Cut::Above(v) => v.floor().to_integer(),
        Cut::Below(v) => v.ceil().to_integer() - 1,
        _ => return None,
    };
    Some((first, last))
}

/// The same over the integers, for lengths and float keys.
fn int_span(lo: &Cut<i128>, hi: &Cut<i128>) -> Option<(i128, i128)> {
    let first = match lo {
        Cut::Below(v) => *v,
        Cut::Above(v) => v + 1,
        _ => return None,
    };
    let last = match hi {
        Cut::Above(v) => *v,
        Cut::Below(v) => v - 1,
        _ => return None,
    };
    Some((first, last))
}

fn pow_sat(base: u128, exp: i128) -> u128 {
    u32::try_from(exp)
        .ok()
        .and_then(|e| base.checked_pow(e))
        .unwrap_or(INF)
}
/// The `owl:real` line in four levels (Section 4.1): integers, decimals that
/// are not integers, rationals that are not decimals, and reals that are not
/// rationals. Level `i` holds the reals of level `i` in its intervals, so a
/// facet on `owl:real` cuts all four and `xsd:decimal` is the first two.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reals(pub [Line<Q>; 4]);

impl Reals {
    fn none() -> Self {
        Reals([Line::empty(), Line::empty(), Line::empty(), Line::empty()])
    }
    /// The first `levels` levels, each over `line`.
    fn levels(line: &Line<Q>, levels: usize) -> Self {
        let mut r = Reals::none();
        r.0[..levels].fill(line.clone());
        r
    }
    fn point(v: &Q) -> Self {
        let mut r = Reals::none();
        r.0[level_of(v) as usize] = Line::point(v.clone());
        r
    }
    fn zip(&self, o: &Self, f: impl Fn(&Line<Q>, &Line<Q>) -> Line<Q>) -> Self {
        Reals(std::array::from_fn(|i| f(&self.0[i], &o.0[i])))
    }
    fn complement(&self) -> Self {
        Reals(std::array::from_fn(|i| self.0[i].complement()))
    }
    fn contains(&self, v: &Q) -> bool {
        self.0[level_of(v) as usize].contains(v)
    }
    /// A stretch of more than one point holds infinitely many decimals,
    /// rationals and irrationals; a point is one value at its own level.
    fn count(&self) -> u128 {
        let mut n: u128 = 0;
        for (a, b) in &self.0[0].0 {
            let Some((f, l)) = int_span_q(a, b) else {
                return INF;
            };
            if l >= f {
                n = n.saturating_add((l - f + 1u32).to_u128().unwrap_or(INF));
            }
        }
        for (lvl, line) in self.0.iter().enumerate().skip(1) {
            for (a, b) in &line.0 {
                match (a, b) {
                    (Cut::Below(x), Cut::Above(y)) if x == y => {
                        if lvl < 3 && level_of(x) as usize == lvl {
                            n = n.saturating_add(1);
                        }
                    }
                    _ => return INF,
                }
            }
        }
        n
    }
    fn values(&self, k: usize, out: &mut Vec<Value>) {
        for (a, b) in &self.0[0].0 {
            if let Some((mut f, l)) = int_span_q(a, b) {
                while f <= l && out.len() < k {
                    out.push(Value::Real(Q::from_integer(f.clone())));
                    f += 1;
                }
            }
        }
        for (lvl, line) in self.0.iter().enumerate().take(3).skip(1) {
            for (a, b) in &line.0 {
                if let (Cut::Below(x), Cut::Above(y)) = (a, b)
                    && x == y
                    && level_of(x) as usize == lvl
                    && out.len() < k
                {
                    out.push(Value::Real(x.clone()));
                }
            }
        }
    }
}

/// The key of a double's bit pattern: `bits` for sign 0 and
/// `-(bits without the sign) - 1` for sign 1, so keys follow the order of
/// the values, `-0` sits just below `+0`, and keys count values exactly.
pub fn key64(bits: u64) -> i128 {
    if bits >> 63 == 0 {
        bits as i128
    } else {
        -((bits & !(1u64 << 63)) as i128) - 1
    }
}
pub fn bits64(key: i128) -> u64 {
    if key >= 0 {
        key as u64
    } else {
        ((-(key + 1)) as u64) | (1u64 << 63)
    }
}
pub fn key32(bits: u32) -> i128 {
    if bits >> 31 == 0 {
        bits as i128
    } else {
        -((bits & !(1u32 << 31)) as i128) - 1
    }
}
pub fn bits32(key: i128) -> u32 {
    if key >= 0 {
        key as u32
    } else {
        ((-(key + 1)) as u32) | (1u32 << 31)
    }
}

/// `xsd:double` or `xsd:float` (Section 4.2): key ranges between the keys of
/// `-INF` and `+INF`, and NaN.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keys {
    pub keys: Line<i128>,
    pub nan: bool,
}

impl Keys {
    fn none() -> Self {
        Keys {
            keys: Line::empty(),
            nan: false,
        }
    }
    fn all(wide: bool) -> Self {
        let (lo, hi) = if wide {
            (
                key64(f64::NEG_INFINITY.to_bits()),
                key64(f64::INFINITY.to_bits()),
            )
        } else {
            (
                key32(f32::NEG_INFINITY.to_bits()),
                key32(f32::INFINITY.to_bits()),
            )
        };
        Keys {
            keys: Line::span(Cut::Below(lo), Cut::Above(hi)),
            nan: true,
        }
    }
    fn zip(&self, o: &Self, and: bool) -> Self {
        if and {
            Keys {
                keys: self.keys.intersect(&o.keys),
                nan: self.nan && o.nan,
            }
        } else {
            Keys {
                keys: self.keys.union(&o.keys),
                nan: self.nan || o.nan,
            }
        }
    }
    fn complement(&self, wide: bool) -> Self {
        Keys {
            keys: self.keys.complement().intersect(&Keys::all(wide).keys),
            nan: !self.nan,
        }
    }
    fn count(&self) -> u128 {
        let mut n = self.nan as u128;
        for (a, b) in &self.keys.0 {
            let Some((f, l)) = int_span(a, b) else {
                return INF;
            };
            n = n.saturating_add((l - f + 1).max(0) as u128);
        }
        n
    }
    fn keys(&self, k: usize) -> Vec<i128> {
        let mut out = Vec::new();
        for (a, b) in &self.keys.0 {
            if let Some((mut f, l)) = int_span(a, b) {
                while f <= l && out.len() < k {
                    out.push(f);
                    f += 1;
                }
            }
        }
        out
    }
    /// The keys a bound facet with value `key` (of `v`) admits, under IEEE
    /// comparison, where `-0 = +0` (Section 4.2): `[0.0, 0.0]` holds both
    /// zeros and `> 0.0` starts at the least subnormal.
    fn bound(f: Facet, key: i128, zero: bool, wide: bool) -> Line<i128> {
        let all = Keys::all(wide).keys;
        let (neg_zero, pos_zero) = (-1, 0);
        let line = match f {
            Facet::MinInclusive => {
                Line::span(Cut::Below(if zero { neg_zero } else { key }), Cut::PosInf)
            }
            Facet::MinExclusive => {
                Line::span(Cut::Above(if zero { pos_zero } else { key }), Cut::PosInf)
            }
            Facet::MaxInclusive => {
                Line::span(Cut::NegInf, Cut::Above(if zero { pos_zero } else { key }))
            }
            Facet::MaxExclusive => {
                Line::span(Cut::NegInf, Cut::Below(if zero { neg_zero } else { key }))
            }
            _ => unreachable!("only bounds order floats"),
        };
        line.intersect(&all)
    }
}

/// What a set of words is built from: strings of XML `Char` (1,112,033
/// characters) or octets.
pub trait Word: Ord + Clone {
    const ALPHABET: u128;
    fn word_len(&self) -> i128;
    fn from_letters(letters: &[u128]) -> Self;
}

fn xml_char_at(i: u128) -> char {
    let ranges: [(u32, u32); 5] = [
        (0x9, 0xA),
        (0xD, 0xD),
        (0x20, 0xD7FF),
        (0xE000, 0xFFFD),
        (0x10000, 0x10FFFF),
    ];
    let mut i = i as u32;
    for (a, b) in ranges {
        if i <= b - a {
            return char::from_u32(a + i).expect("a scalar value");
        }
        i -= b - a + 1;
    }
    unreachable!("the index is below the alphabet's size")
}

impl Word for String {
    const ALPHABET: u128 = 1_112_033;
    fn word_len(&self) -> i128 {
        self.chars().count() as i128
    }
    fn from_letters(letters: &[u128]) -> Self {
        letters.iter().map(|&i| xml_char_at(i)).collect()
    }
}

impl Word for Vec<u8> {
    const ALPHABET: u128 = 256;
    fn word_len(&self) -> i128 {
        <[u8]>::len(self) as i128
    }
    fn from_letters(letters: &[u128]) -> Self {
        letters.iter().map(|&i| i as u8).collect()
    }
}

/// Words by length with finite exceptions: `w` is in the set when it is in
/// `plus`, or its length is in `lens` and it is not in `minus`. That is
/// exactly what `length`, `minLength`, `maxLength`, `oneOf` and their
/// complements build. Kept normal: `plus` has only lengths outside `lens`,
/// `minus` only lengths inside.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Words<E> {
    pub lens: Line<i128>,
    pub plus: BTreeSet<E>,
    pub minus: BTreeSet<E>,
}

impl<E: Word> Words<E> {
    fn naturals() -> Line<i128> {
        Line::span(Cut::Below(0), Cut::PosInf)
    }
    pub fn none() -> Self {
        Words {
            lens: Line::empty(),
            plus: BTreeSet::new(),
            minus: BTreeSet::new(),
        }
    }
    pub fn all() -> Self {
        Words {
            lens: Self::naturals(),
            plus: BTreeSet::new(),
            minus: BTreeSet::new(),
        }
    }
    pub fn one(w: E) -> Self {
        Words {
            lens: Line::empty(),
            plus: BTreeSet::from([w]),
            minus: BTreeSet::new(),
        }
    }
    pub fn by_length(lens: Line<i128>) -> Self {
        Words {
            lens: lens.intersect(&Self::naturals()),
            plus: BTreeSet::new(),
            minus: BTreeSet::new(),
        }
    }
    pub fn contains(&self, w: &E) -> bool {
        self.plus.contains(w) || (self.lens.contains(&w.word_len()) && !self.minus.contains(w))
    }
    pub fn complement(&self) -> Self {
        Words {
            lens: self.lens.complement().intersect(&Self::naturals()),
            plus: self.minus.clone(),
            minus: self.plus.clone(),
        }
    }
    pub fn zip(&self, o: &Self, and: bool) -> Self {
        let lens = if and {
            self.lens.intersect(&o.lens)
        } else {
            self.lens.union(&o.lens)
        };
        let mut out = Words {
            lens,
            plus: BTreeSet::new(),
            minus: BTreeSet::new(),
        };
        for w in self
            .plus
            .iter()
            .chain(&o.plus)
            .chain(&self.minus)
            .chain(&o.minus)
        {
            let c = if and {
                self.contains(w) && o.contains(w)
            } else {
                self.contains(w) || o.contains(w)
            };
            let by_len = out.lens.contains(&w.word_len());
            if c && !by_len {
                out.plus.insert(w.clone());
            }
            if !c && by_len {
                out.minus.insert(w.clone());
            }
        }
        out
    }
    pub fn count(&self) -> u128 {
        let mut n: u128 = 0;
        for (a, b) in &self.lens.0 {
            let Some((f, l)) = int_span(a, b) else {
                return INF;
            };
            for len in f.max(0)..=l {
                n = n.saturating_add(pow_sat(E::ALPHABET, len));
                if n == INF {
                    return INF;
                }
            }
        }
        (n - self.minus.len() as u128).saturating_add(self.plus.len() as u128)
    }
    /// The first `k` words, shortest first. Called on finite sets only.
    pub fn words(&self, k: usize) -> Vec<E> {
        let mut out = Vec::new();
        for (a, b) in &self.lens.0 {
            let Some((f, l)) = int_span(a, b) else {
                continue;
            };
            for len in f.max(0)..=l {
                let total = pow_sat(E::ALPHABET, len);
                let mut index: u128 = 0;
                while index < total && out.len() < k {
                    let mut letters = vec![0u128; len as usize];
                    let mut rest = index;
                    for slot in letters.iter_mut().rev() {
                        *slot = rest % E::ALPHABET;
                        rest /= E::ALPHABET;
                    }
                    let w = E::from_letters(&letters);
                    if !self.minus.contains(&w) {
                        out.push(w);
                    }
                    index += 1;
                }
            }
        }
        out.extend(self.plus.iter().take(k.saturating_sub(out.len())).cloned());
        out
    }
}

/// A set of strings: by length with finite exceptions while no pattern is
/// involved, as an automaton once one is, or `Unknown`, a set the automaton
/// allowance could not hold, of which nothing is claimed: it holds every
/// string for `contains`, counts as infinite, and makes the checker answer
/// `Unknown`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Text {
    Words(Words<String>),
    Auto(Box<Dfa>),
    Unknown,
}

impl Text {
    pub fn none() -> Self {
        Text::Words(Words::none())
    }
    pub fn all() -> Self {
        Text::Words(Words::all())
    }
    pub fn one(w: String) -> Self {
        Text::Words(Words::one(w))
    }
    pub fn by_length(lens: Line<i128>) -> Self {
        Text::Words(Words::by_length(lens))
    }
    pub fn auto(d: Dfa) -> Self {
        Text::Auto(Box::new(d))
    }
    pub fn is_unknown(&self) -> bool {
        matches!(self, Text::Unknown)
    }
    fn is_none(&self) -> bool {
        match self {
            Text::Words(w) => *w == Words::none(),
            Text::Auto(d) => d.is_empty(),
            Text::Unknown => false,
        }
    }
    fn is_all(&self) -> bool {
        match self {
            Text::Words(w) => *w == Words::all(),
            Text::Auto(d) => **d == Dfa::all(),
            Text::Unknown => false,
        }
    }
    /// The set as an automaton, `None` past the allowance.
    fn dfa(&self) -> Option<Dfa> {
        let w = match self {
            Text::Auto(d) => return Some((**d).clone()),
            Text::Unknown => return None,
            Text::Words(w) => w,
        };
        let mut d = Dfa::none();
        for (a, b) in &w.lens.0 {
            let first = match a {
                Cut::Below(v) => *v,
                Cut::Above(v) => v + 1,
                _ => 0,
            };
            let last = match b {
                Cut::Above(v) => Some(*v),
                Cut::Below(v) => Some(v - 1),
                _ => None,
            };
            let first = u64::try_from(first.max(0)).ok()?;
            let last = match last {
                Some(l) if l < first as i128 => continue,
                Some(l) => Some(u64::try_from(l).ok()?),
                None => None,
            };
            d = d.product(&Dfa::lengths(first, last, STATES)?, false, STATES)?;
        }
        for p in &w.plus {
            d = d.product(&Dfa::word(p), false, STATES)?;
        }
        for m in &w.minus {
            d = d.product(&Dfa::word(m).complement(), true, STATES)?;
        }
        Some(d)
    }
    pub fn contains(&self, w: &str) -> bool {
        match self {
            Text::Words(x) => x.contains(&w.to_string()),
            Text::Auto(d) => d.contains(w),
            Text::Unknown => true,
        }
    }
    pub fn complement(&self) -> Self {
        match self {
            Text::Words(w) => Text::Words(w.complement()),
            Text::Auto(d) => Text::auto(d.complement()),
            Text::Unknown => Text::Unknown,
        }
    }
    /// The intersection (`and`) or the union. Two sets by length stay so;
    /// otherwise both become automata, and the result is `Unknown` past the
    /// allowance, except where an empty or full side decides it.
    pub fn zip(&self, o: &Self, and: bool) -> Self {
        if let (Text::Words(a), Text::Words(b)) = (self, o) {
            return Text::Words(a.zip(b, and));
        }
        match (and, self.is_none(), self.is_all(), o.is_none(), o.is_all()) {
            (true, true, ..) | (true, _, _, true, _) => return Text::none(),
            (false, _, true, ..) | (false, _, _, _, true) => return Text::all(),
            (true, _, true, ..) | (false, true, ..) => return o.clone(),
            (true, _, _, _, true) | (false, _, _, true, _) => return self.clone(),
            _ => {}
        }
        match (self.dfa(), o.dfa()) {
            (Some(a), Some(b)) => a.product(&b, and, STATES).map_or(Text::Unknown, Text::auto),
            _ => Text::Unknown,
        }
    }
    pub fn count(&self) -> u128 {
        match self {
            Text::Words(w) => w.count(),
            Text::Auto(d) => d.count(),
            Text::Unknown => INF,
        }
    }
    /// The first `k` strings. Called on finite sets only.
    pub fn words(&self, k: usize) -> Vec<String> {
        match self {
            Text::Words(w) => w.words(k),
            Text::Auto(d) => d.words(k),
            Text::Unknown => Vec::new(),
        }
    }
}

/// A key of `Plain::tags`: one language tag, or a basic language range of
/// RFC 4647 (Section 2.1), which stands for the tag it spells and every tag
/// that starts with it and a hyphen. Both are in lower case.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TagKey {
    Tag(String),
    Range(String),
}

/// Whether basic filtering (RFC 4647, Section 3.3.1) matches `tag` to `range`.
fn in_range(tag: &str, range: &str) -> bool {
    tag == range || tag.strip_prefix(range).is_some_and(|t| t.starts_with('-'))
}

/// `rdf:PlainLiteral` (Section 4.3): strings with no tag, which are the
/// `xsd:string` values, and strings with a lower-case tag. The strings of a
/// tag are those of its own key in `tags`, else of the longest range there
/// that matches it, else `rest`. A tag counts toward no length.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plain {
    pub untagged: Text,
    pub tags: BTreeMap<TagKey, Text>,
    pub rest: Text,
}

impl Plain {
    fn none() -> Self {
        Plain {
            untagged: Text::none(),
            tags: BTreeMap::new(),
            rest: Text::none(),
        }
    }
    /// The strings of every tag `key` stands for. Each tag a range key
    /// stands for, among the keys of a zip, has the same strings in either
    /// operand: those of the longest range of that operand that the key's
    /// own range matches.
    fn get(&self, key: &TagKey) -> &Text {
        if let Some(t) = self.tags.get(key) {
            return t;
        }
        let (TagKey::Tag(name) | TagKey::Range(name)) = key;
        self.tags
            .iter()
            .filter_map(|(k, t)| match k {
                TagKey::Range(r) if in_range(name, r) => Some((r.len(), t)),
                _ => None,
            })
            .max_by_key(|(n, _)| *n)
            .map_or(&self.rest, |(_, t)| t)
    }
    fn map(&self, f: impl Fn(&Text) -> Text) -> Self {
        Plain {
            untagged: f(&self.untagged),
            tags: self.tags.iter().map(|(k, t)| (k.clone(), f(t))).collect(),
            rest: f(&self.rest),
        }
    }
    fn zip(&self, o: &Self, and: bool) -> Self {
        let mut tags = BTreeMap::new();
        for k in self.tags.keys().chain(o.tags.keys()) {
            tags.insert(k.clone(), self.get(k).zip(o.get(k), and));
        }
        Plain {
            untagged: self.untagged.zip(&o.untagged, and),
            tags,
            rest: self.rest.zip(&o.rest, and),
        }
    }
    /// Infinite when the strings of infinitely many tags are not empty: those
    /// of `rest` or of a range.
    fn count(&self) -> u128 {
        if self.rest.count() > 0 {
            return INF;
        }
        let mut n = self.untagged.count();
        for (k, t) in &self.tags {
            let c = t.count();
            if matches!(k, TagKey::Range(_)) && c > 0 {
                return INF;
            }
            n = n.saturating_add(c);
        }
        n
    }
    fn is_unknown(&self) -> bool {
        self.untagged.is_unknown()
            || self.rest.is_unknown()
            || self.tags.values().any(Text::is_unknown)
    }
}

/// `xsd:dateTime` (XML Schema 1.1 Part 2, Section 3.3.7). A value with a time
/// zone is an (instant, offset) pair, and there are 1,681 offsets from
/// -14:00 to +14:00 for each instant; `zoned`, `plus` and `minus` hold them
/// the way `Words` holds words, keyed by instant. A value without a time
/// zone is a local time on a line of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Times {
    pub zoned: Line<Q>,
    pub plus: BTreeSet<(Q, i16)>,
    pub minus: BTreeSet<(Q, i16)>,
    pub local: Line<Q>,
}

pub const OFFSETS: u128 = 1_681;

impl Times {
    fn none() -> Self {
        Times {
            zoned: Line::empty(),
            plus: BTreeSet::new(),
            minus: BTreeSet::new(),
            local: Line::empty(),
        }
    }
    fn contains_zoned(&self, p: &(Q, i16)) -> bool {
        self.plus.contains(p) || (self.zoned.contains(&p.0) && !self.minus.contains(p))
    }
    fn complement(&self) -> Self {
        Times {
            zoned: self.zoned.complement(),
            plus: self.minus.clone(),
            minus: self.plus.clone(),
            local: self.local.complement(),
        }
    }
    fn zip(&self, o: &Self, and: bool) -> Self {
        let (zoned, local) = if and {
            (
                self.zoned.intersect(&o.zoned),
                self.local.intersect(&o.local),
            )
        } else {
            (self.zoned.union(&o.zoned), self.local.union(&o.local))
        };
        let mut out = Times {
            zoned,
            plus: BTreeSet::new(),
            minus: BTreeSet::new(),
            local,
        };
        for p in self
            .plus
            .iter()
            .chain(&o.plus)
            .chain(&self.minus)
            .chain(&o.minus)
        {
            let c = if and {
                self.contains_zoned(p) && o.contains_zoned(p)
            } else {
                self.contains_zoned(p) || o.contains_zoned(p)
            };
            let by_line = out.zoned.contains(&p.0);
            if c && !by_line {
                out.plus.insert(p.clone());
            }
            if !c && by_line {
                out.minus.insert(p.clone());
            }
        }
        out
    }
    fn count(&self) -> u128 {
        let mut n: u128 = 0;
        for (line, per) in [(&self.zoned, OFFSETS), (&self.local, 1)] {
            for (a, b) in &line.0 {
                match (a, b) {
                    (Cut::Below(x), Cut::Above(y)) if x == y => n = n.saturating_add(per),
                    _ => return INF,
                }
            }
        }
        (n - self.minus.len() as u128).saturating_add(self.plus.len() as u128)
    }
    fn values(&self, k: usize, out: &mut Vec<Value>) {
        for (a, _) in &self.zoned.0 {
            if let Cut::Below(t) = a {
                for o in -840i16..=840 {
                    if out.len() < k && !self.minus.contains(&(t.clone(), o)) {
                        out.push(Value::DateTime {
                            instant: t.clone(),
                            tz: Some(o),
                        });
                    }
                }
            }
        }
        for (t, o) in &self.plus {
            if out.len() < k {
                out.push(Value::DateTime {
                    instant: t.clone(),
                    tz: Some(*o),
                });
            }
        }
        for (a, _) in &self.local.0 {
            if let Cut::Below(t) = a
                && out.len() < k
            {
                out.push(Value::DateTime {
                    instant: t.clone(),
                    tz: None,
                });
            }
        }
    }
    /// A bound facet. Against a value of the other kind a comparison holds
    /// only when it holds for every offset (XML Schema 1.1 Part 2, Section
    /// 3.3.7.3), so a zoned bound is fourteen hours further out and strict
    /// for local times, and a local bound the same for zoned ones.
    fn bound(f: Facet, instant: &Q, zoned_bound: bool) -> Self {
        let fourteen = Q::from_integer(BigInt::from(14 * 3_600));
        let own = match f {
            Facet::MinInclusive => Line::span(Cut::Below(instant.clone()), Cut::PosInf),
            Facet::MinExclusive => Line::span(Cut::Above(instant.clone()), Cut::PosInf),
            Facet::MaxInclusive => Line::span(Cut::NegInf, Cut::Above(instant.clone())),
            Facet::MaxExclusive => Line::span(Cut::NegInf, Cut::Below(instant.clone())),
            _ => unreachable!("only bounds order date-times"),
        };
        let other = match f {
            Facet::MinInclusive | Facet::MinExclusive => {
                Line::span(Cut::Above(instant + &fourteen), Cut::PosInf)
            }
            _ => Line::span(Cut::NegInf, Cut::Below(instant - &fourteen)),
        };
        let (zoned, local) = if zoned_bound {
            (own, other)
        } else {
            (other, own)
        };
        Times {
            zoned,
            plus: BTreeSet::new(),
            minus: BTreeSet::new(),
            local,
        }
    }
}
/// A set of data values: one part per primitive value space of the map,
/// which are pairwise disjoint (Section 4), and `other` for the values of
/// `rdfs:Literal` outside every one of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValueSet {
    pub real: Reals,
    pub float: Keys,
    pub double: Keys,
    pub plain: Plain,
    pub uri: Text,
    pub hex: Words<Vec<u8>>,
    pub b64: Words<Vec<u8>>,
    /// Bit 0 for `false`, bit 1 for `true`.
    pub boolean: u8,
    pub time: Times,
    pub xml: bool,
    pub other: bool,
}

impl ValueSet {
    pub fn empty() -> Self {
        ValueSet {
            real: Reals::none(),
            float: Keys::none(),
            double: Keys::none(),
            plain: Plain::none(),
            uri: Text::none(),
            hex: Words::none(),
            b64: Words::none(),
            boolean: 0,
            time: Times::none(),
            xml: false,
            other: false,
        }
    }

    /// `rdfs:Literal`: every data value.
    pub fn literal() -> Self {
        ValueSet::empty().complement()
    }

    pub fn of_type(d: Dt) -> Self {
        use Dt::*;
        let mut s = ValueSet::empty();
        match d {
            Literal => return ValueSet::literal(),
            Real => s.real = Reals::levels(&Line::full(), 4),
            Rational => s.real = Reals::levels(&Line::full(), 3),
            Decimal => s.real = Reals::levels(&Line::full(), 2),
            Double => s.double = Keys::all(true),
            Float => s.float = Keys::all(false),
            String => s.plain.untagged = Text::all(),
            NormalizedString | Token | Language | Name | NCName | NMToken => {
                s.plain.untagged = pattern_type(d).spec.clone()
            }
            PlainLiteral => {
                s.plain.untagged = Text::all();
                s.plain.rest = Text::all();
            }
            Boolean => s.boolean = 0b11,
            HexBinary => s.hex = Words::all(),
            Base64Binary => s.b64 = Words::all(),
            AnyUri => s.uri = Text::all(),
            DateTime => {
                s.time = Times {
                    zoned: Line::full(),
                    local: Line::full(),
                    ..Times::none()
                }
            }
            DateTimeStamp => {
                s.time = Times {
                    zoned: Line::full(),
                    ..Times::none()
                }
            }
            XmlLiteral => s.xml = true,
            _ => {
                let (lo, hi) = d.integer_bounds().expect("an integer type");
                let lo = lo.map_or(Cut::NegInf, |n| Cut::Below(Q::from_integer(n)));
                let hi = hi.map_or(Cut::PosInf, |n| Cut::Above(Q::from_integer(n)));
                s.real = Reals::levels(&Line::span(lo, hi), 1);
            }
        }
        s
    }

    pub fn of_value(v: &Value) -> Self {
        let mut s = ValueSet::empty();
        match v {
            Value::Real(q) => s.real = Reals::point(q),
            // NaN is one value of each type, outside every range of keys
            // (Section 4.3).
            Value::Float(b) if f32::from_bits(*b).is_nan() => s.float.nan = true,
            Value::Float(b) => s.float.keys = Line::point(key32(*b)),
            Value::Double(b) if f64::from_bits(*b).is_nan() => s.double.nan = true,
            Value::Double(b) => s.double.keys = Line::point(key64(*b)),
            Value::Str(t) => s.plain.untagged = Text::one(t.clone()),
            Value::Lang(t, tag) => {
                s.plain
                    .tags
                    .insert(TagKey::Tag(tag.clone()), Text::one(t.clone()));
            }
            Value::Bool(b) => s.boolean = if *b { 0b10 } else { 0b01 },
            Value::Hex(o) => s.hex = Words::one(o.clone()),
            Value::Base64(o) => s.b64 = Words::one(o.clone()),
            Value::Uri(u) => s.uri = Text::one(u.clone()),
            Value::DateTime {
                instant,
                tz: Some(o),
            } => {
                s.time.plus.insert((instant.clone(), *o));
            }
            Value::DateTime { instant, tz: None } => s.time.local = Line::point(instant.clone()),
            // An XML literal's identity is its canonical form, which the
            // parser never claims to know: it reads every constant of
            // `rdf:XMLLiteral` by `up` and `lo` (Task 3).
            Value::Xml(_) => s.xml = true,
        }
        s
    }

    fn zip(&self, o: &Self, and: bool) -> Self {
        let b = |x: bool, y: bool| if and { x && y } else { x || y };
        ValueSet {
            real: self.real.zip(
                &o.real,
                |x, y| if and { x.intersect(y) } else { x.union(y) },
            ),
            float: self.float.zip(&o.float, and),
            double: self.double.zip(&o.double, and),
            plain: self.plain.zip(&o.plain, and),
            uri: self.uri.zip(&o.uri, and),
            hex: self.hex.zip(&o.hex, and),
            b64: self.b64.zip(&o.b64, and),
            boolean: if and {
                self.boolean & o.boolean
            } else {
                self.boolean | o.boolean
            },
            time: self.time.zip(&o.time, and),
            xml: b(self.xml, o.xml),
            other: b(self.other, o.other),
        }
    }

    pub fn intersect(&self, o: &Self) -> Self {
        self.zip(o, true)
    }

    pub fn union(&self, o: &Self) -> Self {
        self.zip(o, false)
    }

    /// The complement within `rdfs:Literal`.
    pub fn complement(&self) -> Self {
        ValueSet {
            real: self.real.complement(),
            float: self.float.complement(false),
            double: self.double.complement(true),
            plain: self.plain.map(|w| w.complement()),
            uri: self.uri.complement(),
            hex: self.hex.complement(),
            b64: self.b64.complement(),
            boolean: !self.boolean & 0b11,
            time: self.time.complement(),
            xml: !self.xml,
            other: !self.other,
        }
    }

    pub fn contains(&self, v: &Value) -> bool {
        match v {
            Value::Real(q) => self.real.contains(q),
            Value::Float(b) => {
                if f32::from_bits(*b).is_nan() {
                    self.float.nan
                } else {
                    self.float.keys.contains(&key32(*b))
                }
            }
            Value::Double(b) => {
                if f64::from_bits(*b).is_nan() {
                    self.double.nan
                } else {
                    self.double.keys.contains(&key64(*b))
                }
            }
            Value::Str(t) => self.plain.untagged.contains(t),
            Value::Lang(t, tag) => self.plain.get(&TagKey::Tag(tag.clone())).contains(t),
            Value::Bool(b) => self.boolean & (if *b { 0b10 } else { 0b01 }) != 0,
            Value::Hex(o) => self.hex.contains(o),
            Value::Base64(o) => self.b64.contains(o),
            Value::Uri(u) => self.uri.contains(u),
            Value::DateTime {
                instant,
                tz: Some(o),
            } => self.time.contains_zoned(&(instant.clone(), *o)),
            Value::DateTime { instant, tz: None } => self.time.local.contains(instant),
            Value::Xml(_) => self.xml,
        }
    }

    /// Whether a string part is a set the automaton allowance could not
    /// hold, so no answer may rest on this set.
    pub fn is_unknown(&self) -> bool {
        self.plain.is_unknown() || self.uri.is_unknown()
    }

    /// How many values, saturating at `INF`.
    pub fn count(&self) -> u128 {
        if self.other || self.xml {
            return INF;
        }
        [
            self.real.count(),
            self.float.count(),
            self.double.count(),
            self.plain.count(),
            self.uri.count(),
            self.hex.count(),
            self.b64.count(),
            self.boolean.count_ones() as u128,
            self.time.count(),
        ]
        .into_iter()
        .fold(0u128, |n, c| n.saturating_add(c))
    }

    /// The first `k` values of a finite set, in a fixed order.
    pub fn values(&self, k: usize) -> Vec<Value> {
        let mut out = Vec::new();
        self.real.values(k, &mut out);
        let floats = self
            .float
            .keys(k)
            .into_iter()
            .map(|key| Value::Float(bits32(key)));
        let doubles = self
            .double
            .keys(k)
            .into_iter()
            .map(|key| Value::Double(bits64(key)));
        out.extend(floats.chain(doubles));
        if self.float.nan {
            out.push(Value::Float(0x7fc0_0000));
        }
        if self.double.nan {
            out.push(Value::Double(0x7ff8_0000_0000_0000));
        }
        out.extend(self.plain.untagged.words(k).into_iter().map(Value::Str));
        for (key, w) in &self.plain.tags {
            if let TagKey::Tag(tag) = key {
                out.extend(w.words(k).into_iter().map(|t| Value::Lang(t, tag.clone())));
            }
        }
        out.extend(self.uri.words(k).into_iter().map(Value::Uri));
        out.extend(self.hex.words(k).into_iter().map(Value::Hex));
        out.extend(self.b64.words(k).into_iter().map(Value::Base64));
        for (bit, b) in [(0b01u8, false), (0b10, true)] {
            if self.boolean & bit != 0 {
                out.push(Value::Bool(b));
            }
        }
        self.time.values(k, &mut out);
        out.truncate(k);
        out
    }
}

/// A string datatype XML Schema defines by a pattern (Part 2, Sections 3.4.2
/// to 3.4.7), read three ways. `spec` is the specification's: `xsd:language`
/// by its pattern, `xsd:Name`, `xsd:NCName` and `xsd:NMTOKEN` by the
/// productions of XML 1.0 (fifth edition), and `xsd:normalizedString` and
/// `xsd:token` by their whitespace rules. HermiT reads each through brics
/// (`Datatypes.get`): the three name types with the name characters of XML
/// 1.0 (fourth edition), a subset of the fifth edition's that agrees with it
/// on ASCII; `xsd:Name`, `xsd:NMTOKEN` and `xsd:language` with spaces, tabs
/// and line ends allowed at both ends; no type with a character outside the
/// Basic Multilingual Plane; and a tab is accepted in an
/// `xsd:normalizedString` or `xsd:token` value. `up` holds both readings and
/// `lo` lies inside both.
pub struct PatternType {
    pub spec: Text,
    pub up: Text,
    pub lo: Text,
}

/// The three readings of `d`, one of the six types `Dt::by_pattern` names.
pub fn pattern_type(d: Dt) -> &'static PatternType {
    static TYPES: OnceLock<BTreeMap<Dt, PatternType>> = OnceLock::new();
    let types = TYPES.get_or_init(|| {
        let auto = |p: &str| {
            Dfa::from_re(&spec_pattern(p).expect("a pattern of XML Schema"), STATES)
                .expect("a small automaton")
        };
        let only = |c: CharSet| {
            Dfa::from_re(&Re::Repeat(Box::new(Re::Leaf(c)), 0, None), STATES)
                .expect("a small automaton")
        };
        let both = |a: &Dfa, b: &Dfa| a.product(b, true, STATES).expect("a small automaton");
        let bmp = only(CharSet::range(0, 0xFFFF));
        let ascii = only(CharSet::range(0x20, 0x7E));
        let pad = |p: &str| auto(&format!("[ \\t\\n\\r]*({p})[ \\t\\n\\r]*"));
        let language = "[a-zA-Z]{1,8}(-[a-zA-Z0-9]{1,8})*";
        let mut out = BTreeMap::new();
        for (d, p) in [
            (Dt::NormalizedString, "[^\\t\\n\\r]*"),
            (Dt::Token, "([^\\s]+( [^\\s]+)*)?"),
        ] {
            let spec = auto(p);
            out.insert(d, (Dfa::all(), both(&spec, &bmp), spec));
        }
        out.insert(
            Dt::Language,
            (pad(language), auto(language), auto(language)),
        );
        for (d, p, padded) in [
            (Dt::Name, "\\i\\c*", true),
            (Dt::NCName, "[\\i-[:]][\\c-[:]]*", false),
            (Dt::NMToken, "\\c+", true),
        ] {
            let spec = auto(p);
            let up = if padded { pad(p) } else { spec.clone() };
            out.insert(d, (up, both(&spec, &ascii), spec));
        }
        out.into_iter()
            .map(|(d, (up, lo, spec))| {
                (
                    d,
                    PatternType {
                        spec: Text::auto(spec),
                        up: Text::auto(up),
                        lo: Text::auto(lo),
                    },
                )
            })
            .collect()
    });
    &types[&d]
}

/// A constraining facet of Section 4.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Facet {
    MinInclusive,
    MaxInclusive,
    MinExclusive,
    MaxExclusive,
    Length,
    MinLength,
    MaxLength,
    Pattern,
    LangRange,
}

impl Facet {
    pub fn from_iri(iri: &str) -> Option<Facet> {
        let iri = iri.trim_start_matches('<').trim_end_matches('>');
        Some(match iri.strip_prefix(XSD).unwrap_or(iri) {
            "minInclusive" => Facet::MinInclusive,
            "maxInclusive" => Facet::MaxInclusive,
            "minExclusive" => Facet::MinExclusive,
            "maxExclusive" => Facet::MaxExclusive,
            "length" => Facet::Length,
            "minLength" => Facet::MinLength,
            "maxLength" => Facet::MaxLength,
            "pattern" => Facet::Pattern,
            _ if iri == format!("{RDF}langRange") => Facet::LangRange,
            _ => return None,
        })
    }
}

/// A datatype restriction as read: exact, read two ways with the reason
/// the parser reports, or not read at all.
// clippy::large_enum_variant: a restriction is read once per data range in
// the parser and taken apart at once, never kept in a collection, so a box
// would buy nothing.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Restricted {
    Exact(ValueSet),
    Approx {
        up: ValueSet,
        lo: ValueSet,
        note: &'static str,
    },
    Unknown(&'static str),
}

/// `DatatypeRestriction(dt f1 v1 .. fn vn)` (Section 7.5): the values of `dt`
/// that satisfy every facet. A facet whose value lies outside its facet
/// space, or that `dt` does not take, leaves the range unread. A pattern is
/// read by `pattern`, a language range by `lang_range`, and the six types
/// defined by a pattern by `pattern_type`'s `up` and `lo`.
pub fn restrict(dt: Dt, facets: &[(Facet, Value)]) -> Restricted {
    let base = ValueSet::of_type(dt);
    let (mut up, mut lo) = (base.clone(), base.clone());
    let mut note: Option<&'static str> = None;
    if dt.by_pattern() {
        let t = pattern_type(dt);
        up.plain.untagged = t.up.clone();
        lo.plain.untagged = t.lo.clone();
        note = Some("string datatype defined by a pattern");
    }
    let outside = Restricted::Unknown("facet value outside the facet space");
    let numeric =
        dt.integer_bounds().is_some() || matches!(dt, Dt::Real | Dt::Rational | Dt::Decimal);
    let words = dt == Dt::String
        || dt.by_pattern()
        || matches!(
            dt,
            Dt::PlainLiteral | Dt::AnyUri | Dt::HexBinary | Dt::Base64Binary
        );
    for (f, v) in facets {
        let cut: ValueSet = match (f, v) {
            (
                Facet::MinInclusive
                | Facet::MaxInclusive
                | Facet::MinExclusive
                | Facet::MaxExclusive,
                _,
            ) => {
                let mut s = ValueSet::empty();
                match v {
                    Value::Real(q) if numeric => {
                        let line = match f {
                            Facet::MinInclusive => Line::span(Cut::Below(q.clone()), Cut::PosInf),
                            Facet::MinExclusive => Line::span(Cut::Above(q.clone()), Cut::PosInf),
                            Facet::MaxInclusive => Line::span(Cut::NegInf, Cut::Above(q.clone())),
                            _ => Line::span(Cut::NegInf, Cut::Below(q.clone())),
                        };
                        s.real = Reals::levels(&line, 4);
                    }
                    Value::Double(b) if dt == Dt::Double => {
                        if f64::from_bits(*b).is_nan() {
                            lo = ValueSet::empty();
                            note = Some("facet value NaN");
                            continue;
                        }
                        s.double.keys = Keys::bound(*f, key64(*b), f64::from_bits(*b) == 0.0, true);
                    }
                    Value::Float(b) if dt == Dt::Float => {
                        if f32::from_bits(*b).is_nan() {
                            lo = ValueSet::empty();
                            note = Some("facet value NaN");
                            continue;
                        }
                        s.float.keys = Keys::bound(*f, key32(*b), f32::from_bits(*b) == 0.0, false);
                    }
                    Value::DateTime { instant, tz }
                        if matches!(dt, Dt::DateTime | Dt::DateTimeStamp) =>
                    {
                        s.time = Times::bound(*f, instant, tz.is_some());
                    }
                    _ => return outside,
                }
                s
            }
            (Facet::Length | Facet::MinLength | Facet::MaxLength, Value::Real(n))
                if words && n.is_integer() && !n.is_negative() =>
            {
                let Some(n) = n.to_integer().to_i128() else {
                    return outside;
                };
                let lens = match f {
                    Facet::Length => Line::point(n),
                    Facet::MinLength => Line::span(Cut::Below(n), Cut::PosInf),
                    _ => Line::span(Cut::NegInf, Cut::Above(n)),
                };
                let mut s = ValueSet::empty();
                let w = Text::by_length(lens.clone());
                s.plain = Plain {
                    untagged: w.clone(),
                    tags: BTreeMap::new(),
                    rest: w.clone(),
                };
                s.uri = w;
                s.hex = Words::by_length(lens.clone());
                s.b64 = Words::by_length(lens);
                s
            }
            (Facet::Pattern, Value::Str(p))
                if words && !matches!(dt, Dt::HexBinary | Dt::Base64Binary) =>
            {
                let Some((u, l, n)) = pattern(p) else {
                    return outside;
                };
                up = up.intersect(&u);
                lo = lo.intersect(&l);
                note = n.or(note);
                continue;
            }
            (Facet::LangRange, Value::Str(r)) if dt == Dt::PlainLiteral => {
                let Some((u, l, n)) = lang_range(r) else {
                    return outside;
                };
                up = up.intersect(&u);
                lo = lo.intersect(&l);
                note = n.or(note);
                continue;
            }
            _ => return outside,
        };
        up = up.intersect(&cut);
        lo = lo.intersect(&cut);
    }
    match note {
        None => Restricted::Exact(up),
        Some(note) => Restricted::Approx { up, lo, note },
    }
}

/// The strings with a character outside the Basic Multilingual Plane.
fn outside_the_plane() -> Dfa {
    static D: OnceLock<Dfa> = OnceLock::new();
    D.get_or_init(|| {
        let any = || Re::Repeat(Box::new(Re::Leaf(CharSet::all())), 0, None);
        let re = Re::Cat(vec![
            any(),
            Re::Leaf(CharSet::range(0x10000, 0x10FFFF)),
            any(),
        ]);
        Dfa::from_re(&re, STATES).expect("a small automaton")
    })
    .clone()
}

/// The values whose string an `xsd:pattern` matches (Appendix G): strings,
/// tagged or not, and URIs. `None` for a pattern that is no XML Schema
/// regular expression. Read exactly where HermiT reads it as the
/// specification does, by `read_pattern`'s `up` and `lo` where they differ
/// in an atom, and as no constraint in `up` and nothing in `lo` where they
/// differ more or the automaton allowance runs out.
fn pattern(p: &str) -> Option<(ValueSet, ValueSet, Option<&'static str>)> {
    let strings = |t: Text| {
        let mut s = ValueSet::empty();
        s.plain = Plain {
            untagged: t.clone(),
            tags: BTreeMap::new(),
            rest: t.clone(),
        };
        s.uri = t;
        s
    };
    let dfa = |re: &Re<CharSet>| Dfa::from_re(re, STATES).map(Text::auto);
    let dropped = |n| Some((strings(Text::all()), ValueSet::empty(), Some(n)));
    match read_pattern(p).ok()? {
        Reading::Same(re) => match dfa(&re) {
            Some(t) => Some((strings(t.clone()), strings(t), None)),
            None => dropped("xsd:pattern beyond the automaton allowance"),
        },
        Reading::Atoms { up, lo, astral } => {
            // HermiT matches a character outside the Basic Multilingual Plane
            // as two units, so `up` then holds every string with one.
            let up = Dfa::from_re(&up, STATES).and_then(|u| {
                if astral {
                    u.product(&outside_the_plane(), false, STATES)
                } else {
                    Some(u)
                }
            });
            match (up, dfa(&lo)) {
                (Some(u), Some(l)) => Some((
                    strings(Text::auto(u)),
                    strings(l),
                    Some("xsd:pattern construct read differently by HermiT"),
                )),
                _ => dropped("xsd:pattern beyond the automaton allowance"),
            }
        }
        Reading::Other => dropped("xsd:pattern construct read differently by HermiT"),
    }
}

/// The tagged strings whose tag `rdf:langRange r` matches (the
/// rdf:PlainLiteral specification, Section 4). `None` for a value that is no
/// extended language range (RFC 4647, Section 2.2). The specification names
/// extended filtering (RFC 4647, Section 3.3.2), its example follows basic
/// filtering (Section 3.3.1), and HermiT implements basic filtering; the two
/// agree on a range of one sub-tag and on `*`. A longer range is read with
/// the tags of its first sub-tag in `up` and by basic filtering in `lo`
/// (nothing when it has a `*`), which both filterings lie between.
fn lang_range(r: &str) -> Option<(ValueSet, ValueSet, Option<&'static str>)> {
    let r = r.to_ascii_lowercase();
    let subtags: Vec<&str> = r.split('-').collect();
    let well_formed = |i: usize, s: &str| {
        s == "*"
            || (!s.is_empty()
                && s.len() <= 8
                && s.chars().all(|c| {
                    if i == 0 {
                        c.is_ascii_alphabetic()
                    } else {
                        c.is_ascii_alphanumeric()
                    }
                }))
    };
    if !subtags.iter().enumerate().all(|(i, s)| well_formed(i, s)) {
        return None;
    }
    // Every tagged string, or those whose tag the range `key` matches.
    let tagged = |key: Option<&str>| {
        let mut s = ValueSet::empty();
        match key {
            None => s.plain.rest = Text::all(),
            Some(k) => {
                s.plain
                    .tags
                    .insert(TagKey::Range(k.to_string()), Text::all());
            }
        }
        s
    };
    if subtags.len() == 1 {
        let s = tagged((r != "*").then_some(r.as_str()));
        return Some((s.clone(), s, None));
    }
    let up = tagged((subtags[0] != "*").then_some(subtags[0]));
    let lo = if subtags.contains(&"*") {
        ValueSet::empty()
    } else {
        tagged(Some(r.as_str()))
    };
    Some((up, lo, Some("rdf:langRange with more than one sub-tag")))
}

/// A data range read two ways (design, "Data ranges"): `up` holds every
/// value the range may hold and `lo` every value it surely holds, so
/// `lo ⊆ exact ⊆ up`. A leaf the parser read exactly has `up == lo`.
// clippy::large_enum_variant: the leaves are the large variant and most
// ranges are one leaf, so boxing them would add an indirection to nearly
// every range for no saving.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DataRange {
    Sets { up: ValueSet, lo: ValueSet },
    Not(Box<DataRange>),
    And(Vec<DataRange>),
    Or(Vec<DataRange>),
}

impl DataRange {
    pub fn exact(s: ValueSet) -> Self {
        DataRange::Sets {
            up: s.clone(),
            lo: s,
        }
    }

    /// A set this reading does not know: anything may be in it and nothing
    /// surely is.
    pub fn unknown() -> Self {
        DataRange::Sets {
            up: ValueSet::literal(),
            lo: ValueSet::empty(),
        }
    }

    /// `(up, lo)`. The complement swaps them, so the two stay one each side
    /// of the exact set.
    pub fn read(&self) -> (ValueSet, ValueSet) {
        match self {
            DataRange::Sets { up, lo } => (up.clone(), lo.clone()),
            DataRange::Not(d) => {
                let (u, l) = d.read();
                (l.complement(), u.complement())
            }
            DataRange::And(ds) => ds.iter().map(|d| d.read()).fold(
                (ValueSet::literal(), ValueSet::literal()),
                |(u, l), (du, dl)| (u.intersect(&du), l.intersect(&dl)),
            ),
            DataRange::Or(ds) => ds.iter().map(|d| d.read()).fold(
                (ValueSet::empty(), ValueSet::empty()),
                |(u, l), (du, dl)| (u.union(&du), l.union(&dl)),
            ),
        }
    }
}
/// The datatype checker's answer. `Unknown` is a search that ran out of its
/// allowance, never a clash and never a model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Sat,
    Unsat,
    Unknown,
}

/// Whether one value can be chosen from each set, different wherever a pair
/// in `unequal` says so (Motik and Horrocks, ISWC 2008, Section 4).
///
/// A node with more values than it has unequal neighbours left can always
/// take a value last, so it leaves the question, until nothing changes;
/// that keeps every infinite set out of the search. What is left has small
/// finite sets. A clique is a bipartite matching of nodes to values; any
/// other graph is a backtracking search with forward checking, under
/// `allowance` steps.
pub fn satisfiable(sets: &[ValueSet], unequal: &[(usize, usize)], allowance: u64) -> Answer {
    if sets.iter().any(ValueSet::is_unknown) {
        return Answer::Unknown;
    }
    let n = sets.len();
    let counts: Vec<u128> = sets.iter().map(|s| s.count()).collect();
    if counts.contains(&0) {
        return Answer::Unsat;
    }
    let mut adj: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); n];
    for &(i, j) in unequal {
        if i == j {
            return Answer::Unsat;
        }
        adj[i].insert(j);
        adj[j].insert(i);
    }
    let mut alive = vec![true; n];
    loop {
        let mut changed = false;
        for i in 0..n {
            let degree = adj[i].iter().filter(|&&j| alive[j]).count() as u128;
            if alive[i] && counts[i] > degree {
                alive[i] = false;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let left: Vec<usize> = (0..n).filter(|&i| alive[i]).collect();
    if left.is_empty() {
        return Answer::Sat;
    }
    let domains: Vec<Vec<Value>> = left
        .iter()
        .map(|&i| sets[i].values(counts[i] as usize))
        .collect();
    let pos: BTreeMap<usize, usize> = left.iter().enumerate().map(|(k, &i)| (i, k)).collect();
    let nbrs: Vec<Vec<usize>> = left
        .iter()
        .map(|&i| adj[i].iter().filter_map(|j| pos.get(j).copied()).collect())
        .collect();
    let clique = nbrs.iter().all(|ns| ns.len() == left.len() - 1);
    if clique {
        return if matching(&domains) {
            Answer::Sat
        } else {
            Answer::Unsat
        };
    }
    let mut steps = 0u64;
    let mut chosen: Vec<Option<Value>> = vec![None; left.len()];
    match search(&domains, &nbrs, &mut chosen, &mut steps, allowance) {
        Some(true) => Answer::Sat,
        Some(false) => Answer::Unsat,
        None => Answer::Unknown,
    }
}

/// Kuhn's augmenting paths: every node gets a value of its own.
fn matching(domains: &[Vec<Value>]) -> bool {
    let mut owner: BTreeMap<&Value, usize> = BTreeMap::new();
    fn augment<'a>(
        i: usize,
        domains: &'a [Vec<Value>],
        seen: &mut BTreeSet<&'a Value>,
        owner: &mut BTreeMap<&'a Value, usize>,
    ) -> bool {
        for v in &domains[i] {
            if seen.insert(v) {
                let free = match owner.get(v).copied() {
                    None => true,
                    Some(j) => augment(j, domains, seen, owner),
                };
                if free {
                    owner.insert(v, i);
                    return true;
                }
            }
        }
        false
    }
    (0..domains.len()).all(|i| augment(i, domains, &mut BTreeSet::new(), &mut owner))
}

/// `Some(true)` with a choice for every node, `Some(false)` when none
/// exists, `None` when the allowance ran out.
fn search(
    domains: &[Vec<Value>],
    nbrs: &[Vec<usize>],
    chosen: &mut Vec<Option<Value>>,
    steps: &mut u64,
    allowance: u64,
) -> Option<bool> {
    *steps += 1;
    if *steps > allowance {
        return None;
    }
    // The unchosen node with the fewest values its chosen neighbours leave.
    let free = |i: usize, chosen: &Vec<Option<Value>>| -> Vec<Value> {
        domains[i]
            .iter()
            .filter(|v| nbrs[i].iter().all(|&j| chosen[j].as_ref() != Some(*v)))
            .cloned()
            .collect()
    };
    let next = (0..domains.len())
        .filter(|&i| chosen[i].is_none())
        .min_by_key(|&i| free(i, chosen).len());
    let Some(i) = next else { return Some(true) };
    for v in free(i, chosen) {
        chosen[i] = Some(v);
        // Forward checking: no unchosen neighbour may be left with nothing.
        let dead = nbrs[i]
            .iter()
            .any(|&j| chosen[j].is_none() && free(j, chosen).is_empty());
        if !dead {
            match search(domains, nbrs, chosen, steps, allowance) {
                Some(true) => return Some(true),
                None => return None,
                Some(false) => {}
            }
        }
        chosen[i] = None;
    }
    Some(false)
}
#[cfg(test)]
mod literal_tests {
    use super::*;

    fn read(lex: &str, dt: &str) -> Read {
        read_literal(lex, Some(&format!("{XSD}{dt}")), None)
    }

    fn value(lex: &str, dt: &str) -> Value {
        match read(lex, dt) {
            Read::Value(_, v) => v,
            other => panic!("{lex}^^xsd:{dt} read as {other:?}"),
        }
    }

    fn int(n: i64) -> Value {
        Value::Real(Q::from_integer(n.into()))
    }

    #[test]
    fn spellings_of_one_integer_are_one_value() {
        assert_eq!(value("01", "integer"), int(1));
        assert_eq!(value("+1", "integer"), int(1));
        assert_eq!(value("1.0", "decimal"), int(1));
        assert_eq!(value("1", "int"), int(1));
        assert_eq!(value("1", "unsignedByte"), int(1));
    }

    #[test]
    fn a_value_outside_an_integer_subtype_is_ill_typed() {
        assert_eq!(read("300", "byte"), Read::IllTyped);
        assert_eq!(read("-129", "byte"), Read::IllTyped);
        assert_eq!(value("127", "byte"), int(127));
        assert_eq!(read("0", "positiveInteger"), Read::IllTyped);
        assert_eq!(read("abc", "integer"), Read::IllTyped);
        assert_eq!(read("1.5", "integer"), Read::IllTyped);
    }

    #[test]
    fn rationals_are_read_exactly() {
        let half = Value::Real(Q::new(1.into(), 2.into()));
        assert_eq!(
            read_literal("2/4", Some(&format!("{OWL}rational")), None),
            Read::Value(Dt::Rational, half.clone())
        );
        assert_eq!(value("0.5", "decimal"), half);
        assert_eq!(
            read_literal("1/0", Some(&format!("{OWL}rational")), None),
            Read::IllTyped
        );
        // `owl:real` has no lexical forms of its own (Section 4.1).
        assert_eq!(
            read_literal("1", Some(&format!("{OWL}real")), None),
            Read::IllTyped
        );
    }

    #[test]
    fn thirty_digit_numbers_are_exact() {
        assert_ne!(
            value("123456789012345678901234567890", "integer"),
            value("123456789012345678901234567891", "integer")
        );
        assert_ne!(
            value("0.10000000000000000000001", "decimal"),
            value("0.1", "decimal")
        );
    }

    #[test]
    fn the_float_zeros_are_two_values_and_nan_is_one() {
        assert_eq!(value("-0.0", "float"), Value::Float(0x8000_0000));
        assert_eq!(value("0.0", "float"), Value::Float(0));
        assert_eq!(value("NaN", "float"), value("NaN", "float"));
        assert_eq!(value("NaN", "double"), Value::Double(0x7ff8_0000_0000_0000));
        assert_eq!(value("1e0", "double"), value("1", "double"));
        // Rounded to nearest, ties to even (XML Schema 1.1 Part 2, Section 3.3.4).
        assert_eq!(value("0.1", "float"), value("0.100000001", "float"));
        assert_eq!(read("1.0.0", "double"), Read::IllTyped);
        assert_eq!(read("inf", "double"), Read::IllTyped);
    }

    #[test]
    fn strings_and_plain_literals() {
        assert_eq!(
            read_literal("x", None, None),
            Read::Value(Dt::String, Value::Str("x".into()))
        );
        assert_eq!(
            read_literal("x", None, Some("EN")),
            Read::Value(Dt::PlainLiteral, Value::Lang("x".into(), "en".into()))
        );
        let pl = format!("{RDF}PlainLiteral");
        assert_eq!(
            read_literal("x@en", Some(&pl), None),
            Read::Value(Dt::PlainLiteral, Value::Lang("x".into(), "en".into()))
        );
        assert_eq!(
            read_literal("x@", Some(&pl), None),
            Read::Value(Dt::PlainLiteral, Value::Str("x".into()))
        );
        assert_eq!(read_literal("x", Some(&pl), None), Read::IllTyped);
    }

    #[test]
    fn booleans_and_binary_data() {
        assert_eq!(value("1", "boolean"), Value::Bool(true));
        assert_eq!(value("false", "boolean"), Value::Bool(false));
        assert_eq!(value("0a0B", "hexBinary"), Value::Hex(vec![10, 11]));
        assert_eq!(read("0a0", "hexBinary"), Read::IllTyped);
        assert_eq!(value("AgM=", "base64Binary"), Value::Base64(vec![2, 3]));
        // The last character before the padding carries no stray bits.
        assert_eq!(read("AgN=", "base64Binary"), Read::IllTyped);
        assert_ne!(value("0203", "hexBinary"), value("AgM=", "base64Binary"));
    }

    #[test]
    fn date_times_keep_their_offset() {
        let a = value("2000-01-01T12:00:00Z", "dateTime");
        let b = value("2000-01-01T13:00:00+01:00", "dateTime");
        let (
            Value::DateTime {
                instant: ia,
                tz: ta,
            },
            Value::DateTime {
                instant: ib,
                tz: tb,
            },
        ) = (&a, &b)
        else {
            panic!()
        };
        assert_eq!(ia, ib);
        assert_eq!((*ta, *tb), (Some(0), Some(60)));
        assert_eq!(
            value("2000-01-01T12:00:00Z", "dateTime"),
            value("2000-01-01T12:00:00+00:00", "dateTime")
        );
        assert_eq!(
            value("2000-01-01T12:00:00.50Z", "dateTime"),
            value("2000-01-01T12:00:00.5Z", "dateTime")
        );
        assert!(matches!(
            value("2000-01-01T12:00:00", "dateTime"),
            Value::DateTime { tz: None, .. }
        ));
        assert_eq!(
            read("2000-01-01T12:00:00+15:00", "dateTime"),
            Read::IllTyped
        );
        assert_eq!(read("2000-02-30T00:00:00Z", "dateTime"), Read::IllTyped);
        assert_eq!(read("2000-01-01T12:00:00", "dateTimeStamp"), Read::IllTyped);
        // Hour 24 is the next day's midnight (XML Schema 1.1 Part 2, Section 3.3.7).
        assert_eq!(
            value("2000-01-01T24:00:00Z", "dateTime"),
            value("2000-01-02T00:00:00Z", "dateTime")
        );
        assert!(hour_24("2000-01-01T24:00:00Z"));
    }

    #[test]
    fn a_datatype_outside_the_map_is_foreign() {
        assert_eq!(read("2020-01-01", "date"), Read::Foreign);
        assert_eq!(
            read_literal("x", Some("http://example.org/dt"), None),
            Read::Foreign
        );
    }

    #[test]
    fn the_store_spelling_is_split_with_its_escapes() {
        assert_eq!(
            split_literal(r#""a\"bé\n"^^<http://www.w3.org/2001/XMLSchema#string>"#),
            Some(("a\"b\u{e9}\n".into(), Some(format!("{XSD}string")), None))
        );
        assert_eq!(
            split_literal(r#""x"@en"#),
            Some(("x".into(), None, Some("en".into())))
        );
        assert_eq!(split_literal(r#""x""#), Some(("x".into(), None, None)));
        assert_eq!(split_literal("<http://example.org/a>"), None);
    }

    #[test]
    fn the_levels_of_the_real_line() {
        assert_eq!(level_of(&Q::from_integer(3.into())), Level::Integer);
        assert_eq!(level_of(&Q::new(1.into(), 40.into())), Level::Decimal);
        assert_eq!(level_of(&Q::new(1.into(), 3.into())), Level::Rational);
    }
}
#[cfg(test)]
mod set_tests {
    use super::*;

    fn q(n: i64) -> Q {
        Q::from_integer(n.into())
    }

    fn real_range(dt: Dt, facets: &[(Facet, i64)]) -> ValueSet {
        let fs: Vec<(Facet, Value)> = facets
            .iter()
            .map(|(f, n)| (*f, Value::Real(q(*n))))
            .collect();
        match restrict(dt, &fs) {
            Restricted::Exact(s) => s,
            other => panic!("{other:?}"),
        }
    }

    fn double(f: f64) -> Value {
        Value::Double(f64_bits(f))
    }

    #[test]
    fn an_open_integer_interval_counts_its_integers() {
        let s = real_range(
            Dt::Integer,
            &[(Facet::MinExclusive, 0), (Facet::MaxExclusive, 3)],
        );
        assert_eq!(s.count(), 2);
        assert_eq!(s.values(2), vec![Value::Real(q(1)), Value::Real(q(2))]);
        assert_eq!(
            real_range(
                Dt::Real,
                &[(Facet::MinExclusive, 0), (Facet::MaxExclusive, 1)]
            )
            .count(),
            INF
        );
        assert_eq!(real_range(Dt::Byte, &[]).count(), 256);
    }

    #[test]
    fn the_levels_of_the_real_line_are_disjoint() {
        let int = ValueSet::of_type(Dt::Integer);
        let dec = ValueSet::of_type(Dt::Decimal);
        let rat = ValueSet::of_type(Dt::Rational);
        let real = ValueSet::of_type(Dt::Real);
        assert_eq!(int.intersect(&dec.complement()).count(), 0);
        assert_eq!(dec.intersect(&int.complement()).count(), INF);
        assert_eq!(rat.intersect(&dec.complement()).count(), INF);
        assert_eq!(real.intersect(&rat.complement()).count(), INF);
        // A point holds no irrational.
        let one = ValueSet::of_value(&Value::Real(q(1)));
        assert_eq!(one.intersect(&rat.complement()).count(), 0);
    }

    /// `{NaN}` is one value of the type, outside every range of keys, so it
    /// meets the type and no bounded range. Found by HermiT's answer on
    /// `not_a_number_is_a_double`: the constant once read as a key no range
    /// holds, and `∃p.{NaN} ⊓ ∀p.xsd:double` came back unsatisfiable.
    #[test]
    fn a_nan_constant_is_in_its_type() {
        for nan in [double(f64::NAN), Value::Float(f32_bits(f32::NAN))] {
            let one = ValueSet::of_value(&nan);
            assert_eq!(one.count(), 1);
            assert!(one.contains(&nan));
            assert_eq!(one.values(2), vec![nan.clone()]);
        }
        let d = ValueSet::of_value(&double(f64::NAN));
        assert_eq!(d.intersect(&ValueSet::of_type(Dt::Double)).count(), 1);
        assert_eq!(d.intersect(&ValueSet::of_type(Dt::Float)).count(), 0);
        let bounded = match restrict(
            Dt::Double,
            &[(Facet::MinInclusive, double(f64::NEG_INFINITY))],
        ) {
            Restricted::Exact(s) => s,
            other => panic!("{other:?}"),
        };
        assert_eq!(d.intersect(&bounded).count(), 0);
    }

    #[test]
    fn the_double_zeros_are_two_keys() {
        let s = match restrict(
            Dt::Double,
            &[
                (Facet::MinInclusive, double(0.0)),
                (Facet::MaxInclusive, double(0.0)),
            ],
        ) {
            Restricted::Exact(s) => s,
            other => panic!("{other:?}"),
        };
        assert_eq!(s.count(), 2);
        assert!(s.contains(&double(-0.0)) && s.contains(&double(0.0)));
        let above = match restrict(Dt::Double, &[(Facet::MinExclusive, double(0.0))]) {
            Restricted::Exact(s) => s,
            other => panic!("{other:?}"),
        };
        assert!(!above.contains(&double(-0.0)) && !above.contains(&double(0.0)));
        assert!(above.contains(&Value::Double(1)));
        // Every facet range leaves NaN out; the type holds it.
        assert!(!above.contains(&double(f64::NAN)));
        assert!(ValueSet::of_type(Dt::Double).contains(&double(f64::NAN)));
        assert_eq!(
            ValueSet::of_type(Dt::Double)
                .intersect(&ValueSet::of_type(Dt::Float))
                .count(),
            0
        );
    }

    #[test]
    fn a_nan_bound_is_read_two_ways() {
        let Restricted::Approx { up, lo, note } =
            restrict(Dt::Double, &[(Facet::MinInclusive, double(f64::NAN))])
        else {
            panic!()
        };
        assert_eq!(note, "facet value NaN");
        assert_eq!(up, ValueSet::of_type(Dt::Double));
        assert_eq!(lo.count(), 0);
    }

    #[test]
    fn lengths_count_words() {
        let len = |n: i64| (Facet::Length, Value::Real(q(n)));
        let Restricted::Exact(empty_string) = restrict(Dt::String, &[len(0)]) else {
            panic!()
        };
        assert_eq!(empty_string.count(), 1);
        let Restricted::Exact(empty_plain) = restrict(Dt::PlainLiteral, &[len(0)]) else {
            panic!()
        };
        assert_eq!(empty_plain.count(), INF);
        let Restricted::Exact(one_octet) = restrict(Dt::HexBinary, &[len(1)]) else {
            panic!()
        };
        assert_eq!(one_octet.count(), 256);
        let Restricted::Exact(one_char) = restrict(Dt::String, &[len(1)]) else {
            panic!()
        };
        assert_eq!(one_char.count(), 1_112_033);
        let x = ValueSet::of_value(&Value::Str("x".into()));
        assert_eq!(one_char.intersect(&x.complement()).count(), 1_112_032);
    }

    /// Stage D1 read the type as any string of the length; D2 reads it by
    /// the specification in `up` and as HermiT also does in `lo`.
    #[test]
    fn a_restricted_type_defined_by_a_pattern_is_read_two_ways() {
        let len = (Facet::MaxLength, Value::Real(q(5)));
        let Restricted::Approx { up, lo, note } = restrict(Dt::NCName, &[len]) else {
            panic!()
        };
        assert_eq!(note, "string datatype defined by a pattern");
        let s = |x: &str| Value::Str(x.into());
        assert!(
            !up.contains(&s("a b")) && !up.contains(&s("abcdef")) && up.contains(&s("a\u{10000}"))
        );
        assert!(lo.contains(&s("abc")) && !lo.contains(&s("a\u{10000}")));
    }

    #[test]
    fn a_tag_counts_toward_no_length() {
        let Restricted::Exact(s) =
            restrict(Dt::PlainLiteral, &[(Facet::Length, Value::Real(q(1)))])
        else {
            panic!()
        };
        assert!(s.contains(&Value::Lang("x".into(), "en".into())));
        assert!(!s.contains(&Value::Lang("xy".into(), "en".into())));
    }

    #[test]
    fn a_zoned_bound_is_fourteen_hours_out_for_a_local_time() {
        let t = |s: &str| match read_literal(s, Some(&format!("{XSD}dateTime")), None) {
            Read::Value(_, v) => v,
            other => panic!("{other:?}"),
        };
        let Restricted::Exact(after) = restrict(
            Dt::DateTime,
            &[(Facet::MinExclusive, t("2000-01-01T12:00:00Z"))],
        ) else {
            panic!()
        };
        assert!(!after.contains(&t("2000-01-02T02:00:00")));
        assert!(after.contains(&t("2000-01-02T02:00:01")));
        assert!(after.contains(&t("2000-01-01T12:00:01Z")));
        let instant = ValueSet::of_type(Dt::DateTimeStamp).intersect(&match restrict(
            Dt::DateTime,
            &[
                (Facet::MinInclusive, t("2000-01-01T12:00:00Z")),
                (Facet::MaxInclusive, t("2000-01-01T12:00:00Z")),
            ],
        ) {
            Restricted::Exact(s) => s,
            other => panic!("{other:?}"),
        });
        assert_eq!(instant.count(), 1_681);
    }

    #[test]
    fn complement_and_union_close_the_literal_space() {
        let lit = ValueSet::literal();
        assert_eq!(lit.complement().count(), 0);
        let some = ValueSet::of_type(Dt::Integer).union(&ValueSet::of_type(Dt::String));
        assert_eq!(some.union(&some.complement()), lit);
        // Values outside every datatype of the map exist.
        let mut all_map = ValueSet::empty();
        for (d, _) in MAP.iter().filter(|(d, _)| *d != Dt::Literal) {
            all_map = all_map.union(&ValueSet::of_type(*d));
        }
        assert_eq!(lit.intersect(&all_map.complement()).count(), INF);
    }

    #[test]
    fn a_data_range_is_read_two_ways() {
        let exact = DataRange::Sets {
            up: ValueSet::of_type(Dt::Integer),
            lo: ValueSet::of_type(Dt::Integer),
        };
        let unknown = DataRange::unknown();
        let (up, lo) = DataRange::Not(Box::new(DataRange::And(vec![exact, unknown]))).read();
        assert_eq!(up, ValueSet::literal());
        assert_eq!(lo, ValueSet::of_type(Dt::Integer).complement());
    }

    #[test]
    fn the_checker_counts_and_matches() {
        let digit = real_range(
            Dt::Integer,
            &[(Facet::MinInclusive, 0), (Facet::MaxInclusive, 9)],
        );
        let all_pairs = |n: usize| {
            (0..n)
                .flat_map(|i| (i + 1..n).map(move |j| (i, j)))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            satisfiable(&vec![digit.clone(); 10], &all_pairs(10), 100_000),
            Answer::Sat
        );
        assert_eq!(
            satisfiable(&vec![digit.clone(); 11], &all_pairs(11), 100_000),
            Answer::Unsat
        );
        let boolean = ValueSet::of_type(Dt::Boolean);
        assert_eq!(
            satisfiable(&vec![boolean.clone(); 3], &all_pairs(3), 100_000),
            Answer::Unsat
        );
        // A path of three booleans is two-colourable; the matching does not apply.
        assert_eq!(
            satisfiable(&vec![boolean.clone(); 3], &[(0, 1), (1, 2)], 100_000),
            Answer::Sat
        );
        // An infinite set leaves the search first.
        let int = ValueSet::of_type(Dt::Integer);
        assert_eq!(
            satisfiable(
                &[boolean.clone(), boolean.clone(), int],
                &all_pairs(3),
                100_000
            ),
            Answer::Sat
        );
        assert_eq!(
            satisfiable(&[ValueSet::empty()], &[], 100_000),
            Answer::Unsat
        );
        assert_eq!(satisfiable(&[boolean], &[(0, 0)], 100_000), Answer::Unsat);
    }

    #[test]
    fn the_checker_says_unknown_when_its_allowance_runs_out() {
        // An odd cycle of booleans with a chord: no matching shortcut, and an
        // allowance of one step cannot finish the search.
        let b = ValueSet::of_type(Dt::Boolean);
        let edges = [(0, 1), (1, 2), (2, 3), (3, 4), (4, 0), (0, 2)];
        assert_eq!(satisfiable(&vec![b.clone(); 5], &edges, 1), Answer::Unknown);
        assert_eq!(satisfiable(&vec![b; 5], &edges, 100_000), Answer::Unsat);
    }
}

#[cfg(test)]
mod text_tests {
    use super::*;
    use crate::automata::Dfa;
    use crate::xsd_regex::spec_pattern;

    fn auto(p: &str) -> Text {
        Text::auto(Dfa::from_re(&spec_pattern(p).unwrap(), STATES).unwrap())
    }

    #[test]
    fn a_length_set_meets_an_automaton() {
        let two = Text::by_length(Line::point(2));
        let both = two.zip(&auto("[ab]+"), true);
        assert_eq!(both.count(), 4);
        assert!(both.contains("ab") && !both.contains("a") && !both.contains("abc"));
        assert_eq!(both.words(4), vec!["aa", "ab", "ba", "bb"]);
    }

    #[test]
    fn the_exceptions_of_a_length_set_carry_into_its_automaton() {
        let not_x = Text::one("x".to_string()).complement();
        let s = not_x.zip(&auto("[xa]"), true);
        assert_eq!(s.count(), 1);
        assert!(s.contains("a") && !s.contains("x"));
    }

    #[test]
    fn an_unknown_set_holds_everything_and_counts_as_infinite() {
        assert!(Text::Unknown.contains("anything"));
        assert_eq!(Text::Unknown.count(), INF);
        let mut s = ValueSet::of_type(Dt::AnyUri);
        s.uri = Text::Unknown;
        assert!(s.is_unknown());
        assert_eq!(satisfiable(&[s], &[], 1000), Answer::Unknown);
    }

    #[test]
    fn a_meet_past_the_allowance_is_unknown() {
        // Lengths that are multiples of 67 and of 71 need 4758 states.
        let both = auto("([ab]{67})*").zip(&auto("([ab]{71})*"), true);
        assert!(both.is_unknown());
        assert!(
            auto("([ab]{67})*")
                .zip(&auto("([ab]{61})*"), true)
                .contains("")
        );
    }

    #[test]
    fn an_empty_or_full_side_decides_a_zip_with_an_unknown_set() {
        assert_eq!(Text::Unknown.zip(&Text::none(), true), Text::none());
        assert_eq!(Text::Unknown.zip(&Text::all(), false), Text::all());
        assert_eq!(Text::Unknown.zip(&Text::all(), true), Text::Unknown);
        let ints = ValueSet::of_type(Dt::Integer);
        let mut odd = ValueSet::literal();
        odd.plain.untagged = Text::Unknown;
        assert!(!ints.intersect(&odd).is_unknown());
    }

    #[test]
    fn a_range_key_governs_the_tags_it_matches() {
        let mut s = ValueSet::empty();
        s.plain.tags.insert(TagKey::Range("en".into()), Text::all());
        s.plain
            .tags
            .insert(TagKey::Tag("en-gb".into()), Text::none());
        assert!(s.contains(&Value::Lang("x".into(), "en".into())));
        assert!(s.contains(&Value::Lang("x".into(), "en-us".into())));
        assert!(!s.contains(&Value::Lang("x".into(), "en-gb".into())));
        assert!(!s.contains(&Value::Lang("x".into(), "eng".into())));
        assert_eq!(s.count(), INF);
        let us = ValueSet::of_value(&Value::Lang("x".into(), "en-us".into()));
        assert_eq!(s.intersect(&us).count(), 1);
        assert_eq!(s.complement().intersect(&us).count(), 0);
    }
}

#[cfg(test)]
mod pattern_tests {
    use super::*;

    fn pat(dt: Dt, p: &str) -> Restricted {
        restrict(dt, &[(Facet::Pattern, Value::Str(p.into()))])
    }

    fn s(x: &str) -> Value {
        Value::Str(x.into())
    }

    #[test]
    fn a_pattern_is_exact_where_hermit_reads_it_alike() {
        let Restricted::Exact(set) = pat(Dt::String, "a|b") else {
            panic!()
        };
        assert_eq!(set.count(), 2);
        assert!(set.contains(&s("a")) && !set.contains(&s("ab")));
        let Restricted::Exact(set) = pat(Dt::String, "") else {
            panic!()
        };
        assert_eq!(set.values(5), vec![s("")]);
    }

    #[test]
    fn a_pattern_constrains_tagged_strings_and_uris() {
        let Restricted::Exact(set) = pat(Dt::PlainLiteral, "a[a-z]") else {
            panic!()
        };
        assert!(set.contains(&Value::Lang("ab".into(), "en".into())));
        assert!(!set.contains(&Value::Lang("b".into(), "en".into())));
        let Restricted::Exact(set) = pat(Dt::AnyUri, "http:[a-z/]*") else {
            panic!()
        };
        assert!(
            set.contains(&Value::Uri("http://x".into()))
                && !set.contains(&Value::Uri("ftp://x".into()))
        );
        assert!(!set.contains(&s("http://x")));
    }

    #[test]
    fn an_escape_hermit_reads_otherwise_is_read_two_ways() {
        let Restricted::Approx { up, lo, note } = pat(Dt::String, "\\d") else {
            panic!()
        };
        assert_eq!(note, "xsd:pattern construct read differently by HermiT");
        assert!(up.contains(&s("5")) && up.contains(&s("d")) && up.contains(&s("\u{663}")));
        assert!(!lo.contains(&s("5")) && !lo.contains(&s("d")));
    }

    #[test]
    fn a_construct_hermit_lacks_drops_the_pattern() {
        let Restricted::Approx { up, lo, .. } = pat(Dt::String, "[a-z-[aeiou]]") else {
            panic!()
        };
        assert!(up.contains(&s("e")) && up.count() == INF);
        assert_eq!(lo.count(), 0);
    }

    #[test]
    fn a_malformed_pattern_is_outside_the_facet_space() {
        assert_eq!(
            pat(Dt::String, "(a"),
            Restricted::Unknown("facet value outside the facet space")
        );
    }

    #[test]
    fn a_pattern_past_the_allowance_is_dropped() {
        let Restricted::Approx { up, lo, note } = pat(Dt::String, "[ab]*a[ab]{20}") else {
            panic!()
        };
        assert_eq!(note, "xsd:pattern beyond the automaton allowance");
        assert_eq!((up.count(), lo.count()), (INF, 0));
    }

    #[test]
    fn the_pattern_types_have_their_automata() {
        let has = |d: Dt, x: &str| ValueSet::of_type(d).contains(&s(x));
        assert!(has(Dt::NCName, "a1") && !has(Dt::NCName, "a:b") && !has(Dt::NCName, "1a"));
        assert!(has(Dt::Name, "a:b") && !has(Dt::Name, "1a") && !has(Dt::Name, ""));
        assert!(has(Dt::NMToken, "1a") && !has(Dt::NMToken, "a b"));
        assert!(
            has(Dt::Language, "en-GB")
                && !has(Dt::Language, "en_GB")
                && !has(Dt::Language, "abcdefghi")
        );
        assert!(
            has(Dt::Token, "a b")
                && !has(Dt::Token, "a  b")
                && !has(Dt::Token, " a")
                && has(Dt::Token, "")
        );
        assert!(has(Dt::NormalizedString, "a b") && !has(Dt::NormalizedString, "a\tb"));
    }

    #[test]
    fn the_pattern_types_are_read_two_ways() {
        let read = |d: Dt| match restrict(d, &[]) {
            Restricted::Approx {
                up,
                lo,
                note: "string datatype defined by a pattern",
            } => (up, lo),
            other => panic!("{d:?}: {other:?}"),
        };
        let (up, lo) = read(Dt::Token);
        assert!(
            up.contains(&s("a  b"))
                && up.contains(&s("a\tb"))
                && !lo.contains(&s("a  b"))
                && lo.contains(&s("a b"))
        );
        assert!(!lo.contains(&s("a\u{1F600}")));
        let (up, lo) = read(Dt::Name);
        assert!(up.contains(&s(" a ")) && !lo.contains(&s(" a ")) && lo.contains(&s("a:b")));
        assert!(
            up.contains(&s("\u{132}")) && !lo.contains(&s("\u{132}")) && !up.contains(&s("1a"))
        );
        let (up, lo) = read(Dt::NCName);
        assert!(
            !up.contains(&s(" a"))
                && !up.contains(&s("a:b"))
                && up.contains(&s("a\u{10000}"))
                && !lo.contains(&s("a\u{10000}"))
        );
        let (up, lo) = read(Dt::Language);
        assert!(up.contains(&s(" en ")) && lo.contains(&s("en-GB")) && !lo.contains(&s(" en ")));
    }

    #[test]
    fn a_literal_of_a_pattern_type_is_sure_only_in_both_readings() {
        assert_eq!(
            pattern_literal(Dt::NCName, "abc"),
            Some(("abc".to_string(), true))
        );
        assert_eq!(pattern_literal(Dt::NCName, "a b"), None);
        assert_eq!(
            pattern_literal(Dt::Language, " en "),
            Some(("en".to_string(), false))
        );
        assert_eq!(
            pattern_literal(Dt::Name, "\u{132}"),
            Some(("\u{132}".to_string(), false))
        );
        assert_eq!(
            pattern_literal(Dt::Token, " a "),
            Some(("a".to_string(), false))
        );
    }

    #[test]
    fn a_dot_lets_brics_match_a_character_outside_the_plane() {
        let Restricted::Approx { up, lo, .. } = pat(Dt::String, "..") else {
            panic!()
        };
        assert!(
            up.contains(&s("\u{1F600}"))
                && up.contains(&s("ab"))
                && !lo.contains(&s("\u{1F600}"))
                && lo.contains(&s("ab"))
        );
        let Restricted::Approx { up, .. } = pat(Dt::String, ".") else {
            panic!()
        };
        assert!(up.contains(&s("\u{1F600}")) && !up.contains(&s("ab")));
        assert!(matches!(
            pat(Dt::String, "[ -\u{D7FF}]"),
            Restricted::Exact(_)
        ));
    }

    #[test]
    fn the_whitespace_rule_of_each_type() {
        assert_eq!(white_space(Dt::NormalizedString, "a\tb "), "a b ");
        assert_eq!(white_space(Dt::Token, " a \n b "), "a b");
        assert_eq!(white_space(Dt::Language, " en "), "en");
    }
}

#[cfg(test)]
mod lang_range_tests {
    use super::*;

    fn range(r: &str) -> Restricted {
        restrict(
            Dt::PlainLiteral,
            &[(Facet::LangRange, Value::Str(r.into()))],
        )
    }

    fn tagged(tag: &str) -> Value {
        Value::Lang("x".into(), tag.into())
    }

    #[test]
    fn a_range_of_one_sub_tag_is_exact() {
        let Restricted::Exact(set) = range("EN") else {
            panic!()
        };
        assert!(set.contains(&tagged("en")) && set.contains(&tagged("en-gb")));
        assert!(!set.contains(&tagged("eng")) && !set.contains(&Value::Str("x".into())));
        assert_eq!(set.count(), INF);
    }

    #[test]
    fn the_wildcard_range_holds_every_tagged_string() {
        let Restricted::Exact(set) = range("*") else {
            panic!()
        };
        assert!(set.contains(&tagged("fr")) && !set.contains(&Value::Str("x".into())));
    }

    #[test]
    fn a_longer_range_lies_between_the_two_filterings() {
        let Restricted::Approx { up, lo, note } = range("de-DE") else {
            panic!()
        };
        assert_eq!(note, "rdf:langRange with more than one sub-tag");
        assert!(up.contains(&tagged("de-latn-de")) && !up.contains(&tagged("fr")));
        assert!(lo.contains(&tagged("de-de-1996")) && !lo.contains(&tagged("de-latn-de")));
        let Restricted::Approx { lo, .. } = range("de-*-DE") else {
            panic!()
        };
        assert_eq!(lo.count(), 0);
    }

    #[test]
    fn two_ranges_meet_in_the_longer() {
        let (Restricted::Exact(en), Restricted::Approx { lo: gb, .. }) =
            (range("en"), range("en-GB"))
        else {
            panic!()
        };
        let both = en.intersect(&gb);
        assert!(
            both.contains(&tagged("en-gb-oed"))
                && !both.contains(&tagged("en-us"))
                && !both.contains(&tagged("en"))
        );
        let en_not_gb = en.intersect(&gb.complement());
        assert!(
            en_not_gb.contains(&tagged("en"))
                && en_not_gb.contains(&tagged("en-us"))
                && !en_not_gb.contains(&tagged("en-gb"))
        );
    }

    #[test]
    fn a_malformed_range_is_outside_the_facet_space() {
        for r in ["e1", "abcdefghi", "", "en--gb"] {
            assert_eq!(
                range(r),
                Restricted::Unknown("facet value outside the facet space"),
                "{r}"
            );
        }
    }
}
