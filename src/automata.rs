// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! Deterministic automata over sets of characters, for the strings of
//! `xsd:pattern` and of the datatypes XML Schema defines by a pattern
//! (XML Schema 1.1 Part 2, Appendix G). An automaton is complete (the edges
//! of each state partition XML `Char`), minimal, and numbered in a fixed
//! order, so two automata of one language are equal. Every constructor that
//! can grow takes a state allowance and gives `None` past it.

use crate::xsd_regex::{CharSet, Re};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

/// A count past every finite one.
pub const INF: u128 = u128::MAX;

/// States an automaton may have; past it a reading gives up.
pub const STATES: usize = 4096;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dfa {
    /// For each state, its edges, by character set; state 0 starts.
    pub edges: Vec<Vec<(CharSet, usize)>>,
    pub accept: Vec<bool>,
}

impl Dfa {
    /// The empty language.
    pub fn none() -> Dfa {
        Dfa {
            edges: vec![vec![(CharSet::all(), 0)]],
            accept: vec![false],
        }
    }

    /// Every string.
    pub fn all() -> Dfa {
        Dfa {
            edges: vec![vec![(CharSet::all(), 0)]],
            accept: vec![true],
        }
    }

    /// The one string `w`, or the empty language if `w` has a character
    /// outside XML `Char`.
    pub fn word(w: &str) -> Dfa {
        let chars: Vec<char> = w.chars().collect();
        if chars.iter().any(|&c| !CharSet::all().contains(c)) {
            return Dfa::none();
        }
        let dead = chars.len() + 1;
        let mut edges = Vec::new();
        for (i, &c) in chars.iter().enumerate() {
            edges.push(vec![
                (CharSet::of(c), i + 1),
                (CharSet::of(c).complement(), dead),
            ]);
        }
        edges.push(vec![(CharSet::all(), dead)]);
        edges.push(vec![(CharSet::all(), dead)]);
        let mut accept = vec![false; chars.len() + 2];
        accept[chars.len()] = true;
        Dfa { edges, accept }.minimise()
    }

    /// The strings whose length is at least `min` and at most `max`.
    pub fn lengths(min: u64, max: Option<u64>, limit: usize) -> Option<Dfa> {
        let top = max.unwrap_or(min);
        if top >= limit as u64 {
            return None;
        }
        let top = top as usize;
        let dead = top + 1;
        let mut edges = Vec::new();
        for i in 0..top {
            edges.push(vec![(CharSet::all(), i + 1)]);
        }
        edges.push(vec![(
            CharSet::all(),
            if max.is_none() { top } else { dead },
        )]);
        edges.push(vec![(CharSet::all(), dead)]);
        let accept = (0..=dead).map(|i| i >= min as usize && i <= top).collect();
        Some(Dfa { edges, accept }.minimise())
    }

    /// The language of a regular expression.
    pub fn from_re(re: &Re<CharSet>, limit: usize) -> Option<Dfa> {
        let mut nfa = Nfa {
            eps: vec![vec![], vec![]],
            edges: vec![vec![], vec![]],
            limit: limit * 4,
        };
        nfa.build(re, 0, 1)?;
        nfa.determinise(limit)
    }

    pub fn complement(&self) -> Dfa {
        Dfa {
            edges: self.edges.clone(),
            accept: self.accept.iter().map(|a| !a).collect(),
        }
    }

    /// The intersection (`and`) or the union of two languages.
    pub fn product(&self, o: &Dfa, and: bool, limit: usize) -> Option<Dfa> {
        let mut ids: HashMap<(usize, usize), usize> = HashMap::from([((0, 0), 0)]);
        let mut queue = VecDeque::from([(0usize, 0usize)]);
        let (mut edges, mut accept) = (Vec::new(), Vec::new());
        while let Some((p, q)) = queue.pop_front() {
            let mut out = Vec::new();
            for (c1, p2) in &self.edges[p] {
                for (c2, q2) in &o.edges[q] {
                    let c = c1.intersect(c2);
                    if c.is_empty() {
                        continue;
                    }
                    let next = ids.len();
                    let id = *ids.entry((*p2, *q2)).or_insert_with(|| {
                        queue.push_back((*p2, *q2));
                        next
                    });
                    out.push((c, id));
                }
            }
            if ids.len() > limit {
                return None;
            }
            edges.push(out);
            accept.push(if and {
                self.accept[p] && o.accept[q]
            } else {
                self.accept[p] || o.accept[q]
            });
        }
        Some(Dfa { edges, accept }.minimise())
    }

