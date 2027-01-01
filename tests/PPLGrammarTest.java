import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;

import org.antlr.v4.runtime.misc.ParseCancellationException;

/** PPL/1 syntax and companion indexes. Instructional validity is a separate pass. */
public final class PPLGrammarTest {
    private static final String DIGEST = "abc01234".repeat(8);
    private static final String HEADER = "PPL/1 plan plan contract \"" + DIGEST + "\" {";

    private static void check(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }

    private static String plan(String step) {
        return HEADER + "\n  unit unit {\n    " + step + "\n  }\n}";
    }

    private static void reject(String mode, String source, String expected) {
        try {
            PPLFrontend.run(mode, source);
            throw new AssertionError("Accepted invalid " + mode + " input " + source);
        } catch (IllegalArgumentException | ParseCancellationException ex) {
            check(ex.getMessage().matches("(?s)<stdin>:[1-9][0-9]*:[1-9][0-9]* .*")
                    && ex.getMessage().contains(expected), "Wrong diagnostic " + ex);
        }
    }

    private static void roundTrip() {
        String source = HEADER + """

                  unit plan {
                    // The words naming roles and fields also work as IDs.
                    problem problem "Read \\"D14\\".\\nThen check D11 // short."
                        sources ["eto:board.G2"] needs [];
                    define term "Scan bit" term scan-bit components [bit] needs [bit];
                    question question "Does it follow?" needs [problem];
                    apply apply "Scope \\\\ and Ω \\uD835\\uDC9C" premises {y: "B", x: "A"}
                        result "th:factor" needs [term, question];
                  }
                  unit unit {
                    answer answer "No." finding apply question question needs [question, apply];
                    conclude conclude "Review." history [answer] needs [answer];
                  }
                  shortcut term to apply;
                }
                """;
        var before = PPLReader.parse("plan.ppl", source);
        var first = before.units().get(0).steps().get(0);
        check(first.line() == 4 && first.column() == 5, "Source location");
        check(first.text().equals("Read \"D14\".\nThen check D11 // short."), "String decoding");
        check(before.units().get(0).steps().get(3).text().equals("Scope \\ and Ω 𝒜"), "Surrogates");
        String formatted = PPLFrontend.run("format", source);
        check(formatted.contains("premises {x: \"A\", y: \"B\"}"), "Canonical key order");
        check(formatted.contains("needs []\n      sources [\"eto:board.G2\"]"), "Field order");
        check(formatted.equals(PPLFrontend.run("format", formatted)), "Format idempotence");
        var after = PPLReader.parse("formatted.ppl", formatted);
        check(before.name().equals(after.name()) && before.contract().equals(after.contract())
                && before.shortcuts().equals(after.shortcuts()) && before.units().size() == after.units().size(),
                "Plan identity");
        for (int i = 0; i < before.units().size(); i++) {
            var a = before.units().get(i);
            var b = after.units().get(i);
            check(a.name().equals(b.name()) && a.steps().size() == b.steps().size(), "Unit identity");
            for (int j = 0; j < a.steps().size(); j++) {
                var x = a.steps().get(j);
                var y = b.steps().get(j);
                check(x.role().equals(y.role()) && x.id().equals(y.id()) && x.text().equals(y.text())
                        && x.fields().equals(y.fields()), "Changed step " + x.id());
            }
        }
        String json = PPLFrontend.run("parse", source);
        check(json.contains("\"line\":4,\"column\":5") && json.contains("\"needs\":[]")
                && json.contains("\"shortcuts\":[[\"term\", \"apply\"]]"), "Missing JSON fields");
    }

