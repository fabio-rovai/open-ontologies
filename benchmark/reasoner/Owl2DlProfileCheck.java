/*
 * Ground truth for tests/owl2_dl_global_restrictions_test.rs: the OWL 2 DL
 * profile violations the OWL API's OWL2DLProfile reports for each file named
 * on the command line.
 *
 * For each file it prints a FILE line, then FORMAT, one UNPARSED line per
 * triple the RDF parser could not map, one GUESSED line per declaration the
 * parser guessed, one VIOLATION line per violation (the violation class, then
 * its message), and a VERDICT line (IN_OWL2_DL or NOT_OWL2_DL, and the count).
 * A file it cannot load prints LOAD_ERROR instead.
 *
 * Imports are never fetched: every import IRI is mapped to a missing local
 * file and missing imports are ignored, so the verdict is about the document
 * alone, which is what the owl-dl path reasons over.
 *
 * The verdicts in the test were produced with OWL API 5.5.1 (owlapi-api,
 * -impl, -parsers, -apibinding, -oboformat and -tools) on a classpath with
 * guava 33.5.0-jre, failureaccess 1.0.1, caffeine 3.1.8, jsr305, slf4j-api and
 * slf4j-nop 2.0.20, commons-io 2.15.1, commons-rdf-api 0.5.0, hppcrt 0.7.5,
 * javax.inject 1 and xz 1.9. The 4.5.29 jars setup_jars.sh fetches are not
 * the version used.
 *
 * Usage:
 *   javac -cp "$CP" Owl2DlProfileCheck.java
 *   java -cp ".:$CP" Owl2DlProfileCheck $(git ls-files '*.ttl' '*.owl' '*.rdf' '*.nt')
 */

import java.io.File;
import java.util.ArrayList;
import java.util.List;
import java.util.TreeSet;

import org.semanticweb.owlapi.apibinding.OWLManager;
import org.semanticweb.owlapi.io.FileDocumentSource;
import org.semanticweb.owlapi.io.OWLOntologyLoaderMetaData;
import org.semanticweb.owlapi.io.RDFParserMetaData;
import org.semanticweb.owlapi.model.IRI;
import org.semanticweb.owlapi.model.MissingImportHandlingStrategy;
import org.semanticweb.owlapi.model.OWLDocumentFormat;
import org.semanticweb.owlapi.model.OWLOntology;
import org.semanticweb.owlapi.model.OWLOntologyLoaderConfiguration;
import org.semanticweb.owlapi.model.OWLOntologyManager;
import org.semanticweb.owlapi.profiles.OWL2DLProfile;
import org.semanticweb.owlapi.profiles.OWLProfileReport;
import org.semanticweb.owlapi.profiles.OWLProfileViolation;

public class Owl2DlProfileCheck {
    public static void main(String[] args) throws Exception {
        for (String path : args) {
            OWLOntologyManager m = OWLManager.createOWLOntologyManager();
            m.getIRIMappers().clear();
            m.getIRIMappers().add(iri -> IRI.create(new File("/nonexistent-import")));
            OWLOntologyLoaderConfiguration conf = new OWLOntologyLoaderConfiguration()
                .setMissingImportHandlingStrategy(MissingImportHandlingStrategy.SILENT)
                .setReportStackTraces(false);
            System.out.println("FILE\t" + path);
            OWLOntology ont;
            try {
                ont = m.loadOntologyFromOntologyDocument(new FileDocumentSource(new File(path)), conf);
            } catch (Throwable e) {
                String msg = String.valueOf(e.getMessage());
                System.out.println("LOAD_ERROR\t" + e.getClass().getSimpleName() + "\t"
                    + msg.substring(0, Math.min(300, msg.length())).replace('\n', ' '));
                continue;
            }
            OWLDocumentFormat fmt = m.getOntologyFormat(ont);
            System.out.println("FORMAT\t" + (fmt == null ? "?" : fmt.getKey()));
            if (fmt != null && fmt.getOntologyLoaderMetaData().isPresent()) {
                OWLOntologyLoaderMetaData md = fmt.getOntologyLoaderMetaData().get();
                if (md instanceof RDFParserMetaData) {
                    RDFParserMetaData rmd = (RDFParserMetaData) md;
                    TreeSet<String> unparsed = new TreeSet<>();
                    rmd.getUnparsedTriples().forEach(t -> unparsed.add(t.toString()));
                    for (String t : unparsed) {
                        System.out.println("UNPARSED\t" + t);
                    }
                    TreeSet<String> guessed = new TreeSet<>();
                    rmd.getGuessedDeclarations().entries()
                        .forEach(e -> guessed.add(e.getKey() + " " + e.getValue().getSimpleName()));
                    for (String g : guessed) {
                        System.out.println("GUESSED\t" + g);
                    }
                }
            }
            OWLProfileReport report = new OWL2DLProfile().checkOntology(ont);
            List<String> lines = new ArrayList<>();
            for (OWLProfileViolation v : report.getViolations()) {
                lines.add("VIOLATION\t" + v.getClass().getSimpleName() + "\t"
                    + v.toString().replace('\n', ' '));
            }
            lines.stream().sorted().forEach(System.out::println);
            System.out.println("VERDICT\t" + (report.isInProfile() ? "IN_OWL2_DL" : "NOT_OWL2_DL")
                + "\t" + report.getViolations().size());
        }
    }
}
