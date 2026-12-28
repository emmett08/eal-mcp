import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.stream.Collectors;
import org.antlr.v4.runtime.misc.ParseCancellationException;

/** Bind the worked EJL example and test each formula against the stipulated cases. */
public final class J0EvaluationTest {
    private final EJLReferences.Source source;
    private final Map<String, EJLReferences.Kind> catalogue;

    private J0EvaluationTest(Path directory) throws IOException {
        source = new EJLReferences.Source("resistor.ejl", Files.readString(directory.resolve("resistor.ejl")));
        catalogue = J0Evaluation.catalogue(Files.readAllLines(directory.resolve("resistor.catalogue")));
    }

    private J0Evaluation.Analysis analyse(String text) {
        return J0Evaluation.analyse(source, new EJLReferences.Source("test.j0", text), catalogue);
    }

    private static void check(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }

    private static void verifyCases(J0Evaluation.Analysis analysis) {
        check(analysis.owner().equals("Circuits.InstalledResistance"), "wrong assertion");
        var labels = List.of("statement value", "reason 1", "reason 2", "reliance 1 value",
                "reliance 1 reason", "check underminer", "check undercutter", "check rebuttal", "check factivity");
        check(analysis.tests().stream().map(J0Evaluation.Test::label).toList().equals(labels), "wrong queries");

        // Each set lists exactly the queries that hold. A challenge alone does not withdraw evidence.
        var expected = Map.of(
                "BothTests", Set.of("statement value", "reason 1", "reason 2", "reliance 1 value",
                        "reliance 1 reason", "check factivity"),
                "MeterChallenged", Set.of("reason 1", "reliance 1 reason", "check undercutter"),
                "TransferWithdrawn", Set.of("check undercutter", "check factivity"),
                "SecondTest", Set.of("statement value", "reason 2", "reliance 1 value",
                        "reliance 1 reason", "check undercutter", "check factivity"),
                "Overcurrent", Set.of("statement value", "reason 1", "reason 2", "check factivity"),
                "ConflictingReports", Set.of("reason 1", "reliance 1 reason", "check underminer", "check rebuttal"));
        check(analysis.cases().size() == expected.size(), "wrong case count");
        for (var scenario : analysis.cases()) {
            var actual = analysis.tests().stream().filter(t -> scenario.model().holds(t.formula()))
                    .map(J0Evaluation.Test::label).collect(Collectors.toSet());
            check(actual.equals(expected.get(scenario.name())), scenario.name() + " held " + actual);
        }
    }

    private void reject(String text, String diagnostic) {
        try {
            analyse(text);
            throw new AssertionError("accepted input despite " + diagnostic);
        } catch (IllegalArgumentException error) {
            check(error.getMessage().contains(diagnostic), error.getMessage());
        }
    }

    private void rejectSyntax(String text) {
        try {
            analyse(text);
            throw new AssertionError("accepted malformed J0 input");
        } catch (ParseCancellationException error) {
            check(error.getMessage().startsWith("test.j0:"), error.getMessage());
        }
    }

    private void verifyBindings(String text) {
        reject(text.replace("revision \"", "revision \"0"), "EJL revision mismatch");
        reject(text.replace("meter : M", "meter : " + "!".repeat(80) + "M"), "expression limit");
        reject(text.replace("InstalledResistance", "Missing"), "unknown EJL assertion");
        reject(text.replace("eal:bench.C1", "eal:bench.C2"), "expected EJL binding eal:bench.C1");
        reject(text.replace("eal:bench.MeterArgument", "local"), "expected EJL binding eal:bench.MeterArgument");
        reject(text.replace("eal:bench.PowerArgument", "eal:bench.MeterArgument"),
                "expected EJL binding eal:bench.PowerArgument");
        reject(text.replace("as B by", "as R by"), "decision's own proposition");
        reject(text.replace("false [L, B]", "false [L]"), "assign every atom exactly one truth value");
        reject(text.replace("false [L, B]", "false [L, B, R]"), "assign every atom exactly one truth value");
        reject(text.replace("meter : M", "meter : Unknown"), "unknown atom Unknown");
        reject(text.replace("(transfer * meter)", "(transfer * missing)"), "undeclared term missing");
        reject(text.replace("use [meter,", "use [missing,"), "unknown name missing");
        rejectSyntax(text.replace("meter : M", "meter : (M -> )"));
        rejectSyntax(text + "garbage");
        rejectSyntax(text + "@");
    }

    private void verifyDistinction() {
        var result = analyse("""
                evaluate Circuits.Resistance.ReadingAndIdentity
                statement local as P
                justification local by countermodel
                atom P "An accurate reading can refer to another part."
                evidence countermodel : P
                case WrongPart { use [countermodel] true [P] false [] }
                """);
        check(result.owner().equals("Circuits.Resistance.ReadingAndIdentity"), "wrong distinction");
        check(result.tests().size() == 2 && result.cases().size() == 1, "unexpected distinction bindings");
        check(result.tests().stream().allMatch(t -> result.cases().get(0).model().holds(t.formula())),
                "missing local statement or reason");
    }

    public static void main(String[] args) throws IOException {
        var directory = Path.of("examples/ejl");
        var test = new J0EvaluationTest(directory);
        var text = Files.readString(directory.resolve("resistor.j0"));
        verifyCases(test.analyse(text));
        test.verifyBindings(text);
        test.verifyDistinction();
        System.out.println("J0 integration checks passed.");
    }
}