    pub fn is_empty(&self) -> bool {
        !self.accept.iter().any(|&a| a)
    }

    pub fn contains(&self, w: &str) -> bool {
        let mut s = 0;
        for c in w.chars() {
            match self.edges[s].iter().find(|(cs, _)| cs.contains(c)) {
                Some(&(_, t)) => s = t,
                None => return false,
            }
        }
        self.accept[s]
    }

    /// The states from which some string is accepted, found backwards from
    /// the accepting ones.
    fn live(&self) -> Vec<bool> {
        let mut back = vec![Vec::new(); self.accept.len()];
        for (s, row) in self.edges.iter().enumerate() {
            for (_, t) in row {
                back[*t].push(s);
            }
        }
        let mut live = self.accept.clone();
        let mut queue: VecDeque<usize> = (0..live.len()).filter(|&s| live[s]).collect();
        while let Some(t) = queue.pop_front() {
            for &s in &back[t] {
                if !live[s] {
                    live[s] = true;
                    queue.push_back(s);
                }
            }
        }
        live
    }

    /// How many strings, saturating at `INF`. A cycle through a live state
    /// gives infinitely many.
    pub fn count(&self) -> u128 {
        let live = self.live();
        if !live[0] {
            return 0;
        }
        // 0: unseen, 1: on the path, 2: done.
        let mut mark = vec![0u8; live.len()];
        let mut memo = vec![0u128; live.len()];
        fn visit(
            d: &Dfa,
            s: usize,
            live: &[bool],
            mark: &mut [u8],
            memo: &mut [u128],
        ) -> Option<u128> {
            match mark[s] {
                1 => return None,
                2 => return Some(memo[s]),
                _ => {}
            }
            mark[s] = 1;
            let mut n = d.accept[s] as u128;
            for (cs, t) in &d.edges[s] {
                if live[*t] {
                    let m = visit(d, *t, live, mark, memo)?;
                    n = n.saturating_add(cs.len().saturating_mul(m));
                }
            }
            mark[s] = 2;
            memo[s] = n;
            Some(n)
        }
        visit(self, 0, &live, &mut mark, &mut memo).unwrap_or(INF)
    }

    /// The first `k` strings, shortest first.
    pub fn words(&self, k: usize) -> Vec<String> {
        let live = self.live();
        let mut out = Vec::new();
        if !live[0] {
            return out;
        }
        let mut level: Vec<(usize, String)> = vec![(0, String::new())];
        while !level.is_empty() && out.len() < k {
            let mut next = Vec::new();
            for (s, w) in &level {
                if self.accept[*s] {
                    out.push(w.clone());
                    if out.len() == k {
                        return out;
                    }
                }
                for (cs, t) in &self.edges[*s] {
                    if !live[*t] {
                        continue;
                    }
                    let mut i = 0u128;
                    while next.len() < k
                        && let Some(c) = cs.nth(i)
                    {
                        let mut w2 = w.clone();
                        w2.push(c);
                        next.push((*t, w2));
                        i += 1;
                    }
                }
            }
            level = next;
        }
        out
    }

    /// For each state, its target on each atom of the edge sets: the
    /// coarsest partition of XML `Char` that no edge set cuts. Each state's
    /// edges partition `Char`, so it has one target per atom.
    fn atom_table(&self) -> Vec<Vec<u32>> {
        let n = self.accept.len();
        // The points where some edge set starts or stops; each segment
        // between two lies inside one edge set of every state, or outside
        // `Char` for all of them.
        let mut cuts: Vec<u32> = self
            .edges
            .iter()
            .flatten()
            .flat_map(|(cs, _)| cs.0.iter().flat_map(|&(a, b)| [a, b + 1]))
            .collect();
        cuts.sort_unstable();
        cuts.dedup();
        let segments = cuts.len().saturating_sub(1);
        let mut on = vec![vec![u32::MAX; n]; segments];
        for (s, row) in self.edges.iter().enumerate() {
            for (cs, t) in row {
                for &(a, b) in &cs.0 {
                    let (i, j) = (
                        cuts.partition_point(|&c| c < a),
                        cuts.partition_point(|&c| c <= b),
                    );
                    for col in &mut on[i..j] {
                        col[s] = *t as u32;
                    }
                }
            }
        }
        let mut atoms: HashMap<Vec<u32>, usize> = HashMap::new();
        for col in on {
            if col[0] != u32::MAX {
                let k = atoms.len();
                atoms.entry(col).or_insert(k);
            }
        }
        let mut cols: Vec<(usize, Vec<u32>)> = atoms.into_iter().map(|(c, k)| (k, c)).collect();
        cols.sort_unstable();
        (0..n)
            .map(|s| cols.iter().map(|(_, c)| c[s]).collect())
            .collect()
    }

