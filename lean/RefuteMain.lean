import OOCert.Parse
import OOCert.Refute
import OOCert.RefuteWitness
import SelfId.All

/-!
`oo-refute check ASSERTED.tsv REFUTATION.tsv`
`oo-refute guard ASSERTED.tsv DERIVATIONS.tsv REFUTATION.tsv`

Exit 0 when the refutation checks, 1 when it does not, 2 when a file cannot be
read or parsed. The house convention is about the CERTIFICATE, not about the
ontology: exit 0 from `check` means "this refutation is valid", which is to say
the ontology is contradictory. It is a good exit code reporting bad news.

# Why `guard` exists

`oo-cert` reports `"ok":true` for a certificate over a self-contradicting
ontology, and what it says is true. Its verdict is `OOCert.Entails`, which
quantifies over `OOCert.Model I G`, and that class of interpretations is never
empty: `OOCert.saturated_is_a_model` exhibits a member for every graph, because
`Conditions` carries no negative condition and therefore cannot notice a
disjointness clash.

The verdict a consumer wants is the one that also holds the negative conditions
of `OOCert.RefuteConditions`, and once the graph is refutable that one is empty.
`OOCert.a_certificate_adds_nothing_when_the_graph_is_refuted` states it: over a
refuted graph, every conclusion of every list of steps already carries the
disjointness-aware warrant, checked or forged, so running the derivation checker
establishes nothing.

`guard` therefore runs both and refuses the derivation certificate when the
refutation succeeds. It exits 0 only when the certificate checks AND the
refutation does not.

# What an accepted refutation rests on

`"verdict":"unsatisfiable_under_disjointness"` is one word for every clash rule.
"Disjointness" in it names the negative conditions of `OOCert.RefuteConditions`
as a family, and `owl:disjointWith` is read by one of them. A refutation closes
with ONE rule and rests on ONE of those conditions, so the report names it three
ways:

* `reading`, the condition in words: which vocabulary is read, and as what;
* `condition`, the field of `OOCert.RefuteConditions` that states it;
* `reading_theorem`, `OOCert.refutation_fast_sound_reading`, which says no model
  of the asserted graph satisfies that one condition. `theorem` is still
  `OOCert.refutation_fast_sound`, the statement over all of them, because
  `src/refute.rs` requires that name before it believes an acceptance.

Until #517 `means` was one constant that named `owl:disjointWith` whatever the
rule, so a clash by `eq-diff1`, which involves no `owl:disjointWith` triple, was
reported as resting on one.

# What a rejected refutation does NOT mean

It does not mean the graph is consistent. Seventeen OWL 2 RL rules conclude
`false`; `RefuteConditions` carries twelve conditions, and the other five have
no condition here at all. Four of those five are expressible in this layer and
simply absent (`cax-adc`, `prp-adp`, `eq-diff2`, `eq-diff3`, which read an RDF
list). The fifth, `dt-not-type`, is not expressible at all, because
`OOCert.Semantics` has no datatype value space. `Refute.lean` lists all
seventeen with their tables and states that split at the count. A graph that
only `cax-adc` or `dt-not-type` could refute is rejected by this checker and is
still contradictory. The checker is a gate, not an oracle, in that direction as
in the other.
-/
open OOCert

def readOrFail (path : String) : IO (Except UInt32 String) := do
  try
    return .ok (← IO.FS.readFile path)
  catch e =>
    IO.eprintln s!"cannot read {path}: {e}"
    return .error 2

def jsonStr (s : String) : String :=
  let escaped := s.foldl (fun acc c =>
    match c with
    | '"' => acc ++ "\\\""
    | '\\' => acc ++ "\\\\"
    | '\n' => acc ++ "\\n"
    | '\t' => acc ++ "\\t"
    | c => acc.push c) ""
  "\"" ++ escaped ++ "\""

def showTriple (t : Triple) : String := s!"{t.s} {t.p} {t.o}"

/-- The diagnostic pass. Unverified, and it runs only after the verified checker
has already said no, exactly as `oo-cert`'s does. -/
def whyRejected (G : List Triple) (r : Refutation) : String := Id.run do
  let gset := Std.HashSet.ofList G
  let inG := fun t => gset.contains t
  let mut derived : Std.HashSet Triple := ∅
  let mut i := 0
  for st in r.steps do
    if !checkStep inG (fun t => derived.contains t) st then
      return s!"derivation step {i} ({st.rule.name}) does not check: it claims \
        {showTriple st.conclusion}"
    derived := derived.insert st.conclusion
    i := i + 1
  let known := fun t => inG t || derived.contains t
  for t in r.final.premises do
    if !known t then
      return s!"the contradiction step cites {showTriple t}, which is neither asserted nor \
        concluded by a step before it"
  return s!"the contradiction step does not have the shape {r.final.rule.name} requires; \
    premise order is part of the contract"

