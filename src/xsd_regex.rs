// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! XML Schema regular expressions (XML Schema 1.1 Part 2, Appendix G), read
//! two ways: as the specification defines them, and as HermiT reads them
//! through the dk.brics.automaton dialect. A pattern is implicitly anchored at
//! both ends, and `^` and `$` are ordinary characters.
//!
//! brics reads a pattern over UTF-16 code units, so an atom matches one
//! character of the Basic Multilingual Plane, and a character outside it is two
//! units, which two atoms can match together (`..` matches one such character;
//! `.` matches none). HermiT's language is read here as the characters of the
//! Basic Multilingual Plane each atom matches, and the pattern is marked
//! `astral` when some atom also matches a surrogate unit.
//!
//! Where the two readings differ only in what an atom matches (a single or
//! multi-character escape, `.`, a negated class, or a character outside the
//! Basic Multilingual Plane in the specification's set), the pattern is read
//! with each atom's union for `up` and its intersection for `lo`, so `lo` is
//! inside both languages and `up` holds both (each operator is monotone), and
//! an `astral` pattern's `up` must also hold every string with a character
//! outside the plane. Where HermiT reads the pattern another way altogether
//! (class subtraction, the characters `& ~ # @ " < >` that brics treats as
//! operators, a category escape, which it refuses, or a character outside the
//! Basic Multilingual Plane written in the pattern), the reading is `Other`.

use std::sync::OnceLock;

/// The characters of XML 1.0 (`Char`), the alphabet of every string value.
pub const XML_CHAR: [(u32, u32); 5] = [
    (0x9, 0xA),
    (0xD, 0xD),
    (0x20, 0xD7FF),
    (0xE000, 0xFFFD),
    (0x10000, 0x10FFFF),
];

/// A set of characters: sorted, disjoint and non-adjacent inclusive ranges
/// of scalar values, always inside `XML_CHAR`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CharSet(pub Vec<(u32, u32)>);

impl CharSet {
    pub fn empty() -> Self {
        CharSet(Vec::new())
    }

    pub fn all() -> Self {
        CharSet(XML_CHAR.to_vec())
    }

    pub fn of(c: char) -> Self {
        CharSet::from_ranges(vec![(c as u32, c as u32)])
    }

    pub fn range(a: u32, b: u32) -> Self {
        CharSet::from_ranges(vec![(a, b)])
    }

    /// Sorts and merges the ranges and cuts them to `XML_CHAR`.
    pub fn from_ranges(mut v: Vec<(u32, u32)>) -> Self {
        v.retain(|(a, b)| a <= b);
        v.sort_unstable();
        let mut out: Vec<(u32, u32)> = Vec::new();
        for (a, b) in v {
            match out.last_mut() {
                Some(last) if a <= last.1.saturating_add(1) => last.1 = last.1.max(b),
                _ => out.push((a, b)),
            }
        }
        CharSet(out).intersect(&CharSet::all())
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn contains(&self, c: char) -> bool {
        let c = c as u32;
        self.0
            .binary_search_by(|&(a, b)| {
                if b < c {
                    std::cmp::Ordering::Less
                } else if a > c {
                    std::cmp::Ordering::Greater
                } else {
                    std::cmp::Ordering::Equal
                }
            })
            .is_ok()
    }

    pub fn intersect(&self, o: &Self) -> Self {
        let (mut i, mut j, mut out) = (0, 0, Vec::new());
        while i < self.0.len() && j < o.0.len() {
            let ((a1, b1), (a2, b2)) = (self.0[i], o.0[j]);
            let (a, b) = (a1.max(a2), b1.min(b2));
            if a <= b {
                out.push((a, b));
            }
            if b1 < b2 { i += 1 } else { j += 1 }
        }
        CharSet(out)
    }

    pub fn union(&self, o: &Self) -> Self {
        CharSet::from_ranges(self.0.iter().chain(&o.0).copied().collect())
    }

    /// The characters of `self` that are not in `o`.
    pub fn minus(&self, o: &Self) -> Self {
        let mut gaps = Vec::new();
        let mut next = 0u32;
        for &(a, b) in &o.0 {
            if a > next {
                gaps.push((next, a - 1));
            }
            next = b + 1;
        }
        if next <= 0x10FFFF {
            gaps.push((next, 0x10FFFF));
        }
        self.intersect(&CharSet(gaps))
    }

    /// The complement within `XML_CHAR`.
    pub fn complement(&self) -> Self {
        CharSet::all().minus(self)
    }

    /// How many characters.
    pub fn len(&self) -> u128 {
        self.0.iter().map(|&(a, b)| (b - a + 1) as u128).sum()
    }

    /// The `i`th character in order, if there is one.
    pub fn nth(&self, mut i: u128) -> Option<char> {
        for &(a, b) in &self.0 {
            let n = (b - a + 1) as u128;
            if i < n {
                return char::from_u32(a + i as u32);
            }
            i -= n;
        }
        None
    }
}

/// A regular expression over leaves of type `L`: a character set for one
/// reading, or a pair of sets while both readings are kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Re<L> {
    Leaf(L),
    /// The pieces of a branch in order; an empty `Cat` matches only "".
    Cat(Vec<Re<L>>),
    Alt(Vec<Re<L>>),
    /// At least `min` and at most `max` repeats; `None` is unbounded.
    Repeat(Box<Re<L>>, u32, Option<u32>),
}

