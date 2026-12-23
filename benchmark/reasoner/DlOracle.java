// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

import org.semanticweb.owlapi.apibinding.OWLManager;
import org.semanticweb.owlapi.formats.FunctionalSyntaxDocumentFormat;
import org.semanticweb.owlapi.formats.RDFXMLDocumentFormat;
import org.semanticweb.owlapi.io.StringDocumentTarget;
import org.semanticweb.owlapi.model.*;
import org.semanticweb.owlapi.model.parameters.Imports;
import org.semanticweb.owlapi.profiles.OWL2DLProfile;
import org.semanticweb.owlapi.profiles.OWLProfileReport;
import org.semanticweb.owlapi.profiles.OWLProfileViolation;
import org.semanticweb.owlapi.reasoner.*;
import org.semanticweb.owlapi.util.SimpleIRIMapper;

import java.io.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.*;
import java.util.concurrent.*;

/**
 * HermiT side of tools/dl_differential.py.
 *
 * One JVM answers many requests, one per line on stdin, one JSON object per
 * line on stdout, so a run over thousands of small ontologies does not pay
 * JVM start-up and OWL API class loading for each of them. Fields of a
 * request are separated by TAB:
 *
 *   query   ID TIMEOUT_MS IMPORTMAP PATH [PATH...]
 *       Load PATH (the first is the document; any further ones are merged
 *       into it) and report: parse status, the OWL 2 DL profile violations
 *       the OWL API finds, an inventory of the constructs used, the named
 *       classes, HermiT's consistency verdict, every unsatisfiable named
 *       class, and the FULL entailed named hierarchy (all superclasses plus
 *       equivalent classes, owl:Thing and owl:Nothing left out), with
 *       separate times for load, reasoner creation, consistency and
 *       classification.
 *
 *   entail  ID TIMEOUT_MS IMPORTMAP PREMISE CONCLUSION OUTDIR
 *       For every logical axiom of CONCLUSION: HermiT's isEntailed answer,
 *       and a REDUCTION to an inconsistency question, written to OUTDIR as
 *       RDF/XML files of extra axioms. PREMISE entails the axiom exactly when
 *       PREMISE plus every one of its reduction files is inconsistent, so a
 *       reasoner that answers only consistency (the engine) can be asked the
 *       same question. HermiT is asked the reduced question too, and the two
 *       HermiT answers are reported side by side, so a wrong reduction shows
 *       up as HermiT disagreeing with itself.
 *
 *   axioms  ID IMPORTMAP PATH       list the logical axioms of the document's
 *                                   imports closure in a stable order
 *   subset  ID IMPORTMAP PATH OUT IDX,IDX,...
 *                                   write those axioms (plus declarations of
 *                                   every entity they use) to OUT as RDF/XML
 *   convert ID SRC DST              re-serialise SRC as RDF/XML
 *   render  ID PATH                 the document in Functional Syntax
 *
 * IMPORTMAP is "-" or a file of "IRI<TAB>path" lines, mapped with
 * SimpleIRIMapper so owl:imports resolve to local files.
 *
 * Built against OWL API 4.5.29 and HermiT 1.4.3.456, the combination
 * setup_jars.sh fetches. HermiT is configured with individualTaskTimeout set
 * to TIMEOUT_MS, throwInconsistentOntologyException off and
 * ignoreUnsupportedDatatypes OFF, so an unsupported datatype is an error in
 * the report rather than a silently weaker ontology.
 */
public class DlOracle {
    static final String FRESH = "http://oo-dl-differential.invalid/fresh#";