/-- The reading a clash rule rests on, in words: the vocabulary its field of
`OOCert.RefuteConditions` reads, and what that field says of it.

One arm per constructor, so a rule added to `OOCert.RefuteRule` without a
sentence here does not compile. The sentence is prose and nothing checks it
against the field: `OOCert.RefuteRule.Reading` is the statement, `condition`
names it, and each arm below was written from that arm and not from the name of
the rule.

`eq-diff1` reads TWO terms in one condition. It does not say `owl:sameAs` is
identity, which is `OOCert.Conditions.same` and part of `Model`, and it does not
say `owl:differentFrom` is difference. It says the two share no pair. -/
def readingOf : RefuteRule → String
  | .caxDw =>
    "owl:disjointWith as disjointness of classes: two classes it relates share no member"
  | .clsCom =>
    "owl:complementOf as disjointness of a class from its complement: two classes it relates \
     share no member"
  | .clsNothing2 => "owl:Nothing as the empty class: it has no member"
  | .prpIrp =>
    "owl:IrreflexiveProperty as irreflexivity: a property in that class relates nothing to itself"
  | .prpAsyp =>
    "owl:AsymmetricProperty as asymmetry: a property in that class relates no pair in both \
     directions"
  | .prpPdw =>
    "owl:propertyDisjointWith as disjointness of properties: two properties it relates share no \
     pair"
  | .eqDiff1 =>
    "owl:sameAs and owl:differentFrom, the two together, as excluding each other: no pair is \
     related by both"
  | .prpNpa1 =>
    "owl:sourceIndividual, owl:assertionProperty and owl:targetIndividual as a negative \
     property assertion: the property does not relate the source to the target"
  | .prpNpa2 =>
    "owl:sourceIndividual, owl:assertionProperty and owl:targetValue as a negative property \
     assertion: the property does not relate the source to the value"
  | .clsMaxc1 =>
    "owl:maxCardinality at the literal 0 of xsd:nonNegativeInteger, with owl:onProperty, as an \
     at-most-zero restriction: a member of the restriction has no value for the property"
  | .clsMaxqc1 =>
    "owl:maxQualifiedCardinality at the literal 0 of xsd:nonNegativeInteger, with \
     owl:onProperty and owl:onClass, as a qualified at-most-zero restriction: a member of the \
     restriction has no value for the property that is in the class"
  | .clsMaxqc2 =>
    "owl:maxQualifiedCardinality at the literal 0 of xsd:nonNegativeInteger, with \
     owl:onProperty and owl:onClass owl:Thing, as an at-most-zero restriction: a member of the \
     restriction has no value for the property"

/-- `condition`: the field of `OOCert.RefuteConditions` the rule rests on. -/
def conditionOf (ρ : RefuteRule) : String := s!"OOCert.RefuteConditions.{ρ.field}"

/-- Each sentence is a theorem about the rule `ρ` the refutation closed with.
The first is `OOCert.refutation_fast_sound_reading`, the second is
`OOCert.saturated_is_a_model`, the third is
`OOCert.refuted_reading_entails_everything`. -/
def meansRefuted (ρ : RefuteRule) : String :=
  s!"no interpretation satisfies both the RDF-based conditions on the asserted graph and the \
   reading of {readingOf ρ}. This is unsatisfiability RELATIVE TO that reading: drop it and the \
   graph has models again. Every derivation certificate over this graph is now worthless, \
   because under the same reading every triple is entailed. The verdict word is the same for \
   every clash rule: disjointness in it names the negative conditions of \
   OOCert.RefuteConditions as a family, and this refutation rests on the one named here."