impl<L> Re<L> {
    pub fn map<M>(&self, f: &impl Fn(&L) -> M) -> Re<M> {
        match self {
            Re::Leaf(l) => Re::Leaf(f(l)),
            Re::Cat(v) => Re::Cat(v.iter().map(|r| r.map(f)).collect()),
            Re::Alt(v) => Re::Alt(v.iter().map(|r| r.map(f)).collect()),
            Re::Repeat(r, a, b) => Re::Repeat(Box::new(r.map(f)), *a, *b),
        }
    }
}

/// How a pattern is read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reading {
    /// HermiT reads it as the specification does.
    Same(Re<CharSet>),
    /// The readings differ in what some atoms match: `lo` is inside both
    /// languages and `up` holds both, and with `astral` HermiT's language
    /// also has strings with a character outside the Basic Multilingual
    /// Plane that `up` does not hold.
    Atoms {
        up: Re<CharSet>,
        lo: Re<CharSet>,
        astral: bool,
    },
    /// HermiT reads it another way altogether, or refuses it.
    Other,
}

/// The pattern under both readings, or why it is no XML Schema regular
/// expression.
pub fn read_pattern(p: &str) -> Result<Reading, String> {
    let Parsed {
        re,
        other,
        differs,
        astral,
    } = parse(p)?;
    if other {
        return Ok(Reading::Other);
    }
    if !differs && !astral {
        return Ok(Reading::Same(re.map(&|(s, _): &Pair| s.clone())));
    }
    Ok(Reading::Atoms {
        up: re.map(&|(s, h): &Pair| s.union(h)),
        lo: re.map(&|(s, h): &Pair| s.intersect(h)),
        astral,
    })
}

/// The pattern under the specification alone, for the datatypes XML Schema
/// defines by a pattern.
pub fn spec_pattern(p: &str) -> Result<Re<CharSet>, String> {
    Ok(parse(p)?.re.map(&|(s, _): &Pair| s.clone()))
}

/// A pair of sets: the specification's, then the characters of the Basic
/// Multilingual Plane that HermiT's atom matches.
type Pair = (CharSet, CharSet);

/// A set of UTF-16 code units, as brics reads a class: sorted, disjoint and
/// non-adjacent inclusive ranges inside `0..=0xFFFF`.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Units(Vec<(u32, u32)>);

impl Units {
    fn empty() -> Self {
        Units(Vec::new())
    }

    fn range(a: u32, b: u32) -> Self {
        if a > b || a > 0xFFFF {
            Units::empty()
        } else {
            Units(vec![(a, b.min(0xFFFF))])
        }
    }

    fn of(c: char) -> Self {
        Units::range(c as u32, c as u32)
    }

    fn union(&self, o: &Self) -> Self {
        let mut v: Vec<(u32, u32)> = self.0.iter().chain(&o.0).copied().collect();
        v.sort_unstable();
        let mut out: Vec<(u32, u32)> = Vec::new();
        for (a, b) in v {
            match out.last_mut() {
                Some(last) if a <= last.1 + 1 => last.1 = last.1.max(b),
                _ => out.push((a, b)),
            }
        }
        Units(out)
    }

