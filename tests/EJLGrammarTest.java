import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;

import org.antlr.v4.runtime.misc.ParseCancellationException;

/** Run with tools/regenerate-parser.sh --check. All external entries are synthetic. */
public final class EJLGrammarTest {
    private static final Map<String, EJLReferences.Kind> CATALOGUE = Map.of(
            "def:bench.Resistance", EJLReferences.Kind.DEFINITION,
            "eal:bench.ErrorBound", EJLReferences.Kind.DEFINITION,
            "eal:bench.C1", EJLReferences.Kind.CLAIM,
            "eal:bench.C2", EJLReferences.Kind.CLAIM,
            "component-test.C3", EJLReferences.Kind.CLAIM,
            "eal:bench.MeterArgument", EJLReferences.Kind.ARGUMENT,
            "eal:bench.PowerArgument", EJLReferences.Kind.ARGUMENT,
            "BenchLog", EJLReferences.Kind.SOURCE,
            "Calibration-17", EJLReferences.Kind.SOURCE,
            "LoadTest", EJLReferences.Kind.SOURCE);

    private static EJLReferences.Source source(String text) {
        return new EJLReferences.Source("test.ejl", text);
    }

    private static void check(boolean ok, String reason) {
        if (!ok) throw new AssertionError(reason);
    }

    private static void badSyntax(String text) {
        try {
            EJLReferences.parse(source(text));
            throw new AssertionError("Parsed malformed input: " + text);
        } catch (ParseCancellationException ex) {
            check(ex.getMessage().startsWith("test.ejl:"), ex.getMessage());
        }
    }

    private static void badReference(String text, String reason) {
        try {
            EJLReferences.resolve(List.of(source(text)), CATALOGUE);
            throw new AssertionError("Accepted " + text);
        } catch (IllegalArgumentException ex) {
            String message = ex.getMessage();
            check(message.startsWith("test.ejl:") && message.contains(reason), message);
        }
    }

    public static void main(String[] args) throws IOException {
        String resistor = Files.readString(Path.of("examples/ejl/resistor.ejl"));
        checkRelations(resistor);
        checkPrerequisites();
        checkSyntax();
        badReference(resistor.replace("bench.MeterArgument", "bench.C1"), "expected ARGUMENT");
        badReference(resistor.replace("bench.PowerArgument", "bench.ErrorBound"), "expected ARGUMENT");
        badReference(resistor.replace("bench.C1", "bench.MeterArgument"), "expected CLAIM");
        badReference(resistor.replace("bench.ErrorBound", "bench.C1"), "expected DEFINITION");
        badReference(resistor.replace("component-test.C3", "component-test.C4"), "no entry");
        badReference(resistor.replace("LoadTest", "MissingSource"), "expected SOURCE");
        badReference(resistor.replace("LoadTest", "LoadTest, LoadTest"), "repeated reference");
        badReference(resistor.replace("bench.C2", "bench.C2, eal:bench.C2"), "repeated reference");
        System.out.println("EJL grammar and reference checks passed.");
    }

    private static void checkRelations(String text) {
        var tree = EJLReferences.parse(source(text));
        check(tree.EOF() != null && tree.start.getInputStream().toString().equals(text), "lost input");
        var concept = tree.discipline(0).concept(0);
        var distinction = concept.distinction(0).assertion();
        check(distinction.justification(0).example().size() == 1 && distinction.reliance().isEmpty(),
                "illustration supplied a decision");
        var assertion = tree.discipline(0).proposition(0).assertion();
        var reasons = assertion.justification();
        check(reasons.size() == 2
                && reasons.get(0).challenge(0) instanceof EJLParser.UnderminerContext
                && reasons.get(0).challenge(1) instanceof EJLParser.UndercutterContext
                && reasons.get(1).challenge().isEmpty()
                && assertion.rebuttal().size() == 1, "wrong target for challenge");
        check(reasons.get(0).source().key().size() == 2
                && reasons.get(1).source().key(0).getText().equals("LoadTest"), "sources conflated");
        check(assertion.reliance().size() == 1
                && assertion.reliance(0).scope().TEXT().getText().contains("1 A"), "missing decision scope");

        var links = EJLReferences.resolve(List.of(source(text)), CATALOGUE).links();
        var support = links.stream().filter(l -> l.relation() == EJLReferences.Relation.JUSTIFICATION)
                .map(EJLReferences.Link::target).toList();
        check(support.equals(List.of("eal:bench.MeterArgument")), "background counted as support");
        check(links.stream().anyMatch(l -> l.relation() == EJLReferences.Relation.RELIANCE
                && l.target().equals("eal:bench.PowerArgument")), "lost reliance argument");
        check(links.stream().anyMatch(l -> l.owner().equals("Circuits.Resistance.ReadingAndIdentity")
                && l.relation() == EJLReferences.Relation.APPLIES_TO
                && l.target().equals("component-test.C3")), "missing ETO link");
    }