    /// The minimal automaton of the same language, numbered breadth first
    /// from the start with each state's edges in character order. The
    /// classes are found by the partition refinement of Hopcroft (1971)
    /// over `atom_table`, in time `O(k n log n)` for `n` states and `k`
    /// atoms.
    fn minimise(&self) -> Dfa {
        let n = self.accept.len();
        let delta = self.atom_table();
        let k = delta[0].len();
        // inv[a][t]: the states that go to `t` on atom `a`.
        let mut inv = vec![vec![Vec::new(); n]; k];
        for (s, row) in delta.iter().enumerate() {
            for (a, &t) in row.iter().enumerate() {
                inv[a][t as usize].push(s);
            }
        }
        // The blocks are ranges of `elems`; `pos` is each state's place.
        let mut elems: Vec<usize> = (0..n).collect();
        elems.sort_by_key(|&s| !self.accept[s]);
        let mut pos = vec![0; n];
        for (i, &s) in elems.iter().enumerate() {
            pos[s] = i;
        }
        let f = self.accept.iter().filter(|&&a| a).count();
        let (mut start, mut end, mut block) = (Vec::new(), Vec::new(), vec![0; n]);
        for (lo, hi) in [(0, f), (f, n)] {
            if lo < hi {
                for &s in &elems[lo..hi] {
                    block[s] = start.len();
                }
                start.push(lo);
                end.push(hi);
            }
        }
        let mut waiting: Vec<usize> = (0..start.len()).collect();
        let mut queued = vec![true; start.len()];
        let mut marked = vec![0usize; start.len()];
        while let Some(w) = waiting.pop() {
            queued[w] = false;
            let splitter: Vec<usize> = elems[start[w]..end[w]].to_vec();
            for col in &inv {
                // Move each state that reaches the splitter to the front of
                // its block.
                let mut touched = Vec::new();
                for &t in &splitter {
                    for &s in &col[t] {
                        let b = block[s];
                        let to = start[b] + marked[b];
                        let other = elems[to];
                        elems.swap(pos[s], to);
                        pos[other] = pos[s];
                        pos[s] = to;
                        if marked[b] == 0 {
                            touched.push(b);
                        }
                        marked[b] += 1;
                    }
                }
                for b in touched {
                    let m = std::mem::take(&mut marked[b]);
                    if m == end[b] - start[b] {
                        continue;
                    }
                    // The marked front becomes a block of its own.
                    let nb = start.len();
                    start.push(start[b]);
                    end.push(start[b] + m);
                    start[b] += m;
                    for &s in &elems[start[nb]..end[nb]] {
                        block[s] = nb;
                    }
                    marked.push(0);
                    let smaller = if m <= end[b] - start[b] { nb } else { b };
                    queued.push(false);
                    let add = if queued[b] { nb } else { smaller };
                    if !queued[add] {
                        queued[add] = true;
                        waiting.push(add);
                    }
                }
            }
        }
        let class = block;
        let mut first = vec![usize::MAX; start.len()];
        for s in (0..n).rev() {
            first[class[s]] = s;
        }
        // Number the classes breadth first from the start.
        let mut order: HashMap<usize, usize> = HashMap::from([(class[0], 0)]);
        let mut rep: Vec<usize> = vec![0];
        let mut queue = VecDeque::from([0usize]);
        let mut edges: Vec<Vec<(CharSet, usize)>> = Vec::new();
        while let Some(s) = queue.pop_front() {
            let mut by: BTreeMap<usize, CharSet> = BTreeMap::new();
            for (cs, t) in &self.edges[s] {
                let e = by.entry(class[*t]).or_insert_with(CharSet::empty);
                *e = e.union(cs);
            }
            let mut out: Vec<(CharSet, usize)> = Vec::new();
            let mut targets: Vec<(CharSet, usize)> =
                by.into_iter().map(|(c, cs)| (cs, c)).collect();
            targets.sort();
            for (cs, c) in targets {
                let next = order.len();
                let id = *order.entry(c).or_insert_with(|| {
                    rep.push(first[c]);
                    queue.push_back(first[c]);
                    next
                });
                out.push((cs, id));
            }
            edges.push(out);
        }
        let accept = rep.iter().map(|&s| self.accept[s]).collect();
        Dfa { edges, accept }
    }
}