    /// The complement within `0..=0xFFFF`, which is how brics negates.
    fn complement(&self) -> Self {
        let mut out = Vec::new();
        let mut next = 0u32;
        for &(a, b) in &self.0 {
            if a > next {
                out.push((next, a - 1));
            }
            next = b + 1;
        }
        if next <= 0xFFFF {
            out.push((next, 0xFFFF));
        }
        Units(out)
    }

    /// The characters these units are on their own: those of the Basic
    /// Multilingual Plane in `XML_CHAR` (a surrogate is no character).
    fn bmp(&self) -> CharSet {
        CharSet::from_ranges(self.0.clone())
    }

    /// Whether a surrogate unit is in the set, so two atoms can match a
    /// character outside the Basic Multilingual Plane together.
    fn surrogates(&self) -> bool {
        self.0.iter().any(|&(a, b)| a <= 0xDFFF && b >= 0xD800)
    }
}

struct Parsed {
    re: Re<Pair>,
    /// HermiT reads the pattern another way altogether.
    other: bool,
    /// Some atom matches different characters in the two readings.
    differs: bool,
    /// Some atom of HermiT's reading matches a surrogate unit.
    astral: bool,
}

fn parse(p: &str) -> Result<Parsed, String> {
    let chars: Vec<char> = p.chars().collect();
    let mut ps = Parser {
        s: &chars,
        i: 0,
        other: false,
        differs: false,
        astral: false,
    };
    let re = ps.reg_exp()?;
    if ps.i != chars.len() {
        return Err(format!("unexpected `{}`", chars[ps.i]));
    }
    Ok(Parsed {
        re,
        other: ps.other,
        differs: ps.differs,
        astral: ps.astral,
    })
}

/// A class part: a character in each reading, or the specification's set and
/// brics's units.
enum Part {
    Char(char, char),
    Set(CharSet, Units),
}

struct Parser<'a> {
    s: &'a [char],
    i: usize,
    /// HermiT reads the pattern another way altogether.
    other: bool,
    /// Some atom matches different characters in the two readings.
    differs: bool,
    /// Some atom of HermiT's reading matches a surrogate unit.
    astral: bool,
}

impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.s.get(self.i).copied()
    }

    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.i += 1;
            return true;
        }
        false
    }

    /// An atom: the specification's set and brics's units.
    fn pair(&mut self, spec: CharSet, units: Units) -> Pair {
        if units.surrogates() {
            self.astral = true;
        }
        let hermit = units.bmp();
        if spec != hermit {
            self.differs = true;
        }
        (spec, hermit)
    }

    /// `regExp ::= branch ( '|' branch )*`
    fn reg_exp(&mut self) -> Result<Re<Pair>, String> {
        let mut branches = vec![self.branch()?];
        while self.eat('|') {
            branches.push(self.branch()?);
        }
        Ok(if branches.len() == 1 {
            branches.pop().expect("one branch")
        } else {
            Re::Alt(branches)
        })
    }

    /// `branch ::= piece*`
    fn branch(&mut self) -> Result<Re<Pair>, String> {
        let mut pieces = Vec::new();
        while let Some(c) = self.peek() {
            if c == '|' || c == ')' {
                break;
            }
            pieces.push(self.piece()?);
        }
        Ok(Re::Cat(pieces))
    }

    /// `piece ::= atom quantifier?`
    fn piece(&mut self) -> Result<Re<Pair>, String> {
        let atom = self.atom()?;
        let (min, max) = match self.peek() {
            Some('?') => (0, Some(1)),
            Some('*') => (0, None),
            Some('+') => (1, None),
            Some('{') => {
                self.i += 1;
                let q = self.quantity()?;
                return Ok(Re::Repeat(Box::new(atom), q.0, q.1));
            }
            _ => return Ok(atom),
        };
        self.i += 1;
        Ok(Re::Repeat(Box::new(atom), min, max))
    }

    /// `quantity ::= quantRange | quantMin | QuantExact`, after `{`.
    fn quantity(&mut self) -> Result<(u32, Option<u32>), String> {
        let n = self.number()?;
        let q = if self.eat(',') {
            if self.peek() == Some('}') {
                (n, None)
            } else {
                let m = self.number()?;
                if m < n {
                    return Err(format!("the quantifier {{{n},{m}}} runs backwards"));
                }
                (n, Some(m))
            }
        } else {
            (n, Some(n))
        };
        if !self.eat('}') {
            return Err("a quantifier is not closed".into());
        }
        Ok(q)
    }

    fn number(&mut self) -> Result<u32, String> {
        let start = self.i;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.i += 1;
        }
        if start == self.i {
            return Err("a quantifier has no number".into());
        }
        self.s[start..self.i]
            .iter()
            .collect::<String>()
            .parse()
            .map_err(|_| "a quantifier is too large".to_string())
    }

    /// `atom ::= NormalChar | charClass | '(' regExp ')'`
    fn atom(&mut self) -> Result<Re<Pair>, String> {
        let Some(c) = self.peek() else {
            return Err("an atom is missing".into());
        };
        self.i += 1;
        let pair = match c {
            '(' => {
                let inner = self.reg_exp()?;
                if !self.eat(')') {
                    return Err("a group is not closed".into());
                }
                return Ok(inner);
            }
            '[' => self.class_expr()?,
            // `.` is every character but the two line ends; brics's `.` is
            // every unit.
            '.' => {
                let spec =
                    CharSet::all().minus(&CharSet::from_ranges(vec![(0xA, 0xA), (0xD, 0xD)]));
                self.pair(spec, Units::range(0, 0xFFFF))
            }
            '\\' => match self.escape()? {
                Part::Char(s, h) => self.pair(CharSet::of(s), Units::of(h)),
                Part::Set(s, u) => self.pair(s, u),
            },
            '?' | '*' | '+' | '{' | '}' | ']' => return Err(format!("`{c}` cannot start an atom")),
            c => {
                self.ordinary(c);
                self.pair(CharSet::of(c), Units::of(c))
            }
        };
        Ok(Re::Leaf(pair))
    }

    /// An ordinary character that brics reads as an operator, or as two
    /// UTF-16 units, makes the readings part altogether.
    fn ordinary(&mut self, c: char) {
        if matches!(c, '&' | '~' | '#' | '@' | '"' | '<' | '>') || c as u32 > 0xFFFF {
            self.other = true;
        }
    }

    /// After `\`: a single-character escape (the character in each reading),
    /// or a multi-character or category escape (a set in each). brics reads
    /// `\x` as the character `x`, whatever `x` is.
    fn escape(&mut self) -> Result<Part, String> {
        let Some(e) = self.peek() else {
            return Err("the pattern ends in `\\`".into());
        };
        self.i += 1;
        Ok(match e {
            'n' => Part::Char('\n', 'n'),
            'r' => Part::Char('\r', 'r'),
            't' => Part::Char('\t', 't'),
            '\\' | '|' | '.' | '?' | '*' | '+' | '(' | ')' | '{' | '}' | '-' | '[' | ']' | '^' => {
                Part::Char(e, e)
            }
            's' | 'S' | 'i' | 'I' | 'c' | 'C' | 'd' | 'D' | 'w' | 'W' => {
                Part::Set(multi(e), Units::of(e))
            }
            'p' | 'P' => {
                // HermiT refuses a category escape (`UnsupportedFacetException`).
                self.other = true;
                if !self.eat('{') {
                    return Err(format!("`\\{e}` needs a property in braces"));
                }
                let start = self.i;
                while self.peek().is_some_and(|c| c != '}') {
                    self.i += 1;
                }
                let name: String = self.s[start..self.i].iter().collect();
                if !self.eat('}') {
                    return Err("a property is not closed".into());
                }
                let set = property(&name)?;
                Part::Set(
                    if e == 'P' { set.complement() } else { set },
                    Units::empty(),
                )
            }
            _ => return Err(format!("`\\{e}` is no escape")),
        })
    }

    /// After `[`: `charGroup ']'`, where `charGroup ::= ( posCharGroup |
    /// negCharGroup ) ( '-' charClassExpr )?`.
    fn class_expr(&mut self) -> Result<Pair, String> {
        let (spec, units) = self.class_group()?;
        Ok(self.pair(spec, units))
    }

    /// A class's two sets, before they become an atom: a subtracted class is
    /// one of these too.
    fn class_group(&mut self) -> Result<(CharSet, Units), String> {
        let negated = self.eat('^');
        let (mut spec, mut hermit) = (CharSet::empty(), Units::empty());
        let mut first = true;
        let mut subtract: Option<CharSet> = None;
        loop {
            match self.peek() {
                None => return Err("a class is not closed".into()),
                Some(']') if first => return Err("a class is empty".into()),
                Some(']') => {
                    self.i += 1;
                    break;
                }
                Some('-') if !first && self.s.get(self.i + 1) == Some(&'[') => {
                    // Subtraction, which brics does not have.
                    self.i += 2;
                    self.other = true;
                    subtract = Some(self.class_group()?.0);
                    if !self.eat(']') {
                        return Err("a subtraction must end its class".into());
                    }
                    break;
                }
                _ => {}
            }
            let (s, h) = self.class_part()?;
            spec = spec.union(&s);
            hermit = hermit.union(&h);
            first = false;
        }
        if negated {
            spec = spec.complement();
            hermit = hermit.complement();
        }
        // brics has no subtraction, so the reading is `Other` and only the
        // specification's set matters.
        if let Some(s) = subtract {
            spec = spec.minus(&s);
        }
        Ok((spec, hermit))
    }

    /// `charGroupPart ::= singleChar | charRange | charClassEsc`
    fn class_part(&mut self) -> Result<(CharSet, Units), String> {
        let (sa, ha) = match self.class_atom()? {
            Part::Set(s, u) => return Ok((s, u)),
            Part::Char(s, h) => (s, h),
        };
        let ends_range = self.peek() == Some('-')
            && self
                .s
                .get(self.i + 1)
                .is_some_and(|&n| n != ']' && n != '[');
        if !ends_range {
            return Ok((CharSet::of(sa), Units::of(ha)));
        }
        self.i += 1;
        let Part::Char(sb, hb) = self.class_atom()? else {
            return Err("a range ends in a class escape".into());
        };
        if sb < sa {
            return Err(format!("the range {sa}-{sb} runs backwards"));
        }
        if hb < ha {
            // brics would refuse the range it reads.
            self.other = true;
        }
        Ok((
            CharSet::range(sa as u32, sb as u32),
            Units::range(ha as u32, hb as u32),
        ))
    }

    fn class_atom(&mut self) -> Result<Part, String> {
        let Some(c) = self.peek() else {
            return Err("a class is not closed".into());
        };
        self.i += 1;
        match c {
            '\\' => self.escape(),
            '[' => Err("`[` must be escaped in a class".into()),
            c => {
                if c as u32 > 0xFFFF {
                    self.other = true;
                }
                Ok(Part::Char(c, c))
            }
        }
    }
}

