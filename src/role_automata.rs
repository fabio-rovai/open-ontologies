// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! The automata of the role inclusions, which the OWL 2 DL tableau
//! (`crate::tableaux`) reads property chains through.
//!
//! A role inclusion `S1 ∘ ... ∘ Sn ⊑ R` says that a path of `S1`, ..., `Sn`
//! edges relates its two ends by `R`. Horrocks, Kutz and Sattler (KR 2006)
//! build, for each role `R`, a finite automaton `B_R` that accepts exactly the
//! words of roles whose paths relate their ends by `R`, when the inclusions
//! are regular, and read `∀R.C` as `∀B_R(i).C` on the same node, `i` the
//! initial state. That label moves along an `S` edge from state `p` to state
//! `q` when the automaton has the transition `p --S--> q`, and puts `C` on its
//! node when its state is final. This module builds the automata. The rules
//! are in `Tableau::expand`.
//!
//! The construction is the paper's. One automaton with ε-transitions per
//! class of equivalent roles, from an initial state `i` to a final state `f`
//! with a transition on each role of the class. An inclusion `R ∘ R ⊑ R` adds
//! `f --ε--> i`. `R ∘ S2 ∘ ... ∘ Sn ⊑ R` adds a path of `S2`, ..., `Sn` from `f`
//! back to `f`, `S1 ∘ ... ∘ Sn-1 ∘ R ⊑ R` one from `i` back to `i`, and any
//! other `S1 ∘ ... ∘ Sn ⊑ R` one from `i` to `f`. A letter on a role that is
//! not simple is replaced by a copy of that role's own automaton, and so is a
//! told sub-role that is not simple. A simple letter stays a letter: the
//! tableau matches it against every edge on a role at or below it, through
//! `Tableau::successors`, so the sub-roles of a simple role need no state of
//! their own. The ε-transitions are then removed, and the states from which
//! no final state can be reached are dropped.
//!
//! The automata can need a number of states exponential in the depth of the
//! hierarchy, and Kazakov (KR 2008) shows that no other construction avoids
//! it: `R(i-1) ∘ R(i-1) ⊑ R(i)` for `i` up to `n` makes the automaton of
//! `R(n)` count `2^n` steps of `R0`. So the construction runs under a budget
//! (`Budget`). When an automaton would exceed it, or the inclusions are not
//! regular, nothing is built and the reason is returned (`Refusal`). The
//! tableau then leaves the chains out and lists them as not modelled.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};

/// How large the automata may be.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Budget {
    /// The most states one automaton may have, once its ε-transitions are
    /// removed. While it is built it may have four times as many.
    pub(crate) per_automaton: usize,
    /// The most states all the automata may have together.
    pub(crate) states_in_all: usize,
    /// The most transitions all the automata may have together.
    pub(crate) transitions_in_all: usize,
}

/// The budget the tableau uses. The chains `R(i-1) ∘ R(i-1) ⊑ R(i)` fit up to
/// `R(11)`, whose automaton has 4,096 states, and do not fit up to `R(12)`.
pub(crate) const BUDGET: Budget = Budget {
    per_automaton: 4_096,
    states_in_all: 65_536,
    transitions_in_all: 1_048_576,
};

/// Why no automaton was built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// No regular order exists for the inclusions (OWL 2 Structural
    /// Specification, Section 11.2), so the paths of a role need not form a
    /// regular language and no finite automaton need accept them.
    Irregular,
    /// An automaton, or all of them together, would exceed the budget.
    OverBudget,
}

impl Refusal {
    /// What `DlReasoner::constructs_not_modelled` lists beside the chains.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Refusal::Irregular => "an irregular property hierarchy",
            Refusal::OverBudget => "property chain automata over their state budget",
        }
    }
}

/// An automaton without ε-transitions. State 0 is the initial state.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Automaton {
    /// For each state, its transitions as `(role, next state)`, sorted.
    pub(crate) next: Vec<Vec<(u32, u32)>>,
    /// For each state, whether it is final.
    pub(crate) is_final: Vec<bool>,
}