/// A nondeterministic automaton with empty moves, built by the construction
/// of Thompson (1968) with a fresh state for every loop. State 0 starts and
/// state 1 accepts.
struct Nfa {
    eps: Vec<Vec<usize>>,
    edges: Vec<Vec<(CharSet, usize)>>,
    limit: usize,
}

impl Nfa {
    fn state(&mut self) -> Option<usize> {
        if self.eps.len() >= self.limit {
            return None;
        }
        self.eps.push(Vec::new());
        self.edges.push(Vec::new());
        Some(self.eps.len() - 1)
    }

    /// Adds paths from `from` to `to` that spell the language of `re`.
    fn build(&mut self, re: &Re<CharSet>, from: usize, to: usize) -> Option<()> {
        match re {
            Re::Leaf(cs) => {
                if !cs.is_empty() {
                    self.edges[from].push((cs.clone(), to));
                }
            }
            Re::Cat(v) => {
                let mut cur = from;
                for (i, r) in v.iter().enumerate() {
                    let next = if i + 1 == v.len() { to } else { self.state()? };
                    self.build(r, cur, next)?;
                    cur = next;
                }
                if v.is_empty() {
                    self.eps[from].push(to);
                }
            }
            Re::Alt(v) => {
                for r in v {
                    let (a, b) = (self.state()?, self.state()?);
                    self.eps[from].push(a);
                    self.build(r, a, b)?;
                    self.eps[b].push(to);
                }
            }
            Re::Repeat(r, min, max) => {
                let mut cur = from;
                for _ in 0..*min {
                    let next = self.state()?;
                    self.build(r, cur, next)?;
                    cur = next;
                }
                match max {
                    None => {
                        let a = self.state()?;
                        self.eps[cur].push(a);
                        self.build(r, a, a)?;
                        self.eps[a].push(to);
                    }
                    Some(m) => {
                        for _ in *min..*m {
                            self.eps[cur].push(to);
                            let next = self.state()?;
                            self.build(r, cur, next)?;
                            cur = next;
                        }
                        self.eps[cur].push(to);
                    }
                }
            }
        }
        Some(())
    }

    fn closure(&self, set: BTreeSet<usize>) -> BTreeSet<usize> {
        let mut out = set.clone();
        let mut stack: Vec<usize> = set.into_iter().collect();
        while let Some(s) = stack.pop() {
            for &t in &self.eps[s] {
                if out.insert(t) {
                    stack.push(t);
                }
            }
        }
        out
    }