    private static void checkPrerequisites() {
        String first = """
                discipline Review {
                    concept Bound { definition "An upper limit." requires [Reading, Lab.Unit] }
                    concept Reading { definition "The indicated value." requires [Lab.Unit] }
                }
                """;
        String second = "discipline Lab { concept Unit { definition \"A unit of measure.\" } }";
        var index = EJLReferences.resolve(List.of(source(first), new EJLReferences.Source("lab.ejl", second)),
                Map.of());
        check(index.conceptOrder().equals(List.of("Lab.Unit", "Review.Reading", "Review.Bound")),
                "prerequisites must precede use, including shared and forward references");
        check(index.links().get(0).at().equals(new EJLReferences.Location("test.ejl", 2, 60)),
                "wrong source location: " + index.links().get(0));
        badReference(first, "expected a concept");
        badReference(first + second.replace("measure.\"", "measure.\" requires [Review.Bound]"), "cycle");
        badReference(first.replace("Reading, Lab.Unit", "Bound") + second, "cycle");
        badReference(first.replace("Reading, Lab.Unit", "Reading, Review.Reading"), "repeated reference");
        badReference(first.replace("concept Reading", "concept Bound"), "duplicate Review.Bound");
        badReference(first + first, "duplicate Review");
        badReference("""
                discipline D {
                    concept A { definition "A." requires [P] }
                    proposition P { statement "P." justification "Reason." scope "Case." }
                }
                """, "expected a concept");
        badReference("discipline D { concept A { definition \"   \" } }", "blank text");
    }

    private static void checkSyntax() {
        String outline = """
                /* A fallible reason. */
                discipline Epistemology {
                    concept EpistemicJustification {
                        definition "Grounds for accepting
                            a proposition as true."
                        requires [Proposition, Belief, Truth, Evidence]
                        distinction JustificationAndTruth {
                            proposition "A justified belief can be false."
                            justification "The available evidence may fit more than one explanation."
                            example "The label reads \\"R1\\" on two different boards."
                            source [ArtemovFittingJustificationLogic]
                            scope "Fallible empirical justification."
                            applies_to [judgement.C3, judgement.C4]
                        }
                    }
                }
                """;
        var parsed = EJLReferences.parse(source(outline));
        var reformatted = EJLReferences.parse(source(outline.replace("\n", "\r\n")));
        check(parsed.getText().equals(reformatted.getText().replace("\r\n", "\n")), "line endings");
        EJLReferences.parse(source("discipline D { concept X { definition eal:sample-rate.Meter.X } }"));
        badSyntax("");
        badSyntax("discipline Empty {}");
        badSyntax(outline + " trailing");
        badSyntax(outline + " @");
        badSyntax(outline + " /*");
        badSyntax(outline.replace("Grounds", "\\q"));
        badSyntax(outline.replace("requires", "definition \"Another.\" requires"));
        badSyntax(outline.replace("Proposition, Belief, Truth, Evidence", ""));
        badSyntax(outline.replace("judgement.C3", "judgement.C03"));
        badSyntax(outline.replace("judgement.C4", "judgement.G4"));
        badSyntax(outline.replace("judgement.C4", "judgement.C4,"));
        badSyntax(outline.replace("justification \"The", "example \"The"));
        badSyntax(outline.replace("scope \"Fallible", "example \"Fallible"));
        badSyntax("discipline D { concept X { definition \"x\" justification \"why\" } }");
        String start = "discipline D { proposition P { statement \"p\" justification \"j\" scope \"s\" ";
        badSyntax(start + "defeater undercutter \"reason\" }}");
        badSyntax(start + "reliance \"decide\" { justification \"asserted\" scope \"s\" } }}");
        badSyntax(start + "reliance \"decide\" { justification eal:m.A } }}");
    }
}