/// What the construction reads. Every map and set in it is closed under
/// inverses, which `ProcessedTBox::new` sees to.
pub(crate) struct RoleBox<'a> {
    /// The told hierarchy: each role with its direct super-roles.
    pub(crate) direct: &'a HashMap<u32, HashSet<u32>>,
    /// The chains as `(members, head)`, each with two members or more, with
    /// the inverse of each (`with_inverses`).
    pub(crate) chains: &'a [(Vec<u32>, u32)],
    /// The transitive roles. `Trans(t)` is the inclusion `t ∘ t ⊑ t`.
    pub(crate) transitive: &'a HashSet<u32>,
    /// The roles an automaton is wanted for: every role at or above the head
    /// of a chain.
    pub(crate) wanted: &'a HashSet<u32>,
}

/// The automata, and the automaton of each wanted role. Equivalent roles
/// share one.
#[derive(Debug, Default)]
pub(crate) struct Built {
    pub(crate) automata: Vec<Automaton>,
    pub(crate) of_role: HashMap<u32, u32>,
}

/// The chains together with the inverse of each: `S1 ∘ ... ∘ Sn ⊑ R` gives
/// `Sn⁻ ∘ ... ∘ S1⁻ ⊑ R⁻`, since a path read backwards is a path of the
/// inverses. Sorted, without repeats. A role missing from `inverse` is read
/// as its own inverse.
pub(crate) fn with_inverses(
    chains: &[(Vec<u32>, u32)],
    inverse: &HashMap<u32, u32>,
) -> Vec<(Vec<u32>, u32)> {
    let inv = |r: u32| inverse.get(&r).copied().unwrap_or(r);
    let mut out = Vec::with_capacity(chains.len() * 2);
    for (w, h) in chains {
        out.push((w.clone(), *h));
        out.push((w.iter().rev().map(|&r| inv(r)).collect(), inv(*h)));
    }
    out.sort();
    out.dedup();
    out
}

/// Build the automaton of every wanted role, or say why none can be built.
pub(crate) fn build(rb: &RoleBox<'_>, budget: Budget) -> Result<Built, Refusal> {
    let mut b = Builder::new(rb, budget);
    let mut wanted: Vec<u32> = rb.wanted.iter().copied().collect();
    wanted.sort_unstable();
    let mut built = Built::default();
    let mut of_class: HashMap<u32, u32> = HashMap::new();
    let (mut states, mut transitions) = (0usize, 0usize);
    for r in wanted {
        let k = b.class_of(r);
        if let Some(&i) = of_class.get(&k) {
            built.of_role.insert(r, i);
            continue;
        }
        let nfa = b.nfa(k)?;
        let a = eliminate(&nfa);
        states += a.next.len();
        transitions += a.next.iter().map(Vec::len).sum::<usize>();
        if a.next.len() > budget.per_automaton
            || states > budget.states_in_all
            || transitions > budget.transitions_in_all
        {
            return Err(Refusal::OverBudget);
        }
        let i = built.automata.len() as u32;
        built.automata.push(a);
        of_class.insert(k, i);
        built.of_role.insert(r, i);
    }
    Ok(built)
}

/// An automaton with ε-transitions, under construction. State 0 is initial,
/// state 1 final, and a `None` letter is ε.
#[derive(Clone, Debug)]
struct Nfa {
    states: u32,
    moves: Vec<(u32, Option<u32>, u32)>,
}

impl Nfa {
    fn fresh(&mut self) -> u32 {
        self.states += 1;
        self.states - 1
    }
}