    private static void references() throws IOException {
        var sites = PPLFrontend.eto(Files.readString(Path.of("examples/eto/board.eto")));
        var anchors = sites.values().stream().flatMap(List::stream).toList();
        check(anchors.stream().map(a -> a.split(":")[0]).distinct().count() == 11, "Anchor families");
        var event = PPLReader.parse("test.ppl", plan("problem board \"Read\" anchors ["
                + String.join(", ", anchors) + "];")).units().get(0).steps().get(0);
        check(event.fields().get("anchors").equals(new PPLReader.Sequence(anchors, false)), "Anchor identity");
        PPLFrontend.run("parse", plan("challenge risk \"Check\" anchors [failure:F27.12, "
                + "bias:example.Limit, failure:example._issue, mitigation:example.Compare, "
                + "interaction:example.Assent];"));
        var extended = List.of("risk:board.Review", "fallacy:RA006", "interacts:board.Selection",
                "mitigates:board.Review", "remains:board.Review", "assessment:board.Trial");
        String sample = plan("challenge concern \"Check\" anchors [" + String.join(", ", extended) + "];");
        String canonical = PPLFrontend.run("format", sample);
        var reloaded = PPLReader.parse("roundtrip.ppl", canonical).units().get(0).steps().get(0);
        check(reloaded.fields().get("anchors").equals(new PPLReader.Sequence(extended, false)),
                "All six risk references round-trip in order, including leading zeroes");
        check(canonical.equals(PPLFrontend.run("format", canonical)), "Stable risk references");
        var labels = PPLFrontend.eto("C₁ A.\n    UC₁₂ Check it (ejl:board.Claim).");
        check(labels.equals(Map.of("C1", List.of(), "UC12", List.of("ejl:board.Claim"))), "ETO labels");
        String owners = PPLFrontend.run("owners", """
                C₁ First.
                    G₁ Ground.
                        C₁₂ Subargument.
                            W₁ Reason.
                                UM₂ Challenge.
                            G₂ Sibling.
                    UC₁ Return.
                """);
        check(owners.equals("{\"C1\":[\"C1\"],\"G1\":[\"C1\"],\"C12\":[\"C12\"],"
                + "\"W1\":[\"C12\"],\"UM2\":[\"C12\"],\"G2\":[\"C12\"],\"UC1\":[\"C1\"]}\n"),
                "Nearest claim after a nested subargument");
        var props = PPLFrontend.ejl(Files.readString(Path.of("examples/ejl/resistor.ejl")));
        check(props.equals(Map.of("InstalledResistance", List.of("component-test.C3", "eal:bench.C2"))),
                "EJL proposition sites");
        reject("eto", "C₁ A.\n    G₁ B.\n    G₁ C.", "duplicate ETO label");
        reject("eto", "C₁ A (stage:t.A, stage:t.A).", "duplicate ETO reference");
        reject("eto", "C₁ A (question:t.A).\n    G₁ B (question:t.A).", "duplicate ETO question");
        reject("eto", "C₁ A (assumption:meter.Stable@1).", "only A");
        reject("eto", "C₁ A (math:power.Loss@1, def:power.Loss).", "only D");
        reject("eto", "C₁ A.\n    A₁ B (math:meter.Bound@1).", "only C or D");
        reject("eto", "C₁ A.\n    D₁ B (math:meter.Temp@1, def:meter.Other).", "def:meter.Temp");
        reject("eto", "C₁ A (math:m.Limit@1).\n    C₂ B (math:m.Limit@2).", "already declared");
        reject("eto", "C₁ A.\n    G₁ B.\n            G₂ C.", "indentation");
        reject("ejl", "discipline D { proposition P { } }", "");
        String prop = "proposition P {statement \"x\" justification \"y\" scope \"z\"}";
        reject("ejl", "discipline D {" + prop + prop + "}", "ambiguous EJL proposition");
    }

    public static void main(String[] args) throws IOException {
        roundTrip();
        references();
        String step = "problem a \"x\"";
        String valid = plan(step + ";");
        reject("parse", valid.replace("PPL/1", "PPL/2"), "");
        reject("parse", valid.replace(DIGEST, "abc"), "digest");
        reject("parse", valid + " trailing", "");
        reject("format", valid + " ?", "");
        reject("parse", HEADER + "unit a {" + step + ";} unit a {" + step + ";}}", "duplicate unit");
        reject("parse", plan(step + " term a term b;"), "duplicate field");
        reject("parse", plan(step + " rubric {a:\"one\", a:\"two\"};"), "duplicate binding");
        reject("parse", plan("problem x \"\\uD800\";"), "surrogate");
        for (String bad : List.of("problem p \"\\q\";", "problem p \"\\u00fg\";", "problem p \"x\ny\";",
                "problem 7 \"x\";", "explain p \"x\";", step, step + " mystery a;",
                step + " needs [\"a\"];", step + " term [a, b];", step + " sources [x];",
                step + " scope x;", step + " rubric {x:y};", step + " needs [a,];")) {
            reject("parse", plan(bad), "");
        }
        for (String bad : List.of("problem:Board.Test", "answers:t", "bias:F23.02", "mitigation:I22",
                "failure:M02", "interaction:H02.10", "failure:F3.10", "residual:X04",
                "risk:Contact", "fallacy:I22", "fallacy:RA96", "fallacy:RA0096", "fallacy:board.Test",
                "mitigates:M01", "remains:RA088", "interacts:I21", "assessment :board.Trial",
                "stage :board.X", "question:t.1", "unknown:board.C2", "ejl:board.X")) {
            reject("parse", plan(step + " anchors [" + bad + "];"), "");
        }
        System.out.println("PPL/1 recognition, round trips and companion indexes passed.");
    }
}