def runCheck (gPath rPath : String) : IO UInt32 := do
  let gTxt ← match ← readOrFail gPath with | .ok s => pure s | .error c => return c
  let rTxt ← match ← readOrFail rPath with | .ok s => pure s | .error c => return c
  match Parse.parseTriples gTxt, RefuteParse.parseRefutation rTxt with
  | .ok G, .ok r =>
    if checkRefutationFast G r then
      let ρ := r.final.rule
      SelfId.println s!"\{\"ok\":true,\"format\":\"oo-refute/1\",\"asserted\":{G.length},\
        \"prefix\":{r.steps.length},\"rule\":{jsonStr ρ.name},\
        \"verdict\":\"unsatisfiable_under_disjointness\",\
        \"reading\":{jsonStr (readingOf ρ)},\"condition\":{jsonStr (conditionOf ρ)},\
        \"theorem\":\"OOCert.refutation_fast_sound\",\
        \"reading_theorem\":\"OOCert.refutation_fast_sound_reading\",\
        \"means\":{jsonStr (meansRefuted ρ)}}"
      return 0
    else
      IO.println s!"\{\"ok\":false,\"format\":\"oo-refute/1\",\"asserted\":{G.length},\
        \"prefix\":{r.steps.length},\"rule\":{jsonStr r.final.rule.name},\
        \"reason\":{jsonStr (whyRejected G r)},\
        \"means\":\"the refutation was not accepted. That is not a proof of consistency: \
        seventeen OWL 2 RL rules conclude false, this checker implements twelve of them, and \
        the other five have no condition in it.\"}"
      return 1
  | .error e, _ => IO.eprintln e; return 2
  | _, .error e => IO.eprintln e; return 2

def runGuard (gPath dPath rPath : String) : IO UInt32 := do
  let gTxt ← match ← readOrFail gPath with | .ok s => pure s | .error c => return c
  let dTxt ← match ← readOrFail dPath with | .ok s => pure s | .error c => return c
  let rTxt ← match ← readOrFail rPath with | .ok s => pure s | .error c => return c
  match Parse.parseTriples gTxt, Parse.parseSteps dTxt, RefuteParse.parseRefutation rTxt with
  | .ok G, .ok steps, .ok r =>
    let certOk := checkCert G steps
    let refuted := checkRefutationFast G r
    if refuted then
      let ρ := r.final.rule
      let means := s!"the graph is refutable under the reading of {readingOf ρ}. Under that \
        reading EVERY triple is entailed, so this certificate carries no information. oo-cert \
        would still report ok:true for it, and that verdict quantifies over a model class that \
        does not hold that reading."
      SelfId.println s!"\{\"ok\":false,\"certificate_ok\":{certOk},\"refuted\":true,\
        \"asserted\":{G.length},\"derivations\":{steps.length},\
        \"rule\":{jsonStr ρ.name},\
        \"verdict\":\"certificate_refused_graph_is_unsatisfiable\",\
        \"reading\":{jsonStr (readingOf ρ)},\"condition\":{jsonStr (conditionOf ρ)},\
        \"theorem\":\"OOCert.a_certificate_adds_nothing_when_the_graph_is_refuted\",\
        \"reading_theorem\":\"OOCert.refuted_reading_entails_everything\",\
        \"means\":{jsonStr means}}"
      return 1
    else if certOk then
      SelfId.println s!"\{\"ok\":true,\"certificate_ok\":true,\"refuted\":false,\
        \"asserted\":{G.length},\"derivations\":{steps.length},\
        \"verdict\":\"entailed_and_no_disjointness_clash_found\",\
        \"theorem\":\"OOCert.certificate_sound\",\
        \"means\":\"every conclusion is entailed, and the supplied refutation did NOT check. \
        No clash was found; that is not a proof of consistency, because this checker has no \
        condition for five of the seventeen clash rules.\"}"
      return 0
    else
      IO.println s!"\{\"ok\":false,\"certificate_ok\":false,\"refuted\":false,\
        \"asserted\":{G.length},\"derivations\":{steps.length},\
        \"verdict\":\"certificate_rejected\",\
        \"means\":\"the derivation certificate itself did not check; run oo-cert for the step \
        that failed.\"}"
      return 1
  | .error e, _, _ => IO.eprintln e; return 2
  | _, .error e, _ => IO.eprintln e; return 2
  | _, _, .error e => IO.eprintln e; return 2

def main (args : List String) : IO UInt32 := do
  match args with
  -- FIRST, because `oo-resolution` and friends take a single positional
  -- argument and a later arm would swallow `--version` as a path (#204).
  | ["--version"] => SelfId.emitVersion
  | ["check", gPath, rPath] => runCheck gPath rPath
  | ["guard", gPath, dPath, rPath] => runGuard gPath dPath rPath
  | _ =>
    IO.eprintln "usage: oo-refute check ASSERTED.tsv REFUTATION.tsv"
    IO.eprintln "       oo-refute guard ASSERTED.tsv DERIVATIONS.tsv REFUTATION.tsv"
    return 2