struct Builder {
    budget: Budget,
    /// Each role with every role at or above it, itself included.
    up: HashMap<u32, BTreeSet<u32>>,
    /// Each role's class: the least role equivalent to it.
    class: HashMap<u32, u32>,
    /// Every inclusion: the chains, and `t ∘ t ⊑ t` for each transitive `t`.
    rias: Vec<(Vec<u32>, u32)>,
    /// The roles that are not simple: those at or above the head of an
    /// inclusion.
    complex: HashSet<u32>,
    /// The ε-automaton of each class built so far.
    done: HashMap<u32, Nfa>,
    /// The classes being built. Meeting one of them again is a cycle, so no
    /// regular order exists.
    building: Vec<u32>,
}

impl Builder {
    fn new(rb: &RoleBox<'_>, budget: Budget) -> Self {
        let mut roles: BTreeSet<u32> = BTreeSet::new();
        for (&s, sups) in rb.direct {
            roles.insert(s);
            roles.extend(sups.iter().copied());
        }
        for (w, h) in rb.chains {
            roles.extend(w.iter().copied());
            roles.insert(*h);
        }
        roles.extend(rb.transitive.iter().copied());
        roles.extend(rb.wanted.iter().copied());
        let mut up: HashMap<u32, BTreeSet<u32>> = HashMap::new();
        for &r in &roles {
            let mut seen = BTreeSet::from([r]);
            let mut stack = vec![r];
            while let Some(x) = stack.pop() {
                for &y in rb.direct.get(&x).into_iter().flatten() {
                    if seen.insert(y) {
                        stack.push(y);
                    }
                }
            }
            up.insert(r, seen);
        }
        let class: HashMap<u32, u32> = roles
            .iter()
            .map(|&r| {
                let c = up[&r]
                    .iter()
                    .copied()
                    .filter(|s| up.get(s).is_some_and(|above| above.contains(&r)))
                    .min()
                    .unwrap_or(r);
                (r, c)
            })
            .collect();
        let mut rias: Vec<(Vec<u32>, u32)> = rb.chains.to_vec();
        let mut transitive: Vec<u32> = rb.transitive.iter().copied().collect();
        transitive.sort_unstable();
        rias.extend(transitive.into_iter().map(|t| (vec![t, t], t)));
        rias.sort();
        rias.dedup();
        let complex: HashSet<u32> = roles
            .iter()
            .copied()
            .filter(|r| rias.iter().any(|(_, h)| up[h].contains(r)))
            .collect();
        Builder {
            budget,
            up,
            class,
            rias,
            complex,
            done: HashMap::new(),
            building: Vec::new(),
        }
    }

    fn class_of(&self, r: u32) -> u32 {
        self.class.get(&r).copied().unwrap_or(r)
    }

    /// The ε-automaton of class `k`.
    fn nfa(&mut self, k: u32) -> Result<Nfa, Refusal> {
        if let Some(n) = self.done.get(&k) {
            return Ok(n.clone());
        }
        if self.building.contains(&k) {
            return Err(Refusal::Irregular);
        }
        self.building.push(k);
        let mut n = Nfa {
            states: 2,
            moves: Vec::new(),
        };
        let mut members: Vec<u32> = self
            .class
            .iter()
            .filter(|&(_, &c)| c == k)
            .map(|(&r, _)| r)
            .collect();
        members.sort_unstable();
        if members.is_empty() {
            members.push(k);
        }
        for &r in &members {
            n.moves.push((0, Some(r), 1));
        }
        // A told sub-role in another class that is not simple brings paths of
        // its own. A simple one is matched by the class's letters.
        let mut subs: Vec<u32> = self
            .up
            .iter()
            .filter(|&(&s, above)| {
                self.class_of(s) != k
                    && self.complex.contains(&s)
                    && members.iter().any(|m| above.contains(m))
            })
            .map(|(&s, _)| s)
            .collect();
        subs.sort_unstable();
        for s in subs {
            self.letter(&mut n, 0, s, 1)?;
        }
        let rias: Vec<Vec<u32>> = self
            .rias
            .iter()
            .filter(|(_, h)| self.class_of(*h) == k)
            .map(|(w, _)| w.clone())
            .collect();
        for w in rias {
            let last = w.len() - 1;
            if w[1..last].iter().any(|&x| self.class_of(x) == k) {
                return Err(Refusal::Irregular);
            }
            let (path, from, to): (&[u32], u32, u32) =
                match (self.class_of(w[0]) == k, self.class_of(w[last]) == k) {
                    (true, true) if w.len() == 2 => {
                        n.moves.push((1, None, 0));
                        continue;
                    }
                    (true, true) => return Err(Refusal::Irregular),
                    (true, false) => (&w[1..], 1, 1),
                    (false, true) => (&w[..last], 0, 0),
                    (false, false) => (&w[..], 0, 1),
                };
            let mut p = n.fresh();
            n.moves.push((from, None, p));
            for &x in path {
                let q = n.fresh();
                self.letter(&mut n, p, x, q)?;
                p = q;
            }
            n.moves.push((p, None, to));
            self.check(&n)?;
        }
        self.building.pop();
        self.done.insert(k, n.clone());
        Ok(n)
    }