    public static void main(String[] args) throws Exception {
        BufferedReader in = new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8));
        PrintStream out = new PrintStream(new FileOutputStream(FileDescriptor.out), true, "UTF-8");
        // Library chatter goes to stderr, never into the protocol stream.
        System.setOut(System.err);
        ExecutorService pool = newPool();
        String line;
        while ((line = in.readLine()) != null) {
            if (line.trim().isEmpty()) continue;
            final String[] f = line.split("\t", -1);
            String id = f.length > 1 ? f[1] : "?";
            long hard = 600_000L;
            if (f[0].equals("query") || f[0].equals("entail")) {
                try {
                    // Generous wall cap over HermiT's own per-task timeout:
                    // loading, creation and extraction are not under it.
                    // An entail request runs several HermiT tasks (the premise,
                    // each goal, each reduction), each under TIMEOUT_MS.
                    long t = Long.parseLong(f[2]);
                    hard = Math.max(5_000L, t * (f[0].equals("entail") ? 12 : 4) + 5_000L);
                } catch (Exception e) {
                    hard = 600_000L;
                }
            }
            Future<String> fut = pool.submit(() -> dispatch(f));
            String result;
            // A thread HermiT is running in cannot be stopped from outside: it
            // ignores interruption, keeps its heap and its CPU, and would make
            // every later answer of this JVM depend on what ran before. After
            // a hard cap or an out-of-memory error the JVM answers, says
            // "restart", and exits; the driver starts a fresh one.
            boolean restart = false;
            try {
                result = fut.get(hard, TimeUnit.MILLISECONDS);
            } catch (TimeoutException e) {
                fut.cancel(true);
                pool.shutdownNow();
                restart = true;
                result = "{\"id\":" + q(id) + ",\"status\":\"timeout\",\"error\":"
                    + q("hard wall-clock cap of " + hard + " ms in the driver") + ",\"restart\":true}";
            } catch (ExecutionException e) {
                result = "{\"id\":" + q(id) + ",\"status\":\"driver_error\",\"error\":" + q(cause(e.getCause())) + "}";
            }
            if (OUT_OF_MEMORY) {
                restart = true;
                result = "{\"id\":" + q(id) + ",\"status\":\"resource_error\",\"error\":"
                    + q("out of memory in the oracle JVM (max heap "
                        + (Runtime.getRuntime().maxMemory() >> 20) + " MiB)") + ",\"restart\":true}";
            }
            out.println(result);
            out.flush();
            if (restart) {
                System.exit(3);
            }
        }
        pool.shutdownNow();
        System.exit(0);
    }

    static ExecutorService newPool() {
        return Executors.newSingleThreadExecutor(r -> {
            Thread t = new Thread(r, "dl-oracle-worker");
            t.setDaemon(true);
            return t;
        });
    }

    static String dispatch(String[] f) {
        String id = f.length > 1 ? f[1] : "?";
        try {
            switch (f[0]) {
                case "query":
                    return query(id, Long.parseLong(f[2]), f[3], Arrays.asList(f).subList(4, f.length));
                case "entail":
                    return entail(id, Long.parseLong(f[2]), f[3], f[4], f[5], f[6]);
                case "axioms":
                    return axioms(id, f[2], f[3]);
                case "subset":
                    return subset(id, f[2], f[3], f[4], f.length > 5 ? f[5] : "");
                case "convert":
                    return convert(id, f[2], f[3]);
                case "render":
                    return render(id, f[2]);
                default:
                    return "{\"id\":" + q(id) + ",\"status\":\"driver_error\",\"error\":" + q("unknown request " + f[0]) + "}";
            }
        } catch (Throwable t) {
            return "{\"id\":" + q(id) + ",\"status\":\"driver_error\",\"error\":" + q(cause(t)) + "}";
        }
    }

    // ------------------------------------------------------------------
    // Loading
    // ------------------------------------------------------------------

    /** Imports that were not in the map and so were not loaded, per request. */
    static final Set<String> IGNORED_IMPORTS = Collections.synchronizedSet(new TreeSet<>());

    /**
     * An import resolves only through IMPORTMAP. Anything else is mapped to a
     * file that does not exist and ignored, never fetched: the engine's `load`
     * does not follow owl:imports either, so both reasoners see the same
     * axioms, and a run never waits on the network.
     */
    static OWLOntologyManager manager(String importMap) throws IOException {
        OWLOntologyManager m = OWLManager.createOWLOntologyManager();
        final Map<IRI, IRI> mapped = new HashMap<>();
        if (importMap != null && !importMap.equals("-") && !importMap.isEmpty()) {
            for (String l : Files.readAllLines(Paths.get(importMap), StandardCharsets.UTF_8)) {
                String[] kv = l.split("\t");
                if (kv.length == 2) mapped.put(IRI.create(kv[0]), IRI.create(new File(kv[1])));
            }
        }
        final IRI nowhere = IRI.create(new File(System.getProperty("java.io.tmpdir"), "dl-oracle-unmapped-import.owl"));
        m.getIRIMappers().clear();
        m.getIRIMappers().add((OWLOntologyIRIMapper) iri -> mapped.getOrDefault(iri, nowhere));
        m.setOntologyLoaderConfiguration(m.getOntologyLoaderConfiguration()
            .setMissingImportHandlingStrategy(MissingImportHandlingStrategy.SILENT));
        m.addMissingImportListener(e -> IGNORED_IMPORTS.add(e.getImportedOntologyURI().toString()));
        return m;
    }

    /** Every axiom of the imports closure of each document, merged into one ontology. */
    static OWLOntology loadMerged(OWLOntologyManager m, List<String> paths, StringBuilder format) throws Exception {
        List<OWLOntology> parts = new ArrayList<>();
        for (String p : paths) {
            OWLOntology o = m.loadOntologyFromOntologyDocument(new File(p));
            parts.add(o);
            if (format.length() == 0) {
                OWLDocumentFormat df = m.getOntologyFormat(o);
                format.append(df == null ? "unknown" : df.getKey());
            }
        }
        if (parts.size() == 1) return parts.get(0);
        OWLOntology merged = m.createOntology();
        Set<OWLAxiom> all = new HashSet<>();
        for (OWLOntology o : parts) {
            for (OWLOntology c : o.getImportsClosure()) all.addAll(c.getAxioms());
        }
        m.addAxioms(merged, all);
        return merged;
    }

    static Set<OWLAxiom> closureAxioms(OWLOntology o) {
        Set<OWLAxiom> all = new HashSet<>();
        for (OWLOntology c : o.getImportsClosure()) all.addAll(c.getAxioms());
        return all;
    }

    // ------------------------------------------------------------------
    // query
    // ------------------------------------------------------------------

    static String query(String id, long timeoutMs, String importMap, List<String> paths) throws Exception {
        StringBuilder sb = new StringBuilder();
        sb.append("{\"id\":").append(q(id)).append(",\"request\":\"query\"");
        long t0 = System.nanoTime();
        IGNORED_IMPORTS.clear();
        OWLOntologyManager m = manager(importMap);
        OWLOntology ont;
        StringBuilder format = new StringBuilder();
        try {
            ont = loadMerged(m, paths, format);
        } catch (Throwable t) {
            sb.append(",\"status\":\"parse_error\",\"error\":").append(q(cause(t))).append("}");
            return sb.toString();
        }
        long loadMs = ms(t0);
        Set<OWLAxiom> axioms = closureAxioms(ont);
        int logical = 0;
        for (OWLAxiom ax : axioms) if (ax.isLogicalAxiom()) logical++;
        sb.append(",\"format\":").append(q(format.toString()));
        appendArray(sb, "imports_ignored", new ArrayList<>(IGNORED_IMPORTS));
        sb.append(",\"axioms\":").append(axioms.size());
        sb.append(",\"logical_axioms\":").append(logical);
        appendProfile(sb, ont);
        appendConstructs(sb, axioms);

        Set<OWLClass> classSet = ont.getClassesInSignature(Imports.INCLUDED);
        List<OWLClass> classes = new ArrayList<>();
        for (OWLClass c : classSet) if (!c.isOWLThing() && !c.isOWLNothing()) classes.add(c);
        classes.sort(Comparator.comparing(c -> c.getIRI().toString()));
        List<String> classNames = new ArrayList<>();
        for (OWLClass c : classes) classNames.add(c.getIRI().toString());
        appendArray(sb, "classes", classNames);
        sb.append(",\"load_ms\":").append(loadMs);

        org.semanticweb.HermiT.Configuration conf = new org.semanticweb.HermiT.Configuration();
        conf.individualTaskTimeout = timeoutMs;
        conf.throwInconsistentOntologyException = false;
        conf.ignoreUnsupportedDatatypes = false;
        // A datatype outside the OWL 2 datatype map (xsd:date, say) makes
        // HermiT refuse the ontology. Asked again with ignoreUnsupportedDatatypes
        // it reasons over a WEAKER ontology, so its negative answers
        // (inconsistent, unsatisfiable, subsumed) still hold of the real one
        // and its positive answers do not. The answer says which mode ran.
        String refusal = null;
        for (int attempt = 0; attempt < 2; attempt++) {
            StringBuilder part = new StringBuilder();
            boolean retry = false;
            String phase = "create";
            OWLReasoner reasoner = null;
            long t1 = System.nanoTime();
            try {
                reasoner = new org.semanticweb.HermiT.Reasoner(conf, ont);
                long createMs = ms(t1);
                part.append(",\"create_ms\":").append(createMs);
                phase = "consistency";
                long t2 = System.nanoTime();
                boolean consistent = reasoner.isConsistent();
                part.append(",\"consistency_ms\":").append(ms(t2));
                part.append(",\"consistent\":").append(consistent);
                if (consistent) {
                    phase = "classification";
                    long t3 = System.nanoTime();
                    reasoner.precomputeInferences(InferenceType.CLASS_HIERARCHY);
                    part.append(",\"classify_ms\":").append(ms(t3));
                    phase = "extraction";
                    List<String> unsat = new ArrayList<>();
                    List<String> pairs = new ArrayList<>();
                    for (OWLClass c : classes) {
                        if (!reasoner.isSatisfiable(c)) {
                            unsat.add(c.getIRI().toString());
                            continue;
                        }
                        Set<OWLClass> sup = new HashSet<>(reasoner.getSuperClasses(c, false).getFlattened());
                        sup.addAll(reasoner.getEquivalentClasses(c).getEntities());
                        for (OWLClass d : sup) {
                            if (d.equals(c) || d.isOWLThing() || d.isOWLNothing()) continue;
                            pairs.add(c.getIRI().toString() + " -> " + d.getIRI().toString());
                        }
                    }
                    Collections.sort(unsat);
                    Collections.sort(pairs);
                    appendArray(part, "unsatisfiable", unsat);
                    appendArray(part, "subsumptions", pairs);
                }
                part.append(",\"status\":\"ok\"");
            } catch (TimeOutException | ReasonerInterruptedException e) {
                part.append(",\"status\":\"timeout\",\"phase\":").append(q(phase))
                    .append(",\"error\":").append(q(cause(e)));
            } catch (Throwable t) {
                if (attempt == 0 && unsupportedDatatype(t)) {
                    retry = true;
                    refusal = cause(t);
                } else {
                    part.append(",\"status\":\"hermit_error\",\"phase\":").append(q(phase))
                        .append(",\"error\":").append(q(cause(t)));
                }
            } finally {
                if (reasoner != null) reasoner.dispose();
            }
            if (retry) {
                conf.ignoreUnsupportedDatatypes = true;
                continue;
            }
            sb.append(part);
            break;
        }
        sb.append(",\"hermit_ignored_unsupported_datatypes\":").append(conf.ignoreUnsupportedDatatypes);
        if (refusal != null) sb.append(",\"hermit_refusal\":").append(q(refusal));
        sb.append(",\"total_ms\":").append(ms(t0)).append("}");
        return sb.toString();
    }

    static boolean unsupportedDatatype(Throwable t) {
        for (Throwable c = t; c != null; c = c.getCause() == c ? null : c.getCause()) {
            if (c.getClass().getSimpleName().equals("UnsupportedDatatypeException")) return true;
        }
        return false;
    }

    static void appendProfile(StringBuilder sb, OWLOntology ont) {
        try {
            OWLProfileReport rep = new OWL2DLProfile().checkOntology(ont);
            List<OWLProfileViolation> vs = rep.getViolations();
            Map<String, Integer> kinds = new TreeMap<>();
            List<String> sample = new ArrayList<>();
            for (OWLProfileViolation v : vs) {
                kinds.merge(v.getClass().getSimpleName(), 1, Integer::sum);
                if (sample.size() < 12) sample.add(v.toString());
            }
            sb.append(",\"dl_violation_count\":").append(vs.size());
            appendCounts(sb, "dl_violation_kinds", kinds);
            appendArray(sb, "dl_violation_sample", sample);
        } catch (Throwable t) {
            sb.append(",\"dl_profile_error\":").append(q(cause(t)));
        }
    }

    /** Names of the OWL constructs the document uses, with counts, from the parsed axioms. */
    static void appendConstructs(StringBuilder sb, Set<OWLAxiom> axioms) {
        Map<String, Integer> counts = new TreeMap<>();
        for (OWLAxiom ax : axioms) {
            if (!ax.isLogicalAxiom()) continue;
            String at = ax.getAxiomType().getName();
            counts.merge(at, 1, Integer::sum);
            if (ax instanceof OWLDifferentIndividualsAxiom
                    && ((OWLDifferentIndividualsAxiom) ax).getIndividuals().size() > 2) {
                counts.merge("DifferentIndividuals(n>2)", 1, Integer::sum);
            }
            if (ax instanceof OWLDisjointObjectPropertiesAxiom
                    && ((OWLDisjointObjectPropertiesAxiom) ax).getProperties().size() > 2) {
                counts.merge("DisjointObjectProperties(n>2)", 1, Integer::sum);
            }
            for (OWLClassExpression ce : ax.getNestedClassExpressions()) {
                counts.merge(ce.getClassExpressionType().getName(), 1, Integer::sum);
                if (ce instanceof OWLObjectCardinalityRestriction) {
                    OWLObjectCardinalityRestriction r = (OWLObjectCardinalityRestriction) ce;
                    counts.merge(r.isQualified() ? "QualifiedObjectCardinality" : "UnqualifiedObjectCardinality", 1, Integer::sum);
                }
                if (ce instanceof OWLDataCardinalityRestriction) {
                    counts.merge("DataCardinality", 1, Integer::sum);
                }
                if (ce instanceof OWLRestriction) {
                    OWLPropertyExpression p = ((OWLRestriction) ce).getProperty();
                    noteProperty(counts, p);
                }
                if (ce instanceof OWLQuantifiedDataRestriction) {
                    noteDataRange(counts, ((OWLQuantifiedDataRestriction) ce).getFiller());
                }
            }
            for (OWLPropertyExpression p : propertiesOf(ax)) noteProperty(counts, p);
            if (ax instanceof OWLDataPropertyRangeAxiom) noteDataRange(counts, ((OWLDataPropertyRangeAxiom) ax).getRange());
            if (ax instanceof OWLDatatypeDefinitionAxiom) noteDataRange(counts, ((OWLDatatypeDefinitionAxiom) ax).getDataRange());
            for (OWLAnonymousIndividual a : ax.getAnonymousIndividuals()) {
                counts.merge("AnonymousIndividual", 1, Integer::sum);
                break;
            }
        }
        appendCounts(sb, "constructs", counts);
    }

    static void noteProperty(Map<String, Integer> counts, OWLPropertyExpression p) {
        if (p == null) return;
        if (p.isAnonymous()) counts.merge("ObjectInverseOf", 1, Integer::sum);
        if (p.isOWLTopObjectProperty()) counts.merge("owl:topObjectProperty", 1, Integer::sum);
        if (p.isOWLBottomObjectProperty()) counts.merge("owl:bottomObjectProperty", 1, Integer::sum);
        if (p.isOWLTopDataProperty()) counts.merge("owl:topDataProperty", 1, Integer::sum);
        if (p.isOWLBottomDataProperty()) counts.merge("owl:bottomDataProperty", 1, Integer::sum);
    }

    static void noteDataRange(Map<String, Integer> counts, OWLDataRange dr) {
        if (dr == null) return;
        String t = dr.getDataRangeType().getName();
        if (dr.isDatatype()) {
            counts.merge("Datatype:" + dr.asOWLDatatype().getIRI().getShortForm(), 1, Integer::sum);
            return;
        }
        counts.merge(t, 1, Integer::sum);
        if (dr instanceof OWLDataComplementOf) noteDataRange(counts, ((OWLDataComplementOf) dr).getDataRange());
        if (dr instanceof OWLNaryDataRange) for (OWLDataRange d : ((OWLNaryDataRange) dr).getOperands()) noteDataRange(counts, d);
        if (dr instanceof OWLDatatypeRestriction) noteDataRange(counts, ((OWLDatatypeRestriction) dr).getDatatype());
    }

    static List<OWLPropertyExpression> propertiesOf(OWLAxiom ax) {
        List<OWLPropertyExpression> ps = new ArrayList<>();
        if (ax instanceof OWLSubObjectPropertyOfAxiom) {
            ps.add(((OWLSubObjectPropertyOfAxiom) ax).getSubProperty());
            ps.add(((OWLSubObjectPropertyOfAxiom) ax).getSuperProperty());
        } else if (ax instanceof OWLSubPropertyChainOfAxiom) {
            ps.addAll(((OWLSubPropertyChainOfAxiom) ax).getPropertyChain());
            ps.add(((OWLSubPropertyChainOfAxiom) ax).getSuperProperty());
        } else if (ax instanceof OWLUnaryPropertyAxiom) {
            ps.add((OWLPropertyExpression) ((OWLUnaryPropertyAxiom<?>) ax).getProperty());
        } else if (ax instanceof OWLNaryPropertyAxiom) {
            for (Object p : ((OWLNaryPropertyAxiom<?>) ax).getProperties()) ps.add((OWLPropertyExpression) p);
        } else if (ax instanceof OWLInverseObjectPropertiesAxiom) {
            ps.add(((OWLInverseObjectPropertiesAxiom) ax).getFirstProperty());
            ps.add(((OWLInverseObjectPropertiesAxiom) ax).getSecondProperty());
        } else if (ax instanceof OWLPropertyAssertionAxiom) {
            ps.add((OWLPropertyExpression) ((OWLPropertyAssertionAxiom<?, ?>) ax).getProperty());
        }
        return ps;
    }

    // ------------------------------------------------------------------
    // entail
    // ------------------------------------------------------------------

    static String entail(String id, long timeoutMs, String importMap, String premise, String conclusion, String outDir) throws Exception {
        StringBuilder sb = new StringBuilder();
        sb.append("{\"id\":").append(q(id)).append(",\"request\":\"entail\"");
        long t0 = System.nanoTime();
        OWLOntologyManager m = manager(importMap);
        OWLOntology prem, concl;
        try {
            prem = m.loadOntologyFromOntologyDocument(new File(premise));
        } catch (Throwable t) {
            sb.append(",\"status\":\"parse_error\",\"error\":").append(q("premise: " + cause(t))).append("}");
            return sb.toString();
        }
        try {
            // A second manager: a conclusion often reuses the premise's
            // ontology IRI, and one manager refuses two ontologies with one IRI.
            concl = manager(importMap).loadOntologyFromOntologyDocument(new File(conclusion));
        } catch (Throwable t) {
            sb.append(",\"status\":\"parse_error\",\"error\":").append(q("conclusion: " + cause(t))).append("}");
            return sb.toString();
        }
        OWLDataFactory df = m.getOWLDataFactory();
        Set<OWLAxiom> premAxioms = closureAxioms(prem);
        List<OWLAxiom> goals = new ArrayList<>();
        int retyped = 0;
        int annotationsLeft = 0;
        for (OWLAxiom ax : concl.getAxioms()) {
            if (ax.isLogicalAxiom()) {
                goals.add(ax.getAxiomWithoutAnnotations());
            } else if (ax instanceof OWLAnnotationAssertionAxiom) {
                // A conclusion often states `ex:a ex:p ex:b` without declaring
                // ex:p, which the OWL API then reads as an annotation. The
                // premise says what ex:p is, so read the triple with that.
                OWLAxiom typed = retype((OWLAnnotationAssertionAxiom) ax, prem, df);
                if (typed != null) {
                    goals.add(typed);
                    retyped++;
                } else {
                    annotationsLeft++;
                }
            }
        }
        sb.append(",\"conclusion_axioms_retyped_from_premise\":").append(retyped);
        sb.append(",\"conclusion_annotation_assertions\":").append(annotationsLeft);
        goals.sort(Comparator.comparing(Object::toString));
        Files.createDirectories(Paths.get(outDir));

        org.semanticweb.HermiT.Configuration conf = new org.semanticweb.HermiT.Configuration();
        conf.individualTaskTimeout = timeoutMs;
        conf.throwInconsistentOntologyException = false;
        conf.ignoreUnsupportedDatatypes = false;

        // Axioms with an anonymous individual are existentials and are reduced
        // together, one tree of them at a time, by rolling them up.
        List<OWLAxiom> anon = new ArrayList<>();
        List<OWLAxiom> plain = new ArrayList<>();
        for (OWLAxiom ax : goals) {
            if (!ax.getAnonymousIndividuals().isEmpty()) anon.add(ax); else plain.add(ax);
        }
        Fresh fresh = new Fresh(df);
        List<Goal> work = new ArrayList<>();
        for (OWLAxiom ax : plain) {
            Goal g = new Goal();
            g.label = ax.toString();
            g.type = ax.getAxiomType().getName();
            g.axioms = Collections.singletonList(ax);
            try {
                g.reductions = reduce(ax, df, fresh);
            } catch (NoReduction e) {
                g.noReduction = e.getMessage();
            }
            work.add(g);
        }
        if (!anon.isEmpty()) {
            for (Goal g : rollUp(anon, df, fresh)) work.add(g);
        }

        // HermiT, on the premise once.
        OWLReasoner r = null;
        String hermitPremise = null;
        Boolean premiseConsistent = null;
        try {
            r = new org.semanticweb.HermiT.Reasoner(conf, prem);
            premiseConsistent = r.isConsistent();
        } catch (TimeOutException | ReasonerInterruptedException e) {
            hermitPremise = "timeout: " + cause(e);
        } catch (Throwable t) {
            hermitPremise = "hermit_error: " + cause(t);
        }
        sb.append(",\"premise_consistent\":").append(premiseConsistent == null ? "null" : premiseConsistent.toString());
        if (hermitPremise != null) sb.append(",\"premise_error\":").append(q(hermitPremise));
        sb.append(",\"goals\":[");
        int gi = 0;
        boolean firstGoal = true;
        for (Goal g : work) {
            if (!firstGoal) sb.append(",");
            firstGoal = false;
            sb.append("{\"axiom\":").append(q(g.label)).append(",\"type\":").append(q(g.type));
            // HermiT's own entailment checker.
            String direct = "null";
            String directErr = null;
            if (premiseConsistent == null) {
                directErr = "not asked: HermiT did not decide the premise (" + hermitPremise + ")";
            } else if (r != null) {
                try {
                    boolean e = true;
                    for (OWLAxiom ax : g.axioms) e = e && r.isEntailed(ax);
                    direct = Boolean.toString(e);
                } catch (TimeOutException | ReasonerInterruptedException e) {
                    directErr = "timeout: " + cause(e);
                } catch (Throwable t) {
                    directErr = "hermit_error: " + cause(t);
                }
            }
            sb.append(",\"hermit_entailed\":").append(direct);
            if (directErr != null) sb.append(",\"hermit_entailed_error\":").append(q(directErr));
            if (g.noReduction != null) {
                sb.append(",\"no_reduction\":").append(q(g.noReduction)).append("}");
                gi++;
                continue;
            }
            sb.append(",\"reductions\":[");
            int ri = 0;
            for (Set<OWLAxiom> extra : g.reductions) {
                if (ri > 0) sb.append(",");
                String file = Paths.get(outDir, "goal" + gi + "_red" + ri + ".owl").toString();
                writeWithDeclarations(extra, file, premAxioms);
                sb.append("{\"file\":").append(q(file));
                List<String> extraText = new ArrayList<>();
                for (OWLAxiom ax : extra) extraText.add(ax.toString());
                Collections.sort(extraText);
                appendArray(sb, "extra", extraText);
                // HermiT on premise + extra: the same question the engine is asked.
                OWLReasoner rr = null;
                if (premiseConsistent == null) {
                    sb.append(",\"hermit_inconsistent\":null,\"hermit_error\":")
                      .append(q("not asked: HermiT did not decide the premise")).append("}");
                    ri++;
                    continue;
                }
                try {
                    OWLOntologyManager m2 = manager(importMap);
                    OWLOntology merged = m2.createOntology();
                    m2.addAxioms(merged, premAxioms);
                    m2.addAxioms(merged, extra);
                    rr = new org.semanticweb.HermiT.Reasoner(conf, merged);
                    // Decide first, then write: a timeout thrown mid-append
                    // left a key with no value and the line was not JSON.
                    boolean inconsistent = !rr.isConsistent();
                    sb.append(",\"hermit_inconsistent\":").append(inconsistent);
                } catch (TimeOutException | ReasonerInterruptedException e) {
                    sb.append(",\"hermit_inconsistent\":null,\"hermit_error\":").append(q("timeout: " + cause(e)));
                } catch (Throwable t) {
                    sb.append(",\"hermit_inconsistent\":null,\"hermit_error\":").append(q("hermit_error: " + cause(t)));
                } finally {
                    if (rr != null) rr.dispose();
                }
                sb.append("}");
                ri++;
            }
            sb.append("]}");
            gi++;
        }
        sb.append("]");
        if (r != null) r.dispose();
        sb.append(",\"status\":\"ok\",\"total_ms\":").append(ms(t0)).append("}");
        return sb.toString();
    }

    /** An annotation assertion read as the property assertion the premise's declarations make it. */
    static OWLAxiom retype(OWLAnnotationAssertionAxiom a, OWLOntology prem, OWLDataFactory df) {
        IRI p = a.getProperty().getIRI();
        OWLIndividual subject;
        if (a.getSubject() instanceof IRI) subject = df.getOWLNamedIndividual((IRI) a.getSubject());
        else if (a.getSubject() instanceof OWLAnonymousIndividual) subject = (OWLAnonymousIndividual) a.getSubject();
        else return null;
        OWLAnnotationValue v = a.getValue();
        if (prem.containsObjectPropertyInSignature(p, Imports.INCLUDED)) {
            OWLIndividual object;
            if (v instanceof IRI) object = df.getOWLNamedIndividual((IRI) v);
            else if (v instanceof OWLAnonymousIndividual) object = (OWLAnonymousIndividual) v;
            else return null;
            return df.getOWLObjectPropertyAssertionAxiom(df.getOWLObjectProperty(p), subject, object);
        }
        if (prem.containsDataPropertyInSignature(p, Imports.INCLUDED) && v instanceof OWLLiteral) {
            return df.getOWLDataPropertyAssertionAxiom(df.getOWLDataProperty(p), subject, (OWLLiteral) v);
        }
        return null;
    }

    static class Goal {
        String label;
        String type;
        List<OWLAxiom> axioms;
        List<Set<OWLAxiom>> reductions;
        String noReduction;
    }

    static class NoReduction extends Exception {
        NoReduction(String m) { super(m); }
    }

    static class Fresh {
        final OWLDataFactory df;
        int n = 0;
        Fresh(OWLDataFactory df) { this.df = df; }
        OWLNamedIndividual ind() { return df.getOWLNamedIndividual(IRI.create(FRESH + "x" + (n++))); }
        OWLClass cls() { return df.getOWLClass(IRI.create(FRESH + "B" + (n++))); }
    }

    static Set<OWLAxiom> one(OWLAxiom... axs) {
        return new HashSet<>(Arrays.asList(axs));
    }

    /** C and not D has an instance: refutes SubClassOf(C, D). */
    static Set<OWLAxiom> notSub(OWLClassExpression c, OWLClassExpression d, OWLDataFactory df, Fresh fr) {
        OWLClassExpression x = df.getOWLObjectIntersectionOf(c, df.getOWLObjectComplementOf(d));
        return one(df.getOWLClassAssertionAxiom(x, fr.ind()));
    }

    /** Some x has an r1...rn path to a B that is not an s-successor: refutes chain <= s. */
    static Set<OWLAxiom> notSubProp(List<OWLObjectPropertyExpression> chain, OWLObjectPropertyExpression s, OWLDataFactory df, Fresh fr) {
        OWLClass b = fr.cls();
        OWLClassExpression path = b;
        for (int i = chain.size() - 1; i >= 0; i--) path = df.getOWLObjectSomeValuesFrom(chain.get(i), path);
        OWLClassExpression x = df.getOWLObjectIntersectionOf(path, df.getOWLObjectAllValuesFrom(s, df.getOWLObjectComplementOf(b)));
        return one(df.getOWLClassAssertionAxiom(x, fr.ind()));
    }

    static OWLObjectPropertyExpression inv(OWLObjectPropertyExpression p) {
        return p.getInverseProperty().getSimplified();
    }

    /**
     * The reductions of one axiom without anonymous individuals: the premise
     * entails the axiom iff premise plus EVERY returned set is inconsistent.
     */
    static List<Set<OWLAxiom>> reduce(OWLAxiom ax, OWLDataFactory df, Fresh fr) throws NoReduction {
        List<Set<OWLAxiom>> out = new ArrayList<>();
        if (ax instanceof OWLSubClassOfAxiom) {
            OWLSubClassOfAxiom a = (OWLSubClassOfAxiom) ax;
            out.add(notSub(a.getSubClass(), a.getSuperClass(), df, fr));
        } else if (ax instanceof OWLEquivalentClassesAxiom) {
            List<OWLClassExpression> cs = ((OWLEquivalentClassesAxiom) ax).getClassExpressionsAsList();
            for (int i = 1; i < cs.size(); i++) {
                out.add(notSub(cs.get(0), cs.get(i), df, fr));
                out.add(notSub(cs.get(i), cs.get(0), df, fr));
            }
        } else if (ax instanceof OWLDisjointClassesAxiom) {
            List<OWLClassExpression> cs = ((OWLDisjointClassesAxiom) ax).getClassExpressionsAsList();
            for (int i = 0; i < cs.size(); i++)
                for (int j = i + 1; j < cs.size(); j++)
                    out.add(one(df.getOWLClassAssertionAxiom(df.getOWLObjectIntersectionOf(cs.get(i), cs.get(j)), fr.ind())));
        } else if (ax instanceof OWLDisjointUnionAxiom) {
            OWLDisjointUnionAxiom a = (OWLDisjointUnionAxiom) ax;
            out.addAll(reduce(a.getOWLEquivalentClassesAxiom(), df, fr));
            out.addAll(reduce(a.getOWLDisjointClassesAxiom(), df, fr));
        } else if (ax instanceof OWLClassAssertionAxiom) {
            OWLClassAssertionAxiom a = (OWLClassAssertionAxiom) ax;
            out.add(one(df.getOWLClassAssertionAxiom(df.getOWLObjectComplementOf(a.getClassExpression()), a.getIndividual())));
        } else if (ax instanceof OWLObjectPropertyAssertionAxiom) {
            OWLObjectPropertyAssertionAxiom a = (OWLObjectPropertyAssertionAxiom) ax;
            OWLClass b = fr.cls();
            out.add(one(df.getOWLClassAssertionAxiom(b, a.getObject()),
                df.getOWLClassAssertionAxiom(df.getOWLObjectAllValuesFrom(a.getProperty(), df.getOWLObjectComplementOf(b)), a.getSubject())));
        } else if (ax instanceof OWLNegativeObjectPropertyAssertionAxiom) {
            OWLNegativeObjectPropertyAssertionAxiom a = (OWLNegativeObjectPropertyAssertionAxiom) ax;
            out.add(one(df.getOWLObjectPropertyAssertionAxiom(a.getProperty(), a.getSubject(), a.getObject())));
        } else if (ax instanceof OWLDataPropertyAssertionAxiom) {
            OWLDataPropertyAssertionAxiom a = (OWLDataPropertyAssertionAxiom) ax;
            OWLDataRange notV = df.getOWLDataComplementOf(df.getOWLDataOneOf(a.getObject()));
            out.add(one(df.getOWLClassAssertionAxiom(df.getOWLDataAllValuesFrom(a.getProperty(), notV), a.getSubject())));
        } else if (ax instanceof OWLNegativeDataPropertyAssertionAxiom) {
            OWLNegativeDataPropertyAssertionAxiom a = (OWLNegativeDataPropertyAssertionAxiom) ax;
            out.add(one(df.getOWLDataPropertyAssertionAxiom(a.getProperty(), a.getSubject(), a.getObject())));
        } else if (ax instanceof OWLSameIndividualAxiom) {
            List<OWLIndividual> is = ((OWLSameIndividualAxiom) ax).getIndividualsAsList();
            for (int i = 1; i < is.size(); i++) out.add(one(df.getOWLDifferentIndividualsAxiom(is.get(0), is.get(i))));
        } else if (ax instanceof OWLDifferentIndividualsAxiom) {
            List<OWLIndividual> is = ((OWLDifferentIndividualsAxiom) ax).getIndividualsAsList();
            for (int i = 0; i < is.size(); i++)
                for (int j = i + 1; j < is.size(); j++)
                    out.add(one(df.getOWLSameIndividualAxiom(is.get(i), is.get(j))));
        } else if (ax instanceof OWLSubObjectPropertyOfAxiom) {
            OWLSubObjectPropertyOfAxiom a = (OWLSubObjectPropertyOfAxiom) ax;
            out.add(notSubProp(Collections.singletonList(a.getSubProperty()), a.getSuperProperty(), df, fr));
        } else if (ax instanceof OWLSubPropertyChainOfAxiom) {
            OWLSubPropertyChainOfAxiom a = (OWLSubPropertyChainOfAxiom) ax;
            out.add(notSubProp(a.getPropertyChain(), a.getSuperProperty(), df, fr));
        } else if (ax instanceof OWLEquivalentObjectPropertiesAxiom) {
            List<OWLObjectPropertyExpression> ps = new ArrayList<>(((OWLEquivalentObjectPropertiesAxiom) ax).getProperties());
            ps.sort(Comparator.comparing(Object::toString));
            for (int i = 1; i < ps.size(); i++) {
                out.add(notSubProp(Collections.singletonList(ps.get(0)), ps.get(i), df, fr));
                out.add(notSubProp(Collections.singletonList(ps.get(i)), ps.get(0), df, fr));
            }
        } else if (ax instanceof OWLInverseObjectPropertiesAxiom) {
            OWLInverseObjectPropertiesAxiom a = (OWLInverseObjectPropertiesAxiom) ax;
            out.add(notSubProp(Collections.singletonList(a.getFirstProperty()), inv(a.getSecondProperty()), df, fr));
            out.add(notSubProp(Collections.singletonList(a.getSecondProperty()), inv(a.getFirstProperty()), df, fr));
        } else if (ax instanceof OWLObjectPropertyDomainAxiom) {
            OWLObjectPropertyDomainAxiom a = (OWLObjectPropertyDomainAxiom) ax;
            out.add(notSub(df.getOWLObjectSomeValuesFrom(a.getProperty(), df.getOWLThing()), a.getDomain(), df, fr));
        } else if (ax instanceof OWLObjectPropertyRangeAxiom) {
            OWLObjectPropertyRangeAxiom a = (OWLObjectPropertyRangeAxiom) ax;
            out.add(notSub(df.getOWLThing(), df.getOWLObjectAllValuesFrom(a.getProperty(), a.getRange()), df, fr));
        } else if (ax instanceof OWLFunctionalObjectPropertyAxiom) {
            OWLObjectPropertyExpression p = ((OWLFunctionalObjectPropertyAxiom) ax).getProperty();
            out.add(one(df.getOWLClassAssertionAxiom(df.getOWLObjectMinCardinality(2, p), fr.ind())));
        } else if (ax instanceof OWLInverseFunctionalObjectPropertyAxiom) {
            OWLObjectPropertyExpression p = ((OWLInverseFunctionalObjectPropertyAxiom) ax).getProperty();
            out.add(one(df.getOWLClassAssertionAxiom(df.getOWLObjectMinCardinality(2, inv(p)), fr.ind())));
        } else if (ax instanceof OWLTransitiveObjectPropertyAxiom) {
            OWLObjectPropertyExpression p = ((OWLTransitiveObjectPropertyAxiom) ax).getProperty();
            out.add(notSubProp(Arrays.asList(p, p), p, df, fr));
        } else if (ax instanceof OWLSymmetricObjectPropertyAxiom) {
            OWLObjectPropertyExpression p = ((OWLSymmetricObjectPropertyAxiom) ax).getProperty();
            out.add(notSubProp(Collections.singletonList(p), inv(p), df, fr));
        } else if (ax instanceof OWLReflexiveObjectPropertyAxiom) {
            OWLObjectPropertyExpression p = ((OWLReflexiveObjectPropertyAxiom) ax).getProperty();
            out.add(one(df.getOWLClassAssertionAxiom(df.getOWLObjectComplementOf(df.getOWLObjectHasSelf(p)), fr.ind())));
        } else if (ax instanceof OWLIrreflexiveObjectPropertyAxiom) {
            OWLObjectPropertyExpression p = ((OWLIrreflexiveObjectPropertyAxiom) ax).getProperty();
            out.add(one(df.getOWLClassAssertionAxiom(df.getOWLObjectHasSelf(p), fr.ind())));
        } else if (ax instanceof OWLAsymmetricObjectPropertyAxiom) {
            OWLObjectPropertyExpression p = ((OWLAsymmetricObjectPropertyAxiom) ax).getProperty();
            OWLNamedIndividual x = fr.ind();
            OWLNamedIndividual y = fr.ind();
            out.add(one(df.getOWLObjectPropertyAssertionAxiom(p, x, y), df.getOWLObjectPropertyAssertionAxiom(p, y, x)));
        } else if (ax instanceof OWLDisjointObjectPropertiesAxiom) {
            List<OWLObjectPropertyExpression> ps = new ArrayList<>(((OWLDisjointObjectPropertiesAxiom) ax).getProperties());
            ps.sort(Comparator.comparing(Object::toString));
            for (int i = 0; i < ps.size(); i++)
                for (int j = i + 1; j < ps.size(); j++) {
                    OWLNamedIndividual x = fr.ind();
                    OWLNamedIndividual y = fr.ind();
                    out.add(one(df.getOWLObjectPropertyAssertionAxiom(ps.get(i), x, y), df.getOWLObjectPropertyAssertionAxiom(ps.get(j), x, y)));
                }
        } else if (ax instanceof OWLDataPropertyDomainAxiom) {
            OWLDataPropertyDomainAxiom a = (OWLDataPropertyDomainAxiom) ax;
            out.add(notSub(df.getOWLDataSomeValuesFrom(a.getProperty(), df.getTopDatatype()), a.getDomain(), df, fr));
        } else if (ax instanceof OWLDataPropertyRangeAxiom) {
            OWLDataPropertyRangeAxiom a = (OWLDataPropertyRangeAxiom) ax;
            out.add(notSub(df.getOWLThing(), df.getOWLDataAllValuesFrom(a.getProperty(), a.getRange()), df, fr));
        } else if (ax instanceof OWLFunctionalDataPropertyAxiom) {
            OWLDataPropertyExpression p = ((OWLFunctionalDataPropertyAxiom) ax).getProperty();
            out.add(one(df.getOWLClassAssertionAxiom(df.getOWLDataMinCardinality(2, p), fr.ind())));
        } else {
            throw new NoReduction("no reduction to an inconsistency question is implemented for "
                + ax.getAxiomType().getName());
        }
        return out;
    }

    /**
     * Axioms with anonymous individuals, read as existentials (OWL 2 Direct
     * Semantics) and rolled up into one class expression per connected tree.
     * A tree with a named individual a becomes ClassAssertion(not C, a); one
     * with none becomes SubClassOf(C, owl:Nothing). A named individual other
     * than the root becomes a nominal. A cycle has no rolled-up form.
     */
    static List<Goal> rollUp(List<OWLAxiom> axioms, OWLDataFactory df, Fresh fr) {
        Map<OWLIndividual, List<OWLClassExpression>> types = new HashMap<>();
        Map<OWLIndividual, List<OWLClassExpression>> dataParts = new HashMap<>();
        List<OWLObjectPropertyAssertionAxiom> edges = new ArrayList<>();
        Map<OWLIndividual, OWLIndividual> parent = new HashMap<>();
        List<String> unsupported = new ArrayList<>();
        for (OWLAxiom ax : axioms) {
            if (ax instanceof OWLClassAssertionAxiom) {
                OWLClassAssertionAxiom a = (OWLClassAssertionAxiom) ax;
                types.computeIfAbsent(a.getIndividual(), k -> new ArrayList<>()).add(a.getClassExpression());
                uf(parent, a.getIndividual());
            } else if (ax instanceof OWLObjectPropertyAssertionAxiom) {
                OWLObjectPropertyAssertionAxiom a = (OWLObjectPropertyAssertionAxiom) ax;
                edges.add(a);
                union(parent, a.getSubject(), a.getObject());
            } else if (ax instanceof OWLDataPropertyAssertionAxiom) {
                OWLDataPropertyAssertionAxiom a = (OWLDataPropertyAssertionAxiom) ax;
                dataParts.computeIfAbsent(a.getSubject(), k -> new ArrayList<>())
                    .add(df.getOWLDataHasValue(a.getProperty(), a.getObject()));
                uf(parent, a.getSubject());
            } else {
                unsupported.add(ax.getAxiomType().getName());
            }
        }
        List<Goal> goals = new ArrayList<>();
        if (!unsupported.isEmpty()) {
            Goal g = new Goal();
            g.label = "axioms with anonymous individuals of types " + unsupported;
            g.type = "AnonymousIndividuals";
            g.axioms = axioms;
            g.noReduction = "anonymous individuals in " + unsupported + " have no rolled-up form here";
            goals.add(g);
            return goals;
        }
        Map<OWLIndividual, List<OWLIndividual>> comps = new LinkedHashMap<>();
        List<OWLIndividual> all = new ArrayList<>(parent.keySet());
        all.sort(Comparator.comparing(Object::toString));
        for (OWLIndividual i : all) comps.computeIfAbsent(find(parent, i), k -> new ArrayList<>()).add(i);
        for (List<OWLIndividual> comp : comps.values()) {
            Set<OWLIndividual> members = new HashSet<>(comp);
            List<OWLAxiom> compAxioms = new ArrayList<>();
            for (OWLAxiom ax : axioms) {
                for (OWLIndividual i : ax.getIndividualsInSignature()) {
                    if (members.contains(i)) { compAxioms.add(ax); break; }
                }
                if (!compAxioms.contains(ax)) {
                    for (OWLAnonymousIndividual i : ax.getAnonymousIndividuals()) {
                        if (members.contains(i)) { compAxioms.add(ax); break; }
                    }
                }
            }
            Goal g = new Goal();
            g.type = "AnonymousIndividualTree";
            g.axioms = compAxioms;
            List<String> lbl = new ArrayList<>();
            for (OWLAxiom ax : compAxioms) lbl.add(ax.toString());
            Collections.sort(lbl);
            g.label = String.join(" ; ", lbl);
            OWLIndividual root = null;
            for (OWLIndividual i : comp) if (i.isNamed()) { root = i; break; }
            boolean namedRoot = root != null;
            if (root == null) root = comp.get(0);
            List<OWLObjectPropertyAssertionAxiom> compEdges = new ArrayList<>();
            for (OWLObjectPropertyAssertionAxiom e : edges) if (members.contains(e.getSubject())) compEdges.add(e);
            if (compEdges.size() != comp.size() - 1) {
                g.noReduction = "anonymous individuals do not form a tree (" + comp.size() + " individuals, "
                    + compEdges.size() + " edges), so there is no rolled-up form";
                goals.add(g);
                continue;
            }
            OWLClassExpression c = rolled(root, null, root, types, dataParts, compEdges, df, new HashSet<>());
            if (c == null) {
                g.noReduction = "anonymous individuals do not form a tree";
            } else if (namedRoot) {
                g.reductions = Collections.singletonList(one(df.getOWLClassAssertionAxiom(df.getOWLObjectComplementOf(c), root)));
            } else {
                g.reductions = Collections.singletonList(one(df.getOWLSubClassOfAxiom(c, df.getOWLNothing())));
            }
            goals.add(g);
        }
        return goals;
    }

    static OWLClassExpression rolled(OWLIndividual n, OWLObjectPropertyAssertionAxiom via, OWLIndividual root,
            Map<OWLIndividual, List<OWLClassExpression>> types, Map<OWLIndividual, List<OWLClassExpression>> dataParts,
            List<OWLObjectPropertyAssertionAxiom> edges, OWLDataFactory df, Set<OWLIndividual> seen) {
        if (!seen.add(n)) return null;
        Set<OWLClassExpression> parts = new HashSet<>();
        parts.addAll(types.getOrDefault(n, Collections.emptyList()));
        parts.addAll(dataParts.getOrDefault(n, Collections.emptyList()));
        if (n.isNamed() && !n.equals(root)) parts.add(df.getOWLObjectOneOf(n));
        for (OWLObjectPropertyAssertionAxiom e : edges) {
            if (e == via) continue;
            OWLIndividual other;
            OWLObjectPropertyExpression p;
            if (e.getSubject().equals(n)) { other = e.getObject(); p = e.getProperty(); }
            else if (e.getObject().equals(n)) { other = e.getSubject(); p = inv(e.getProperty()); }
            else continue;
            OWLClassExpression f = rolled(other, e, root, types, dataParts, edges, df, seen);
            if (f == null) return null;
            parts.add(df.getOWLObjectSomeValuesFrom(p, f));
        }
        if (parts.isEmpty()) return df.getOWLThing();
        if (parts.size() == 1) return parts.iterator().next();
        return df.getOWLObjectIntersectionOf(parts);
    }

    static void uf(Map<OWLIndividual, OWLIndividual> p, OWLIndividual i) { p.putIfAbsent(i, i); }

    static OWLIndividual find(Map<OWLIndividual, OWLIndividual> p, OWLIndividual i) {
        uf(p, i);
        while (!p.get(i).equals(i)) i = p.get(i);
        return i;
    }

    static void union(Map<OWLIndividual, OWLIndividual> p, OWLIndividual a, OWLIndividual b) {
        OWLIndividual ra = find(p, a), rb = find(p, b);
        if (!ra.equals(rb)) p.put(ra, rb);
    }

    /**
     * Write axioms as RDF/XML, with a declaration for every non-built-in
     * entity they use. An entity the premise types differently (a data
     * property, say) keeps the premise's declaration, so the two files mean
     * the same thing when a reasoner reads them together.
     */
    static void writeWithDeclarations(Set<OWLAxiom> axioms, String file, Set<OWLAxiom> context) throws Exception {
        OWLOntologyManager m = OWLManager.createOWLOntologyManager();
        OWLDataFactory df = m.getOWLDataFactory();
        OWLOntology o = m.createOntology();
        Set<OWLAxiom> all = new HashSet<>(axioms);
        for (OWLAxiom ax : axioms) {
            for (OWLEntity e : ax.getSignature()) {
                if (e.isBuiltIn()) continue;
                all.add(df.getOWLDeclarationAxiom(e));
            }
        }
        m.addAxioms(o, all);
        try (OutputStream os = new FileOutputStream(file)) {
            m.saveOntology(o, new RDFXMLDocumentFormat(), os);
        }
    }

    // ------------------------------------------------------------------
    // axioms / subset / convert / render
    // ------------------------------------------------------------------

    static List<OWLAxiom> stableAxioms(OWLOntology o) {
        List<OWLAxiom> axs = new ArrayList<>();
        for (OWLAxiom ax : closureAxioms(o)) {
            if (ax.isLogicalAxiom()) axs.add(ax);
        }
        axs.sort(Comparator.comparing(Object::toString));
        return axs;
    }

    static String axioms(String id, String importMap, String path) throws Exception {
        OWLOntologyManager m = manager(importMap);
        OWLOntology o = m.loadOntologyFromOntologyDocument(new File(path));
        List<String> s = new ArrayList<>();
        for (OWLAxiom ax : stableAxioms(o)) s.add(ax.toString());
        StringBuilder sb = new StringBuilder();
        sb.append("{\"id\":").append(q(id)).append(",\"status\":\"ok\"");
        appendArray(sb, "axioms", s);
        sb.append("}");
        return sb.toString();
    }

    static String subset(String id, String importMap, String path, String outFile, String idx) throws Exception {
        OWLOntologyManager m = manager(importMap);
        OWLOntology o = m.loadOntologyFromOntologyDocument(new File(path));
        List<OWLAxiom> axs = stableAxioms(o);
        Set<OWLAxiom> keep = new HashSet<>();
        if (!idx.isEmpty()) for (String i : idx.split(",")) keep.add(axs.get(Integer.parseInt(i.trim())));
        // Keep the original declarations of the entities still used, so a
        // property keeps the kind (object, data, annotation) the source gave it.
        Set<OWLEntity> used = new HashSet<>();
        for (OWLAxiom ax : keep) used.addAll(ax.getSignature());
        Set<OWLAxiom> out = new HashSet<>(keep);
        for (OWLAxiom ax : closureAxioms(o)) {
            if (ax instanceof OWLDeclarationAxiom && used.contains(((OWLDeclarationAxiom) ax).getEntity())) out.add(ax);
        }
        OWLDataFactory df = m.getOWLDataFactory();
        for (OWLEntity e : used) if (!e.isBuiltIn()) out.add(df.getOWLDeclarationAxiom(e));
        OWLOntologyManager m2 = OWLManager.createOWLOntologyManager();
        OWLOntology n = m2.createOntology();
        m2.addAxioms(n, out);
        try (OutputStream os = new FileOutputStream(outFile)) {
            m2.saveOntology(n, new RDFXMLDocumentFormat(), os);
        }
        StringBuilder sb = new StringBuilder();
        sb.append("{\"id\":").append(q(id)).append(",\"status\":\"ok\",\"file\":").append(q(outFile));
        sb.append(",\"fss\":").append(q(fss(m2, n))).append("}");
        return sb.toString();
    }

    static String convert(String id, String src, String dst) throws Exception {
        OWLOntologyManager m = manager("-");
        OWLOntology o;
        try {
            o = m.loadOntologyFromOntologyDocument(new File(src));
        } catch (Throwable t) {
            return "{\"id\":" + q(id) + ",\"status\":\"parse_error\",\"error\":" + q(cause(t)) + "}";
        }
        try (OutputStream os = new FileOutputStream(dst)) {
            m.saveOntology(o, new RDFXMLDocumentFormat(), os);
        }
        return "{\"id\":" + q(id) + ",\"status\":\"ok\",\"file\":" + q(dst) + "}";
    }

    static String render(String id, String path) throws Exception {
        OWLOntologyManager m = manager("-");
        OWLOntology o = m.loadOntologyFromOntologyDocument(new File(path));
        return "{\"id\":" + q(id) + ",\"status\":\"ok\",\"fss\":" + q(fss(m, o)) + "}";
    }

    static String fss(OWLOntologyManager m, OWLOntology o) throws Exception {
        FunctionalSyntaxDocumentFormat fmt = new FunctionalSyntaxDocumentFormat();
        // Short names for the vocabularies the corpora use most.
        fmt.setPrefix("ex:", "http://example.org/");
        fmt.setPrefix("g:", "http://oo-dl-differential.invalid/gen#");
        fmt.setPrefix("fresh:", FRESH);
        StringDocumentTarget t = new StringDocumentTarget();
        m.saveOntology(o, fmt, t);
        return t.toString();
    }

    // ------------------------------------------------------------------
    // JSON
    // ------------------------------------------------------------------

    static long ms(long startNs) { return (System.nanoTime() - startNs) / 1_000_000L; }

    /**
     * Set when any request saw an OutOfMemoryError, whoever caught it. The
     * heap may be held by a HermiT thread that a hard cap abandoned, so the
     * answer is not about the ontology asked, and the JVM is not fit to go on.
     */
    static volatile boolean OUT_OF_MEMORY = false;

    static String cause(Throwable t) {
        if (t == null) return "unknown";
        Throwable c = t;
        if (c instanceof OutOfMemoryError) OUT_OF_MEMORY = true;
        while (c.getCause() != null && c.getCause() != c) {
            c = c.getCause();
            if (c instanceof OutOfMemoryError) OUT_OF_MEMORY = true;
        }
        String msg = c.getClass().getSimpleName() + ": " + c.getMessage();
        if (c != t) msg = t.getClass().getSimpleName() + " <- " + msg;
        return msg.length() > 600 ? msg.substring(0, 600) : msg;
    }

    static void appendArray(StringBuilder sb, String key, List<String> items) {
        sb.append(",\"").append(key).append("\":[");
        for (int i = 0; i < items.size(); i++) {
            if (i > 0) sb.append(",");
            sb.append(q(items.get(i)));
        }
        sb.append("]");
    }

    static void appendCounts(StringBuilder sb, String key, Map<String, Integer> counts) {
        sb.append(",\"").append(key).append("\":{");
        boolean first = true;
        for (Map.Entry<String, Integer> e : counts.entrySet()) {
            if (!first) sb.append(",");
            first = false;
            sb.append(q(e.getKey())).append(":").append(e.getValue());
        }
        sb.append("}");
    }

    static String q(String s) {
        if (s == null) return "null";
        StringBuilder b = new StringBuilder("\"");
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            switch (c) {
                case '"': b.append("\\\""); break;
                case '\\': b.append("\\\\"); break;
                case '\n': b.append("\\n"); break;
                case '\r': b.append("\\r"); break;
                case '\t': b.append("\\t"); break;
                default:
                    if (c < 0x20) b.append(String.format("\\u%04x", (int) c));
                    else b.append(c);
            }
        }
        return b.append('"').toString();
    }
}
