import org.antlr.v4.runtime.BaseErrorListener;
import org.antlr.v4.runtime.CharStreams;
import org.antlr.v4.runtime.CommonTokenStream;
import org.antlr.v4.runtime.RecognitionException;
import org.antlr.v4.runtime.Recognizer;
import org.antlr.v4.runtime.misc.ParseCancellationException;

/** Run against temporary recognisers with tools/regenerate-parser.sh --check. */
public final class ETOGrammarTest {
    private static final BaseErrorListener ERRORS = new BaseErrorListener() {
        @Override
        public void syntaxError(Recognizer<?, ?> source, Object token, int line, int column,
                                String message, RecognitionException cause) {
            throw new ParseCancellationException(line + ":" + (column + 1) + " " + message);
        }
    };

    private static ETOParser.DocumentContext parse(String text) {
        var lexer = new ETOLexer(CharStreams.fromString(text));
        lexer.removeErrorListeners();
        lexer.addErrorListener(ERRORS);
        var parser = new ETOParser(new CommonTokenStream(lexer));
        parser.removeErrorListeners();
        parser.addErrorListener(ERRORS);
        var tree = parser.document();
        if (!parser.isMatchedEOF() || !tree.getText().equals(text + "<EOF>")) {
            throw new AssertionError("Incomplete or lossy parse of " + text);
        }
        return tree;
    }

    public static void main(String[] args) {
        parse("C₁ x");
        parse("C₁ G₇ mentions x ∈ 𝒟 and (0, 1].\r\n    G₇ x = 1\r\n");
        String proposition = "The temperature at sampling was below the limit (G₁, A₁, fig:meter)";
        var tree = parse("""
                C₁ %s (eal:meter.C1, lean:Meter.Read.low, z3:meter.W1, finite:meter.case_1).
                    D₁ The limit is 20 °C.
                    A₁ The absolute error is at most 1 °C.
                    G₁ The display shows 18 °C.
                        UM₁ A photograph shows 18.9 °C.
                    W₁ For a current reading the upper bound is 19 °C.
                        B₁ Adding the error bound to the reading gives 19 °C.
                        UC₁ The sample may be stale.
                            C₁₂ The timestamp precedes the test.
                    Q₁ The conclusion concerns the sampling instant.
                    R₁ A reference probe measured 21 °C at that instant.
                """.formatted(proposition));
        var body = tree.root().body();
        var refs = body.annotation().reference();
        if (tree.entry().size() != 10 || tree.entry(7).start.getCharPositionInLine() != 12
                || !tree.entry(7).label().getText().equals("C₁₂")
                || !body.proposition().getText().equals(proposition)
                || body.proposition().atom().stream().noneMatch(a -> a.MENTION() != null)
                || body.proposition().atom().stream().noneMatch(a -> a.ANCHOR_TAG() != null)
                || refs.size() != 4
                || !(refs.get(0) instanceof ETOParser.EalReferenceContext)
                || !(refs.get(1) instanceof ETOParser.LeanReferenceContext)
                || !(refs.get(2) instanceof ETOParser.Z3ReferenceContext)
                || !(refs.get(3) instanceof ETOParser.FiniteReferenceContext)) {
            throw new AssertionError("Unexpected ETO structure");
        }
        for (String bad : new String[] {
                "", "C₂ x", "C₁ x\nC₂ y", "C₁ x\n        W₁ y", "C₁ x\n  G₁ y",
                "C₁ x\n    X₁ y", "C₁ x\n    G1 y", "C₁ x\n    A₀ y", "C₁ x\n    UC₀₁ y",
                "C₁  x", "C₁ ", "C₁ x ", "C₁ x\ty", "C₁ x\n\n", "C₁ x\ntrailing",
                "C₁ x (lean:Only).", "C₁ x (eal:a.1b).", "C₁ x (z3:t.c,finite:t.f).",
                "C₁ x (lean:A.B)", "C₁ x (finite:t.check). More."
        }) {
            try {
                parse(bad);
                throw new AssertionError("Accepted invalid ETO " + bad);
            } catch (ParseCancellationException expected) {
                // Both lexer and parser errors must prevent a recovered tree escaping.
            }
        }
        System.out.println("ETO grammar checks passed.");
    }
}