    /// A transition `p --s--> q` in `n`: a letter when `s` is simple, a copy
    /// of `s`'s own automaton otherwise.
    fn letter(&mut self, n: &mut Nfa, p: u32, s: u32, q: u32) -> Result<(), Refusal> {
        if !self.complex.contains(&s) {
            n.moves.push((p, Some(s), q));
            return Ok(());
        }
        let sub = self.nfa(self.class_of(s))?;
        let off = n.states;
        n.states += sub.states;
        n.moves.push((p, None, off));
        n.moves.push((off + 1, None, q));
        n.moves
            .extend(sub.moves.iter().map(|&(a, l, b)| (off + a, l, off + b)));
        self.check(n)
    }

    fn check(&self, n: &Nfa) -> Result<(), Refusal> {
        if n.states as usize > 4 * self.budget.per_automaton
            || n.moves.len() > self.budget.transitions_in_all
        {
            return Err(Refusal::OverBudget);
        }
        Ok(())
    }
}

/// `n` without ε-transitions: the states a word can be in are the initial
/// state and the targets of letters, each with the letters of every state its
/// ε-transitions reach, and final when they reach the final state. Then the
/// states that reach no final state are dropped.
fn eliminate(n: &Nfa) -> Automaton {
    let size = n.states as usize;
    let mut eps: Vec<Vec<u32>> = vec![Vec::new(); size];
    let mut moves: Vec<Vec<(u32, u32)>> = vec![Vec::new(); size];
    for &(a, l, b) in &n.moves {
        match l {
            None => eps[a as usize].push(b),
            Some(r) => moves[a as usize].push((r, b)),
        }
    }
    let mut keep: Vec<u32> = vec![0];
    let mut index: HashMap<u32, u32> = HashMap::from([(0, 0)]);
    let mut next: Vec<Vec<(u32, u32)>> = Vec::new();
    let mut is_final: Vec<bool> = Vec::new();
    let mut i = 0;
    while i < keep.len() {
        let mut seen: HashSet<u32> = HashSet::from([keep[i]]);
        let mut stack = vec![keep[i]];
        while let Some(x) = stack.pop() {
            for &y in &eps[x as usize] {
                if seen.insert(y) {
                    stack.push(y);
                }
            }
        }
        is_final.push(seen.contains(&1));
        let mut out: BTreeSet<(u32, u32)> = BTreeSet::new();
        let mut reached: Vec<u32> = seen.into_iter().collect();
        reached.sort_unstable();
        for x in reached {
            for &(r, b) in &moves[x as usize] {
                let j = match index.get(&b) {
                    Some(&j) => j,
                    None => {
                        keep.push(b);
                        let j = (keep.len() - 1) as u32;
                        index.insert(b, j);
                        j
                    }
                };
                out.insert((r, j));
            }
        }
        next.push(out.into_iter().collect());
        i += 1;
    }
    trim(Automaton { next, is_final })
}