/// `\s \S \i \I \c \C \d \D \w \W` (Appendix G, Section G.4.2.5). `\i` and
/// `\c` are XML 1.0 (fifth edition) `NameStartChar` and `NameChar`; `\d` is
/// the category `Nd`, and `\w` every character outside `P`, `Z` and `C`.
fn multi(e: char) -> CharSet {
    static SETS: OnceLock<[CharSet; 5]> = OnceLock::new();
    let [s, i, c, d, w] = SETS.get_or_init(|| {
        let s = CharSet::from_ranges(vec![(0x20, 0x20), (0x9, 0xA), (0xD, 0xD)]);
        let i = CharSet::from_ranges(NAME_START.to_vec());
        let c = i.union(&CharSet::from_ranges(NAME_MORE.to_vec()));
        let d = category("Nd").expect("a category");
        let w = ["P", "Z", "C"].iter().fold(CharSet::all(), |w, g| {
            w.minus(&category(g).expect("a category"))
        });
        [s, i, c, d, w]
    });
    match e {
        's' => s.clone(),
        'S' => s.complement(),
        'i' => i.clone(),
        'I' => i.complement(),
        'c' => c.clone(),
        'C' => c.complement(),
        'd' => d.clone(),
        'D' => d.complement(),
        'w' => w.clone(),
        _ => w.complement(),
    }
}

/// XML 1.0 (fifth edition), production 4.
const NAME_START: [(u32, u32); 16] = [
    (0x3A, 0x3A),
    (0x41, 0x5A),
    (0x5F, 0x5F),
    (0x61, 0x7A),
    (0xC0, 0xD6),
    (0xD8, 0xF6),
    (0xF8, 0x2FF),
    (0x370, 0x37D),
    (0x37F, 0x1FFF),
    (0x200C, 0x200D),
    (0x2070, 0x218F),
    (0x2C00, 0x2FEF),
    (0x3001, 0xD7FF),
    (0xF900, 0xFDCF),
    (0xFDF0, 0xFFFD),
    (0x10000, 0xEFFFF),
];

