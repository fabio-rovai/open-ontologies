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
#[allow(unused_imports)]
use num_traits::{One, Signed, ToPrimitive, Zero};
#[allow(unused_imports)]
use std::cmp::Ordering;
#[allow(unused_imports)]
use std::collections::{BTreeMap, BTreeSet};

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

    /// The six string types XML Schema defines by a pattern. Stage D1 reads
    /// each as `xsd:string` and the parser reports it; D2 gives each its
    /// automaton.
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