/// `a` without the states from which no final state can be reached. State 0
/// stays, since a role of the class takes it to a final state.
fn trim(a: Automaton) -> Automaton {
    let n = a.next.len();
    let mut back: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (p, out) in a.next.iter().enumerate() {
        for &(_, q) in out {
            back[q as usize].push(p);
        }
    }
    let mut live = a.is_final.clone();
    let mut queue: VecDeque<usize> = (0..n).filter(|&p| live[p]).collect();
    while let Some(q) = queue.pop_front() {
        for &p in &back[q] {
            if !live[p] {
                live[p] = true;
                queue.push_back(p);
            }
        }
    }
    let mut index = vec![u32::MAX; n];
    let mut m = 0u32;
    for p in 0..n {
        if live[p] {
            index[p] = m;
            m += 1;
        }
    }
    let kept: Vec<usize> = (0..n).filter(|&p| live[p]).collect();
    Automaton {
        next: kept
            .iter()
            .map(|&p| {
                a.next[p]
                    .iter()
                    .filter(|&&(_, q)| live[q as usize])
                    .map(|&(r, q)| (r, index[q as usize]))
                    .collect()
            })
            .collect(),
        is_final: kept.iter().map(|&p| a.is_final[p]).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Roles are small numbers here, and the inverse of `r` is `r + 100`.
    fn inv(r: u32) -> u32 {
        if r >= 100 { r - 100 } else { r + 100 }
    }

    struct Case {
        direct: HashMap<u32, HashSet<u32>>,
        chains: Vec<(Vec<u32>, u32)>,
        transitive: HashSet<u32>,
    }

    /// A role box closed under inverses, the way `ProcessedTBox::new` closes
    /// it.
    fn case(subs: &[(u32, u32)], chains: &[(&[u32], u32)], transitive: &[u32]) -> Case {
        let mut direct: HashMap<u32, HashSet<u32>> = HashMap::new();
        for &(a, b) in subs {
            direct.entry(a).or_default().insert(b);
            direct.entry(inv(a)).or_default().insert(inv(b));
        }
        let mut inverse: HashMap<u32, u32> = HashMap::new();
        for (w, h) in chains {
            for &r in w.iter().chain([h]) {
                inverse.insert(r, inv(r));
                inverse.insert(inv(r), r);
            }
        }
        let chains: Vec<(Vec<u32>, u32)> = chains.iter().map(|(w, h)| (w.to_vec(), *h)).collect();
        Case {
            direct,
            chains: with_inverses(&chains, &inverse),
            transitive: transitive.iter().flat_map(|&t| [t, inv(t)]).collect(),
        }
    }

    /// Each role with every role at or above it.
    fn up(c: &Case, r: u32) -> BTreeSet<u32> {
        let mut seen = BTreeSet::from([r]);
        let mut stack = vec![r];
        while let Some(x) = stack.pop() {
            for &y in c.direct.get(&x).into_iter().flatten() {
                if seen.insert(y) {
                    stack.push(y);
                }
            }
        }
        seen
    }

    /// Every role at or above the head of a chain, as `ProcessedTBox::new`
    /// computes `chain_roles`.
    fn wanted(c: &Case) -> HashSet<u32> {
        c.chains.iter().flat_map(|(_, h)| up(c, *h)).collect()
    }

    fn run(c: &Case, budget: Budget) -> Result<Built, Refusal> {
        let w = wanted(c);
        build(
            &RoleBox {
                direct: &c.direct,
                chains: &c.chains,
                transitive: &c.transitive,
                wanted: &w,
            },
            budget,
        )
    }

    const BIG: Budget = Budget {
        per_automaton: 1 << 20,
        states_in_all: 1 << 22,
        transitions_in_all: 1 << 24,
    };

    /// Whether the automaton of `role` accepts a path with these edges, a
    /// letter matching an edge on a role at or below it, as
    /// `Tableau::successors` reads one.
    fn accepts(c: &Case, b: &Built, role: u32, edges: &[u32]) -> bool {
        let a = &b.automata[b.of_role[&role] as usize];
        let mut now: BTreeSet<u32> = BTreeSet::from([0]);
        for &e in edges {
            let above = up(c, e);
            now = now
                .iter()
                .flat_map(|&p| {
                    a.next[p as usize]
                        .iter()
                        .filter(|(l, _)| above.contains(l))
                        .map(|&(_, q)| q)
                })
                .collect();
        }
        now.iter().any(|&p| a.is_final[p as usize])
    }

    #[test]
    fn a_chain_and_its_inverse_have_their_own_order() {
        let c = case(&[], &[(&[1, 2], 3)], &[]);
        let b = run(&c, BIG).unwrap();
        assert!(accepts(&c, &b, 3, &[1, 2]));
        assert!(accepts(&c, &b, 3, &[3]));
        assert!(!accepts(&c, &b, 3, &[2, 1]));
        assert!(accepts(&c, &b, 103, &[102, 101]));
        assert!(!accepts(&c, &b, 103, &[101, 102]));
    }

    #[test]
    fn a_chain_led_or_ended_by_its_head_repeats() {
        let c = case(&[], &[(&[3, 2], 3)], &[]);
        let b = run(&c, BIG).unwrap();
        assert!(accepts(&c, &b, 3, &[3, 2, 2, 2]));
        assert!(!accepts(&c, &b, 3, &[2, 3]));
        let c = case(&[], &[(&[2, 3], 3)], &[]);
        let b = run(&c, BIG).unwrap();
        assert!(accepts(&c, &b, 3, &[2, 2, 2, 3]));
        assert!(!accepts(&c, &b, 3, &[3, 2]));
    }

    #[test]
    fn a_transitive_member_and_a_transitive_head_repeat() {
        let c = case(&[], &[(&[1, 2], 3)], &[2]);
        let b = run(&c, BIG).unwrap();
        assert!(accepts(&c, &b, 3, &[1, 2, 2, 2]));
        assert!(!accepts(&c, &b, 3, &[1, 1, 2]));
        let c = case(&[], &[(&[1, 2], 3)], &[3]);
        let b = run(&c, BIG).unwrap();
        assert!(accepts(&c, &b, 3, &[1, 2, 1, 2]));
        assert!(!accepts(&c, &b, 3, &[1, 2, 1]));
    }

    /// `s2 ⊑ s` with `s2` transitive makes `s` not simple, so the letter `s`
    /// in `r ∘ s ⊑ t` is a copy of `s`'s automaton, loop included.
    #[test]
    fn a_letter_that_is_not_simple_is_a_copy_of_its_automaton() {
        let c = case(&[(4, 2)], &[(&[1, 2], 3)], &[4]);
        let b = run(&c, BIG).unwrap();
        assert!(accepts(&c, &b, 3, &[1, 4, 4, 4]));
        assert!(!accepts(&c, &b, 3, &[1, 2, 2]));
    }

    /// A simple sub-role is matched by its super-role's letter and needs no
    /// state.
    #[test]
    fn a_simple_sub_role_has_no_letter_of_its_own() {
        let c = case(&[(4, 1), (5, 3)], &[(&[1, 2], 3)], &[]);
        let b = run(&c, BIG).unwrap();
        assert!(accepts(&c, &b, 3, &[4, 2]));
        assert!(accepts(&c, &b, 3, &[5]));
        let a = &b.automata[b.of_role[&3] as usize];
        assert!(
            a.next.iter().flatten().all(|&(l, _)| l != 4 && l != 5),
            "{a:?}"
        );
    }

    /// `t ⊑ u` and `q ⊑ u` with `q` transitive: `u`'s automaton carries the
    /// chain and the transitivity both, so the tableau needs no ∀+ rule for
    /// `u`.
    #[test]
    fn a_super_role_of_a_head_keeps_the_transitivity_of_its_other_sub_roles() {
        let c = case(&[(3, 6), (7, 6)], &[(&[1, 2], 3)], &[7]);
        let b = run(&c, BIG).unwrap();
        assert!(accepts(&c, &b, 6, &[1, 2]));
        assert!(accepts(&c, &b, 6, &[7, 7, 7]));
        assert!(!accepts(&c, &b, 6, &[1, 7]));
    }

    #[test]
    fn equivalent_roles_share_an_automaton() {
        let c = case(&[(3, 8), (8, 3)], &[(&[1, 2], 3)], &[]);
        let b = run(&c, BIG).unwrap();
        assert_eq!(b.of_role[&3], b.of_role[&8]);
        assert!(accepts(&c, &b, 8, &[1, 2]));
    }

    fn doubling(n: u32) -> Case {
        let chains: Vec<(Vec<u32>, u32)> = (1..=n).map(|i| (vec![i - 1, i - 1], i)).collect();
        let refs: Vec<(&[u32], u32)> = chains.iter().map(|(w, h)| (w.as_slice(), *h)).collect();
        case(&[], &refs, &[])
    }

    /// `R(i-1) ∘ R(i-1) ⊑ R(i)`: the `R0` paths of `R(n)` are those of length
    /// `2^n`, and the automaton built here for `R(n)` has `2^(n+1)` states.
    /// Kazakov (KR 2008) shows that no construction avoids the growth.
    #[test]
    fn the_doubling_chains_count_their_steps() {
        for n in 1..=5u32 {
            let c = doubling(n);
            let b = run(&c, BIG).unwrap();
            let lengths: Vec<usize> = (0..=(1usize << n) + 2)
                .filter(|&k| accepts(&c, &b, n, &vec![0; k]))
                .collect();
            assert_eq!(lengths, vec![1usize << n], "R{n}");
            assert_eq!(
                b.automata[b.of_role[&n] as usize].next.len(),
                1 << (n + 1),
                "R{n}"
            );
        }
    }

    /// Doubling up to `R3` makes automata of 4, 8 and 16 states for `R1` to
    /// `R3`, and as many for their inverses: 56 in all.
    #[test]
    fn the_budget_bounds_each_automaton_and_all_of_them() {
        let c = doubling(3);
        let with = |per, all| Budget {
            per_automaton: per,
            states_in_all: all,
            transitions_in_all: 1 << 20,
        };
        assert!(run(&c, with(16, 56)).is_ok());
        assert_eq!(run(&c, with(15, 1 << 20)).unwrap_err(), Refusal::OverBudget);
        assert_eq!(run(&c, with(16, 55)).unwrap_err(), Refusal::OverBudget);
        assert_eq!(run(&doubling(12), BUDGET).unwrap_err(), Refusal::OverBudget);
        assert!(run(&doubling(11), BUDGET).is_ok());
    }

    #[test]
    fn an_irregular_hierarchy_is_refused() {
        for chains in [
            vec![(vec![2, 1], 1), (vec![1, 2], 2)],
            vec![(vec![1, 2, 1], 1)],
            vec![(vec![2, 1, 2], 1)],
            vec![(vec![101, 2], 1)],
        ] {
            let refs: Vec<(&[u32], u32)> = chains.iter().map(|(w, h)| (w.as_slice(), *h)).collect();
            assert_eq!(
                run(&case(&[], &refs, &[]), BIG).unwrap_err(),
                Refusal::Irregular,
                "{chains:?}"
            );
        }
        // A chain whose head is below one of its own members.
        assert_eq!(
            run(&case(&[(1, 3)], &[(&[2, 3], 1)], &[]), BIG).unwrap_err(),
            Refusal::Irregular
        );
        // Allowed: the head first, `t ∘ t ⊑ t`, and a chain into the head.
        assert!(
            run(
                &case(&[], &[(&[1, 2], 1), (&[3, 3], 3), (&[2, 3], 1)], &[]),
                BIG
            )
            .is_ok()
        );
    }

    /// The inclusions read directly: whether a path with these edges relates
    /// its ends by `r`.
    fn derives(c: &Case, rias: &[(Vec<u32>, u32)], edges: &[u32], r: u32) -> bool {
        if edges.len() == 1 && up(c, edges[0]).contains(&r) {
            return true;
        }
        rias.iter().any(|(w, h)| {
            w.len() <= edges.len() && up(c, *h).contains(&r) && splits(c, rias, edges, w)
        })
    }

    fn splits(c: &Case, rias: &[(Vec<u32>, u32)], edges: &[u32], w: &[u32]) -> bool {
        match w.split_first() {
            None => edges.is_empty(),
            Some((&first, rest)) => (1..=edges.len().saturating_sub(rest.len())).any(|i| {
                derives(c, rias, &edges[..i], first) && splits(c, rias, &edges[i..], rest)
            }),
        }
    }

    /// On random regular hierarchies, the automaton of every wanted role
    /// accepts a path of up to three edges exactly when the inclusions
    /// derive it. The generator is a fixed linear congruential one, so the
    /// hierarchies are the same on every run.
    #[test]
    fn the_automata_accept_exactly_the_paths_the_inclusions_derive() {
        let mut seed: u64 = 12345;
        let mut next = |m: u64| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) % m
        };
        let (mut checked, mut regular) = (0usize, 0usize);
        for _ in 0..150 {
            let n = 2 + next(3) as u32;
            let mut subs: Vec<(u32, u32)> = Vec::new();
            for i in 0..n {
                for j in i + 1..n {
                    if next(4) == 0 {
                        subs.push((i, j));
                    }
                }
            }
            let mut chains: Vec<(Vec<u32>, u32)> = Vec::new();
            for _ in 0..1 + next(3) {
                let k = 1 + next(u64::from(n - 1)) as u32;
                let len = 2 + next(2) as usize;
                let mut w: Vec<u32> = (0..len)
                    .map(|_| {
                        let r = next(u64::from(k)) as u32;
                        if next(4) == 0 { inv(r) } else { r }
                    })
                    .collect();
                match next(4) {
                    0 => w[0] = k,
                    1 => w[len - 1] = k,
                    2 => w = vec![k, k],
                    _ => {}
                }
                chains.push((w, k));
            }
            let transitive: Vec<u32> = (0..n).filter(|_| next(5) == 0).collect();
            let refs: Vec<(&[u32], u32)> = chains.iter().map(|(w, h)| (w.as_slice(), *h)).collect();
            let c = case(&subs, &refs, &transitive);
            let Ok(b) = run(&c, BIG) else { continue };
            regular += 1;
            let mut rias = c.chains.clone();
            rias.extend(c.transitive.iter().map(|&t| (vec![t, t], t)));
            let letters: Vec<u32> = (0..n).flat_map(|r| [r, inv(r)]).collect();
            let mut words: Vec<Vec<u32>> = letters.iter().map(|&l| vec![l]).collect();
            for _ in 0..2 {
                let longer: Vec<Vec<u32>> = words
                    .iter()
                    .filter(|w| w.len() == words.last().unwrap().len())
                    .flat_map(|w| letters.iter().map(move |&l| [w.clone(), vec![l]].concat()))
                    .collect();
                words.extend(longer);
            }
            let mut roles: Vec<u32> = b.of_role.keys().copied().collect();
            roles.sort_unstable();
            for r in roles {
                for w in &words {
                    assert_eq!(
                        accepts(&c, &b, r, w),
                        derives(&c, &rias, w, r),
                        "{r} {w:?} {chains:?} {subs:?}"
                    );
                    checked += 1;
                }
            }
        }
        assert!(
            regular > 100 && checked > 100_000,
            "{regular} hierarchies, {checked} paths"
        );
    }
}