/// XML 1.0 (fifth edition), production 4a, less production 4.
const NAME_MORE: [(u32, u32); 5] = [
    (0x2D, 0x2E),
    (0x30, 0x39),
    (0xB7, 0xB7),
    (0x300, 0x36F),
    (0x203F, 0x2040),
];

/// The general categories of Appendix G, Section G.4.2.4.
const CATEGORIES: [&str; 37] = [
    "L", "Lu", "Ll", "Lt", "Lm", "Lo", "M", "Mn", "Mc", "Me", "N", "Nd", "Nl", "No", "P", "Pc",
    "Pd", "Ps", "Pe", "Pi", "Pf", "Po", "Z", "Zs", "Zl", "Zp", "S", "Sm", "Sc", "Sk", "So", "C",
    "Cc", "Cf", "Co", "Cn", "Cs",
];

/// A general category, from the Unicode tables of `regex-syntax`.
fn category(name: &str) -> Option<CharSet> {
    use regex_syntax::hir::{Class, HirKind};
    let hir = regex_syntax::parse(&format!(r"\p{{{name}}}")).ok()?;
    match hir.kind() {
        HirKind::Class(Class::Unicode(c)) => Some(CharSet::from_ranges(
            c.ranges()
                .iter()
                .map(|r| (r.start() as u32, r.end() as u32))
                .collect(),
        )),
        _ => None,
    }
}

