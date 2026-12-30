import java.util.List;
import java.util.Map;

public final class EJLCompanionTest {
    private static final String OUTLINE = """
            C₁ The deadline may have been missed (bib:Manual) (ejl:clock.Coverage).
                D₁ The deadline is five seconds (def:clock.Deadline).
                C₁₂ The log can omit a timely receipt.
                    G₁ The recorded time is 5.2 (ejl:clock.Coverage, ejl:clock.Error).
                        UC₁ The clock can drift (ejl:clock.Error).
                W₁ A gap can conceal earlier receipts (knowledge:clock.Log, ejl:clock.Coverage).
            """;
    private static final String BACKGROUND = """
            discipline Timing {
                concept Deadline { definition def:clock.Deadline applies_to [clock.C1] }
                proposition Coverage {
                    statement "The log can omit a timely receipt."
                    requires [Deadline]
                    justification "A gap can obscure an earlier entry."
                    source [Manual]
                    scope "Logs with gaps."
                    applies_to [clock.C1, clock.C12]
                }
                proposition Error {
                    statement "Clock error can change a verdict."
                    justification "The event could occur on either side of the deadline."
                    scope "Error intervals spanning the deadline."
                    applies_to [clock.C12]
                }
            }
            """;
    private static List<EJLCompanion.Link> check(String text, String background) {
        return EJLCompanion.resolve("clock", new ETOReferences.Source("clock.eto", text),
                new EJLReferences.Source("clock.ejl", background),
                Map.of("Manual", EJLReferences.Kind.SOURCE, "def:clock.Deadline", EJLReferences.Kind.DEFINITION,
                       "clock.C9", EJLReferences.Kind.CLAIM));
    }

    private static void reject(String text, String background, String message) {
        try {
            check(text, background);
            throw new AssertionError("Accepted invalid companion expecting " + message);
        } catch (IllegalArgumentException expected) {
            if (!expected.getMessage().contains(message)) throw expected;
        }
    }

    public static void main(String[] args) {
        var links = check(OUTLINE, BACKGROUND);
        if (!links.stream().map(l -> l.claim() + "/" + l.proposition()).toList().equals(
                List.of("clock.C1/Coverage", "clock.C12/Coverage", "clock.C12/Error",
                        "clock.C12/Error", "clock.C1/Coverage"))
                || !links.get(3).site().label().equals("UC₁")
                || !links.get(0).target().toString().equals("clock.ejl:3:17")) {
            throw new AssertionError("Wrong locations, order or containing claims " + links);
        }
        String annotated = OUTLINE.replace("ejl:clock.Coverage",
                "stage:clock.Check, ejl:clock.Coverage, bias:H03.06, failure:X04");
        if (!check(annotated, BACKGROUND).stream().map(EJLCompanion.Link::proposition).toList()
                .equals(links.stream().map(EJLCompanion.Link::proposition).toList())) {
            throw new AssertionError("Progression references changed EJL links");
        }
        reject(OUTLINE.replace("clock.Error", "clock.Deadline"), BACKGROUND, "unique proposition");
        reject(OUTLINE.replace("clock.Error", "clock.Other"), BACKGROUND, "unique proposition");
        reject(OUTLINE.replace("clock.Error", "other.Error"), BACKGROUND, "wrong topic");
        reject(OUTLINE, BACKGROUND.replace("[clock.C12]", "[clock.C1]"), "applying to clock.C12");
        reject(OUTLINE.replace("ejl:clock.Coverage, ", ""), BACKGROUND, "missing ejl:clock.Coverage");
        reject(OUTLINE.replace("clock.Error", "clock.Error, ejl:clock.Error"), BACKGROUND, "repeated");
        reject(OUTLINE, BACKGROUND.replace("clock.C12", "clock.C9"), "expected CLAIM");
        reject(OUTLINE, BACKGROUND.replace("source [Manual]", "source [Missing]"), "expected SOURCE");
        reject(OUTLINE, BACKGROUND + """
                discipline Other {
                    proposition Coverage { statement "A." justification "B." scope "C." }
                }
                """, "unique proposition");
        System.out.println("ETO and EJL companion checks passed.");
    }
}