    /// The subset construction, with the edges of each subset split into the
    /// coarsest character sets that agree on every target.
    fn determinise(&self, limit: usize) -> Option<Dfa> {
        let start = self.closure(BTreeSet::from([0]));
        let mut ids: BTreeMap<BTreeSet<usize>, usize> = BTreeMap::from([(start.clone(), 0)]);
        let mut queue = VecDeque::from([start]);
        let (mut edges, mut accept) = (Vec::new(), Vec::new());
        while let Some(set) = queue.pop_front() {
            let mut blocks: Vec<(CharSet, BTreeSet<usize>)> =
                vec![(CharSet::all(), BTreeSet::new())];
            for &s in &set {
                for (cs, t) in &self.edges[s] {
                    let mut split = Vec::new();
                    for (b, ts) in blocks {
                        let (inside, outside) = (b.intersect(cs), b.minus(cs));
                        if !inside.is_empty() {
                            let mut ts2 = ts.clone();
                            ts2.insert(*t);
                            split.push((inside, ts2));
                        }
                        if !outside.is_empty() {
                            split.push((outside, ts));
                        }
                    }
                    blocks = split;
                }
            }
            let mut out = Vec::new();
            for (b, ts) in blocks {
                let target = self.closure(ts);
                let next = ids.len();
                let id = *ids.entry(target.clone()).or_insert_with(|| {
                    queue.push_back(target);
                    next
                });
                out.push((b, id));
            }
            if ids.len() > limit {
                return None;
            }
            edges.push(out);
            accept.push(set.contains(&1));
        }
        Some(Dfa { edges, accept }.minimise())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xsd_regex::{Reading, read_pattern, spec_pattern};

    fn dfa(p: &str) -> Dfa {
        let Ok(Reading::Same(re)) = read_pattern(p) else {
            panic!("{p}")
        };
        Dfa::from_re(&re, STATES).expect("within the allowance")
    }

    #[test]
    fn a_pattern_matches_whole_strings() {
        let d = dfa("a|b");
        assert!(d.contains("a") && d.contains("b") && !d.contains("ab") && !d.contains(""));
        assert_eq!(d.count(), 2);
        assert_eq!(d.words(5), vec!["a".to_string(), "b".to_string()]);
        assert!(!dfa("a").contains("ba"));
    }

    #[test]
    fn minimising_merges_equivalent_states() {
        // The automaton of each pattern with every state twice, the edges
        // of one copy leading into the other.
        for p in ["a|b", "([ab]{5})*", "(a|ab)(c|bcd)(d*)", "[a-z]{2,4}"] {
            let d = dfa(p);
            let n = d.accept.len();
            let mut edges = Vec::new();
            for half in 0..2 {
                for row in &d.edges {
                    edges.push(
                        row.iter()
                            .map(|(c, t)| (c.clone(), t + n * (1 - half)))
                            .collect(),
                    );
                }
            }
            let twice = Dfa {
                edges,
                accept: [d.accept.clone(), d.accept.clone()].concat(),
            };
            assert_eq!(twice.minimise(), d, "{p}");
        }
        // Lengths that are multiples of 61 and of 67: a cycle of 4087
        // states, which refining the partition round by round would take
        // thousands of rounds to separate.
        let both = dfa("([ab]{61})*")
            .product(&dfa("([ab]{67})*"), true, STATES)
            .unwrap();
        assert_eq!(both.accept.len(), 4088);
    }

    #[test]
    fn repeats_count_their_strings() {
        assert_eq!(dfa("a{2,3}").count(), 2);
        assert_eq!(dfa("[0-9]").count(), 10);
        assert_eq!(dfa("[0-9]{3}").count(), 1000);
        assert_eq!(dfa("a*").count(), INF);
        assert_eq!(dfa("").count(), 1);
        assert!(dfa("").contains(""));
        assert_eq!(dfa("a{0}").count(), 1);
        assert_eq!(
            dfa("(ab)+").words(2),
            vec!["ab".to_string(), "abab".to_string()]
        );
    }

    #[test]
    fn one_language_gives_one_automaton() {
        assert_eq!(dfa("a|a"), dfa("a"));
        assert_eq!(dfa("aa*"), dfa("a+"));
        assert_eq!(dfa("(a|b)*"), dfa("[ab]*"));
        assert_eq!(Dfa::word("ab"), dfa("ab"));
        let any = Dfa::from_re(&spec_pattern(".|\\n|\\r").unwrap(), STATES).unwrap();
        assert_eq!(Dfa::lengths(1, Some(1), STATES).unwrap(), any);
    }

    #[test]
    fn products_and_complements() {
        let both = dfa("[ab]+").product(&dfa("[bc]+"), true, STATES).unwrap();
        assert_eq!(both, dfa("b+"));
        let star_not_plus = dfa("a*")
            .product(&dfa("a+").complement(), true, STATES)
            .unwrap();
        assert_eq!(star_not_plus.count(), 1);
        assert!(star_not_plus.contains(""));
        let len = Dfa::lengths(0, Some(2), STATES).unwrap();
        assert_eq!(
            dfa("[0-9]{3}").product(&len, true, STATES).unwrap().count(),
            0
        );
        assert!(
            dfa("[0-9]{3}")
                .product(&len, true, STATES)
                .unwrap()
                .is_empty()
        );
        assert_eq!(Dfa::all().complement(), Dfa::none());
    }

    #[test]
    fn lengths_count_characters() {
        assert_eq!(Dfa::lengths(1, Some(1), STATES).unwrap().count(), 1_112_033);
        assert_eq!(
            Dfa::lengths(0, Some(0), STATES).unwrap().words(3),
            vec![String::new()]
        );
        assert_eq!(Dfa::lengths(2, None, STATES).unwrap().count(), INF);
        assert!(Dfa::lengths(0, Some(100_000), STATES).is_none());
    }

    #[test]
    fn the_allowance_stops_a_large_automaton() {
        let re = spec_pattern("[ab]*a[ab]{20}").unwrap();
        assert!(Dfa::from_re(&re, STATES).is_none());
        assert!(Dfa::from_re(&spec_pattern("a{5000}").unwrap(), STATES).is_none());
    }

    #[test]
    fn an_ncname_has_no_colon() {
        let d = Dfa::from_re(&spec_pattern("[\\i-[:]][\\c-[:]]*").unwrap(), STATES).unwrap();
        assert!(
            d.contains("a1")
                && d.contains("_x-y")
                && !d.contains("a:b")
                && !d.contains("1a")
                && !d.contains("")
        );
    }
}