/// `charProp ::= IsCategory | IsBlock`. The pattern is read as `Other`, so
/// a block only needs a well-formed name.
fn property(name: &str) -> Result<CharSet, String> {
    if name == "Cs" {
        // Surrogates are no characters of a string.
        return Ok(CharSet::empty());
    }
    if CATEGORIES.contains(&name) {
        return category(name).ok_or_else(|| format!("no table for the category {name}"));
    }
    match name.strip_prefix("Is") {
        Some(b) if !b.is_empty() && b.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') => {
            Ok(CharSet::all())
        }
        _ => Err(format!("`{name}` is no category or block")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn same(p: &str) -> Re<CharSet> {
        match read_pattern(p) {
            Ok(Reading::Same(re)) => re,
            other => panic!("{p}: {other:?}"),
        }
    }

    fn set(re: &Re<CharSet>) -> &CharSet {
        match re {
            Re::Leaf(s) => s,
            Re::Cat(v) if v.len() == 1 => set(&v[0]),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn character_sets_stay_inside_xml_char() {
        let s = CharSet::range(0, 0x20);
        assert_eq!(s.0, vec![(0x9, 0xA), (0xD, 0xD), (0x20, 0x20)]);
        assert_eq!(CharSet::all().len(), 1_112_033);
        assert_eq!(CharSet::of('b').complement().len(), 1_112_032);
        assert!(
            CharSet::range(0x61, 0x7A)
                .minus(&CharSet::of('m'))
                .contains('n')
        );
        assert!(
            !CharSet::range(0x61, 0x7A)
                .minus(&CharSet::of('m'))
                .contains('m')
        );
        assert_eq!(CharSet::range(0x61, 0x63).nth(2), Some('c'));
    }

    #[test]
    fn caret_and_dollar_are_ordinary_and_the_pattern_is_anchored() {
        let Re::Cat(v) = same("^a$") else { panic!() };
        assert_eq!(v.len(), 3);
        assert_eq!(set(&v[0]), &CharSet::of('^'));
        assert_eq!(set(&v[2]), &CharSet::of('$'));
    }

    #[test]
    fn quantifiers_read_their_bounds() {
        assert_eq!(
            same("a{2,3}"),
            Re::Cat(vec![Re::Repeat(
                Box::new(Re::Leaf(CharSet::of('a'))),
                2,
                Some(3)
            )])
        );
        assert_eq!(
            same("a{2,}"),
            Re::Cat(vec![Re::Repeat(
                Box::new(Re::Leaf(CharSet::of('a'))),
                2,
                None
            )])
        );
        assert_eq!(
            same("a?"),
            Re::Cat(vec![Re::Repeat(
                Box::new(Re::Leaf(CharSet::of('a'))),
                0,
                Some(1)
            )])
        );
        assert!(read_pattern("a{3,2}").is_err());
        assert!(read_pattern("a{,2}").is_err());
        assert!(read_pattern("(a").is_err());
        assert!(read_pattern("a)").is_err());
        assert!(read_pattern("*a").is_err());
        assert!(read_pattern("[]").is_err());
        assert!(read_pattern("\\q").is_err());
    }

    #[test]
    fn classes_ranges_and_negation() {
        let s = set(&same("[a-c-]")).clone();
        assert_eq!(s, CharSet::from_ranges(vec![(0x61, 0x63), (0x2D, 0x2D)]));
        // brics negates within the units, which hold the surrogates, so the
        // two readings part on the characters outside the plane.
        let Ok(Reading::Atoms {
            up,
            lo,
            astral: true,
        }) = read_pattern("[^a-c]")
        else {
            panic!()
        };
        assert!(
            set(&up).contains('z')
                && !set(&up).contains('b')
                && set(&up).contains('\n')
                && set(&up).contains('\u{1F600}')
        );
        assert!(set(&lo).contains('z') && !set(&lo).contains('\u{1F600}'));
        assert!(read_pattern("[c-a]").is_err());
    }

    #[test]
    fn a_range_across_the_surrogates_lets_brics_match_a_character_outside_the_plane() {
        let Ok(Reading::Atoms {
            up,
            lo,
            astral: true,
        }) = read_pattern("[ -\u{FFFD}]")
        else {
            panic!()
        };
        assert_eq!(up, lo);
        assert!(set(&up).contains('a') && !set(&up).contains('\u{1F600}'));
        assert!(matches!(read_pattern("[ -\u{D7FF}]"), Ok(Reading::Same(_))));
    }

    #[test]
    fn single_character_escapes_are_the_same_in_both_readings_except_n_r_t() {
        assert_eq!(set(&same("\\.")), &CharSet::of('.'));
        assert_eq!(set(&same("\\-")), &CharSet::of('-'));
        let Ok(Reading::Atoms {
            up,
            lo,
            astral: false,
        }) = read_pattern("\\n")
        else {
            panic!()
        };
        assert_eq!(
            set(&up),
            &CharSet::from_ranges(vec![(0xA, 0xA), (0x6E, 0x6E)])
        );
        assert!(set(&lo).is_empty());
    }

    #[test]
    fn multi_character_escapes_and_the_dot_are_read_both_ways() {
        let Ok(Reading::Atoms {
            up,
            lo,
            astral: false,
        }) = read_pattern("\\d")
        else {
            panic!()
        };
        assert!(set(&up).contains('5') && set(&up).contains('d') && set(&up).contains('\u{663}'));
        assert!(set(&lo).is_empty());
        let Ok(Reading::Atoms {
            up,
            lo,
            astral: true,
        }) = read_pattern(".")
        else {
            panic!()
        };
        assert!(set(&up).contains('\n') && set(&up).contains('\u{1F600}'));
        assert!(
            !set(&lo).contains('\n') && set(&lo).contains('a') && !set(&lo).contains('\u{1F600}')
        );
        let Ok(Reading::Atoms { up, .. }) = read_pattern("\\w") else {
            panic!()
        };
        assert!(set(&up).contains('é') && !set(&up).contains(' '));
        let Ok(Reading::Atoms { up, .. }) = read_pattern("\\s") else {
            panic!()
        };
        assert!(set(&up).contains('\t') && set(&up).contains('s'));
    }

    #[test]
    fn what_brics_reads_another_way_is_other() {
        for p in [
            "a&b",
            "~a",
            "@",
            "#",
            "<1-2>",
            "\"a\"",
            "[a-z-[aeiou]]",
            "\\p{Lu}",
            "\u{1F600}",
            "[\u{1F600}]",
        ] {
            assert_eq!(read_pattern(p), Ok(Reading::Other), "{p}");
        }
        assert!(read_pattern("\\p{Xx}").is_err());
        assert_eq!(read_pattern("\\p{IsBasicLatin}"), Ok(Reading::Other));
    }

    #[test]
    fn the_specification_reading_of_the_name_patterns() {
        let Re::Cat(v) = spec_pattern("[\\i-[:]][\\c-[:]]*").expect("a pattern") else {
            panic!()
        };
        let Re::Leaf(first) = &v[0] else { panic!() };
        assert!(
            first.contains('a')
                && first.contains('_')
                && !first.contains(':')
                && !first.contains('1')
        );
        let Re::Repeat(rest, 0, None) = &v[1] else {
            panic!()
        };
        let Re::Leaf(rest) = &**rest else { panic!() };
        assert!(
            rest.contains('1') && rest.contains('-') && !rest.contains(':') && !rest.contains(' ')
        );
    }
}
