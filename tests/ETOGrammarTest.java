import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import org.antlr.v4.runtime.misc.ParseCancellationException;

/** Run against temporary recognisers with tools/regenerate-parser.sh --check. */
public final class ETOGrammarTest {
    private static ETOParser.DocumentContext parse(String text) {
        var tree = ETOReferences.parse(new ETOReferences.Source("test.eto", text));
        if (tree.EOF() == null || !tree.getText().equals(text + "<EOF>")) {
            throw new AssertionError("Incomplete or lossy parse of " + text);
        }
        return tree;
    }

    public static void main(String[] args) throws IOException {
        checkSubscripts();
        checkManuscriptAnchors();
        checkBindings();
        checkFormalReferences();
        checkDiscoveryReferences();
        checkJustificationAndKnowledge();
        checkEjlAnchors();
        checkProgressionNavigation();
        checkRiskNavigation();
        checkVersionedMathematics();
        checkRevisionHistory();
        var board = Path.of("examples/eto/board.eto");
        var example = new ETOReferences.Source(board.toString(), Files.readString(board));
        if (!ETOReferences.resolve(List.of(example), Map.of(), Map.of()).stream()
                .map(ETOReferences.Link::reference).toList().equals(List.of("builds:board.G2",
                        "answers:board.CommonCommand", "raises:board.Test", "answers:board.Test", "builds:board.G3"))) {
            throw new AssertionError("Unexpected board progression");
        }
        checkNavigation();
        parse("C₁ x");
        parse("C₁ Possible uses:\r\n    G₁ Two uses: inspection and repair.");
        parse("C₁ List the uses: (lean:M.list).");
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
                "C₁ x (eal:t.C, bib:Manual).", "C₁ x (footnote:sample, lean:A.B).",
                "C₁ x (lean:A.B)", "C₁ x (finite:t.check). More.",
                "C₁ x (uses:Key).", "C₁ x (uses:project.1).", "C₁ x (def:A.B).",
                "C₁ x (uses:p.δ).", "C₁ x (uses:p.Q₁).", "C₁ x (uses:p.Q.extra).",
                "C₁ x (uses:p.Q)", "C₁ x (def:p.Q). More.", "C₁ x uses:p.Q.",
                "C₁ x (uses:p.Q) (eal:b.C).", "C₁ x (uses:p.Q,lean:A.B).",
                "C₁ x (DEF:p.Q).", "C₁ x ( Uses:p.Q).", "C₁ x (uses :p.Q).",
                "C₁ x (def: p.Q).", "C₁ x (uses: p.Q).", "C₁ x (eal:p.Q, USES:p.Q).",
                "C₁ x (uses:p.Q, uses: p.R).", "C₁ x (def:p.Q, ).", "C₁ x uses: ",
                "C₁ x (uses:", "C₁ x, Def:\n    G₁ y", "C₁ x (meter.eto, uses: p.Q)."
        }) {
            rejectSyntax(bad);
        }
        System.out.println("ETO grammar checks passed.");
    }

    private static void rejectSyntax(String text) {
        try {
            parse(text);
            throw new AssertionError("Accepted invalid ETO " + text);
        } catch (ParseCancellationException expected) {
            // Both lexer and parser errors must prevent a recovered tree escaping.
        }
    }

    private static void checkFormalReferences() {
        String group = "alloy:meter.W1, z3:meter.W1, aba:meter.W1, aspic:meter.W1, "
                + "delp:meter.W1, adf:meter.W1, cp:meter.W1, lean:Meter.age, uses:meter.Limit, alloy:meter-2._Case1";
        String text = """
                C₁ The reading may be stale.
                    D₁ The age limit is one second (def:meter.Limit).
                    W₁ A held sample can exceed the age limit (fig:meter) (%s).
                """.formatted(group);
        var body = parse(text).entry(1).body();
        var kinds = body.annotation().reference().stream().map(Object::getClass).toList();
        if (!body.proposition().getText().equals("A held sample can exceed the age limit (fig:meter)")
                || !kinds.equals(List.of(ETOParser.AlloyReferenceContext.class, ETOParser.Z3ReferenceContext.class,
                    ETOParser.AbaReferenceContext.class, ETOParser.AspicReferenceContext.class,
                    ETOParser.DelpReferenceContext.class, ETOParser.AdfReferenceContext.class,
                    ETOParser.CpReferenceContext.class, ETOParser.LeanReferenceContext.class,
                    ETOParser.DefinitionUseContext.class, ETOParser.AlloyReferenceContext.class))) {
            throw new AssertionError("Unexpected reference order or kind " + kinds);
        }
        var links = ETOReferences.resolve(List.of(new ETOReferences.Source("meter.eto", text)),
                Map.of(), Map.of());
        if (links.size() != 1 || !links.get(0).reference().equals("uses:meter.Limit")) {
            throw new AssertionError("Unexpected definition links " + links);
        }

        for (String tag : List.of("alloy", "aba", "aspic", "delp", "adf", "cp", "djl", "knowledge",
                "mcmas", "mutation")) {
            parse("C₁ Compare δ" + tag + ":x and my" + tag + ":y.");
            parse("C₁ A term such as " + tag + ": its meaning depends on context.");
            for (String target : List.of("", "name", "Meter.W1", "meter.1", "meter.A.B", " meter.W1")) {
                rejectSyntax("C₁ x (" + tag + ":" + target + ").");
            }
            rejectSyntax("C₁ x (" + tag + " :meter.W1).");
            rejectSyntax("C₁ x (" + tag + ":meter.W1,lean:Meter.age).");
            rejectSyntax("C₁ x (" + tag + ":meter.W1). More.");
            String ref = tag + ":meter.W1";
            var duplicate = new ETOReferences.Source("test.eto", "C₁ x (" + ref + ", " + ref + ").");
            try {
                ETOReferences.resolve(List.of(duplicate), Map.of(), Map.of());
                throw new AssertionError("Accepted repeated reference " + ref);
            } catch (IllegalArgumentException expected) {
                if (!expected.getMessage().contains("repeated reference")) throw expected;
            }
        }
    }

    private static void checkDiscoveryReferences() {
        String text = """
                C₁ A later report can distinguish the two cases (mcmas:meter.AtReview).
                    W₁ Both cases admit the same initial reading (bib:MeterManual) (mcmas:meter.AtChoice, mutation:meter.DropClock, aspic:meter.stale, mcmas:meter.AtReview, finite:meter.J0Loss).
                    UC₁ The clocks may disagree (mutation:meter-2._Clock3).
                """;
        var tree = parse(text);
        var first = tree.root().body().annotation().reference(0);
        var body = tree.entry(0).body();
        var refs = body.annotation().reference();
        if (!(first instanceof ETOParser.McmasReferenceContext)
                || !body.proposition().getText().endsWith("(bib:MeterManual)")
                || refs.size() != 5
                || !(refs.get(0) instanceof ETOParser.McmasReferenceContext time)
                || !time.TOPIC().getText().equals("meter") || !time.NAME().getText().equals("AtChoice")
                || !(refs.get(1) instanceof ETOParser.MutationReferenceContext change)
                || !change.NAME().getText().equals("DropClock")
                || !(refs.get(2) instanceof ETOParser.AspicReferenceContext)
                || !refs.get(3).getText().equals("mcmas:meter.AtReview")
                || !(refs.get(4) instanceof ETOParser.FiniteReferenceContext)
                || !(tree.entry(1).body().annotation().reference(0)
                        instanceof ETOParser.MutationReferenceContext nested)
                || !nested.TOPIC().getText().equals("meter-2") || !nested.NAME().getText().equals("_Clock3")) {
            throw new AssertionError("Lost discovery target, kind or order");
        }
        var source = new ETOReferences.Source("meter.eto", text);
        if (!ETOReferences.resolve(List.of(source), Map.of(), Map.of()).isEmpty()) {
            throw new AssertionError("An external finding became a local reference");
        }
        parse("C₁ The previous cases (finite:meter.MCMASChoice, finite:meter.MutationDrop, finite:meter.J0Loss).");
        parse("C₁ The results differ (mcmas:meter.Check, mutation:meter.Check).");
        for (String tag : List.of("mcmas", "mutation")) {
            rejectSyntax("C₁ x (" + tag.toUpperCase(java.util.Locale.ROOT) + ":meter.Test).");
            rejectSyntax("C₁ x " + tag + ":meter.Test.");
            rejectSyntax("C₁ x (aspic:meter.Attack, " + tag + ": meter.Test).");
            rejectSyntax("C₁ x (" + tag + ":meter.Test)");
        }
    }

    private static void checkJustificationAndKnowledge() {
        String text = """
                C₁ Trial data support a forecast under comparable conditions.
                    D₁ The deadline is five seconds (def:argument.Deadline, knowledge:argument.Deadline).
                    W₁ Comparable conditions support a forecast of receipt by the deadline (uses:argument.Deadline, djl:argument.trialTransfer, knowledge:argument.Comparability, aspic:argument.relay).
                """;
        var refs = parse(text).entry(1).body().annotation().reference();
        if (refs.size() != 4
                || !(refs.get(0) instanceof ETOParser.DefinitionUseContext)
                || !(refs.get(1) instanceof ETOParser.DjlReferenceContext reason)
                || !reason.TOPIC().getText().equals("argument") || !reason.NAME().getText().equals("trialTransfer")
                || !(refs.get(2) instanceof ETOParser.KnowledgeReferenceContext concept)
                || !concept.TOPIC().getText().equals("argument") || !concept.NAME().getText().equals("Comparability")
                || !(refs.get(3) instanceof ETOParser.AspicReferenceContext)) {
            throw new AssertionError("Incorrect justification or knowledge reference");
        }
        var links = ETOReferences.resolve(List.of(new ETOReferences.Source("trial.eto", text)),
                Map.of(), Map.of());
        if (links.size() != 1 || !links.get(0).reference().equals("uses:argument.Deadline")) {
            throw new AssertionError("External references changed definition links " + links);
        }
        for (String tag : List.of("djl", "knowledge", "ejl")) {
            parse("C₁ Prior " + tag + ": recording and analysis (" + tag + ":trial-2._Test3).");
            rejectSyntax("C₁ x (uses:trial.Concept, " + tag + ": trial.Test).");
            rejectSyntax("C₁ x (" + tag.toUpperCase(java.util.Locale.ROOT) + ":trial.Test).");
            rejectSyntax("C₁ x " + tag + ":trial.Test.");
        }
    }

    private static void checkSubscripts() {
        for (String role : List.of("C", "D", "A", "G", "W", "B", "Q", "R", "UM", "UC")) {
            String key = role + "₁₀₂₃₄₅₆₇₈₉";
            var tree = parse("C₁ " + key + " (uses:bench-2._Limit).\n    " + key
                    + " δ" + key + " (uses:bench-2._Limit).");
            if (!tree.entry(0).label().getText().equals(key)
                    || !tree.root().body().proposition().atom(0).MENTION().getText().equals(key)
                    || tree.entry(0).body().proposition().atom(0).MENTION() != null
                    || !(tree.entry(0).body().annotation().reference(0)
                        instanceof ETOParser.DefinitionUseContext)) {
                throw new AssertionError("Unexpected label or mention " + key);
            }
        }
    }

    private static void checkEjlAnchors() {
        String text = "A later reading can hide a delay (fig:clock) (bib:Meter_2024, footnote:age)";
        String refs = "ejl:meter.Delay, djl:meter.delayTest, knowledge:meter.Delay, ejl:meter.Clock";
        var body = parse("C₁ " + text + " (" + refs + ").").root().body();
        var group = body.annotation().reference();
        if (!body.proposition().getText().equals(text) || group.size() != 4
                || !(group.get(0) instanceof ETOParser.EjlReferenceContext note)
                || !note.TOPIC().getText().equals("meter") || !note.NAME().getText().equals("Delay")
                || !(group.get(1) instanceof ETOParser.DjlReferenceContext)
                || !(group.get(2) instanceof ETOParser.KnowledgeReferenceContext)
                || !(group.get(3) instanceof ETOParser.EjlReferenceContext)) {
            throw new AssertionError("Expected distinct manuscript, justification and knowledge references");
        }
        for (String bad : List.of("ejl:Only", "ejl:Meter.Delay", "ejl:meter.1", "ejl:meter.Δ",
                "ejl:meter.Delay.Claim", "ejl :meter.Delay", "EjL:meter.Delay",
                "ejl:meter.Delay, bib:Meter", "bib:Meter, ejl:meter.Delay")) {
            rejectSyntax("C₁ x (" + bad + ").");
        }
        rejectSyntax("C₁ x (ejl:meter.Delay) (knowledge:meter.Time).");
        rejectSyntax("C₁ x (ejl:meter.Delay). More.");
        parse("C₁ Compare myejl:x and δejl:y.");
    }

    private static void checkManuscriptAnchors() {
        String text = "The display held the last reading "
                + "(footnote:hold-time, bib:Meter_2024, footnote:sample-age, bib:Lab-7, fig:meter)";
        var tree = parse("C₁ Compare myfootnote:x and δbib:y.\n    G₁ " + text + " (eal:meter.G1).");
        var body = tree.entry(0).body();
        var tags = body.proposition().atom().stream()
                .filter(atom -> atom.ANCHOR_TAG() != null).map(atom -> atom.getText()).toList();
        if (tree.root().body().proposition().atom().stream().anyMatch(a -> a.ANCHOR_TAG() != null)
                || !tags.equals(List.of("footnote:", "bib:", "footnote:", "bib:", "fig:"))
                || !body.proposition().getText().equals(text)
                || !body.annotation().getText().equals(" (eal:meter.G1).")) {
            throw new AssertionError("Unexpected manuscript anchors " + tags);
        }
    }

    private static void checkBindings() {
        String text = "The relay has two uses: sensing and switching (fig:relay)";
        var tree = parse("""
                C₁ The circuit reuses: A. Compare δdef:x and μuses:y.
                    D₁₂ %s (uses:lab-2.Input, eal:lab.Relay, def:lab.Switch, uses:lab.Load, lean:Lab.check).
                """.formatted(text));
        var body = tree.entry(0).body();
        var refs = body.annotation().reference();
        if (tree.root().body().annotation() != null || !body.proposition().getText().equals(text)
                || refs.size() != 5
                || !(refs.get(0) instanceof ETOParser.DefinitionUseContext use)
                || !use.TOPIC().getText().equals("lab-2") || !use.NAME().getText().equals("Input")
                || !(refs.get(1) instanceof ETOParser.EalReferenceContext)
                || !(refs.get(2) instanceof ETOParser.DefinitionDeclarationContext def)
                || !def.TOPIC().getText().equals("lab") || !def.NAME().getText().equals("Switch")
                || !refs.get(3).getText().equals("uses:lab.Load")
                || !(refs.get(4) instanceof ETOParser.LeanReferenceContext)) {
            throw new AssertionError("Unexpected binding or lost prose");
        }
    }

    private static void checkProgressionNavigation() {
        var first = new ETOReferences.Source("lab/meter.eto", """
                C₁ Can the sample be trusted? (problem:meter.Decide, question:meter.Trust, stage:meter.Observe).
                    G₁₂ A previous value can persist (raises:review.Fresh, bias:H03.06, failure:F27.08, failure:X04, interaction:I12).
                """);
        var next = new ETOReferences.Source("review.eto", """
                C₁ Check its age (bib:Manual) (answers:meter.Trust, builds:meter.G12, question:review.Fresh, mitigation:M01, residual:meter.Drift, ejl:meter.Delay).
                    W₁ Use an independent clock (builds:prior.G12, answers:review.Fresh, builds:review.C1).
                """);
        String group = "problem:m.Task, question:m.Ask, stage:m.Selection, answers:m.Q, builds:m.G1, "
                + "raises:m.Next, bias:m.Salience, failure:m.Fabrication, interaction:m.Loop, "
                + "mitigation:m.Control, residual:m.Unknown";
        var kinds = parse("C₁ x (" + group + ").").root().body().annotation().reference()
                .stream().map(Object::getClass).toList();
        if (!kinds.equals(List.of(ETOParser.ProblemReferenceContext.class, ETOParser.QuestionReferenceContext.class,
                ETOParser.StageReferenceContext.class, ETOParser.AnswersReferenceContext.class,
                ETOParser.BuildsReferenceContext.class, ETOParser.RaisesReferenceContext.class,
                ETOParser.BiasReferenceContext.class, ETOParser.FailureReferenceContext.class,
                ETOParser.InteractionReferenceContext.class, ETOParser.MitigationReferenceContext.class,
                ETOParser.ResidualReferenceContext.class))) throw new AssertionError("Progression kinds " + kinds);

        var links = ETOReferences.resolve(List.of(first, next), Map.of(), Map.of("prior", first.file()));
        var finding = new ETOReferences.Site(first.file(), "G12");
        var question = new ETOReferences.Site(next.file(), "C1");
        if (!links.stream().map(l -> l.to().site()).toList().equals(List.of(question,
                new ETOReferences.Site(first.file(), "C1"), finding, finding, question, question))
                || !links.get(0).reference().equals("raises:review.Fresh")
                || links.get(0).column() != first.text().lines().toList().get(1).indexOf("raises:") + 1) {
            throw new AssertionError("Incorrect progression links " + links);
        }
        for (String ref : group.split(", ")) {
            String tag = ref.substring(0, ref.indexOf(':'));
            parse("C₁ Compare δ" + tag + ":x and my" + tag + ":y. A " + tag + ": more prose.");
            rejectSyntax("C₁ x (" + tag.toUpperCase(java.util.Locale.ROOT) + ":m.A).");
            for (String target : List.of("", "name", "m.1", "m.A.B", " m.A")) {
                rejectSyntax("C₁ x (" + tag + ":" + target + ").");
            }
            rejectSyntax("C₁ x (" + tag + " :m.A).");
            rejectSyntax("C₁ x (" + ref + "). More.");
            rejectProgression("C₁ x (question:m.Q, question:m.Next).\n    G₁ y.\n    W₁ z ("
                    + ref + ", " + ref + ").");
        }
        for (String bad : List.of("bias:F27.08", "interaction:H03.06", "mitigation:I12",
                "failure:M01", "residual:X04", "problem:H03.06", "bias:H03.", "failure:F27.08.extra")) {
            rejectSyntax("C₁ x (" + bad + ").");
        }
        for (String bad : List.of("C₁ x (answers:test.A).", "C₁ x (raises:test.A).",
                "C₁ x (question:test.A, answers:test.A).", "C₁ x (builds:test.C1).",
                "C₁ x (builds:test.G1).\n    G₁ y.", "C₁ x (builds:absent.C1).",
                "C₁ x (answers:test.A).\n    G₁ y (question:test.A).",
                "C₁ x (question:test.A).\n    G₁ y (question:test.A).")) {
            rejectProgression(bad);
        }
    }

    private static void rejectProgression(String text) {
        try {
            ETOReferences.resolve(List.of(new ETOReferences.Source("test.eto", text)), Map.of(),
                    Map.of("m", "test.eto"));
            throw new AssertionError("Accepted invalid progression " + text);
        } catch (IllegalArgumentException expected) {
            if (!expected.getMessage().startsWith("test.eto:")) throw expected;
        }
    }

    private static void checkRiskNavigation() {
        String text = """
                C₁ Can both settings be used? (risk:meter.Preference, bias:H03.01).
                    A₁ The leads touched the resistor (fallacy:RA096, interacts:meter.Preference, risk:meter.Contact, assessment:meter.SourceCheck).
                    W₁ Verify the photograph (mitigates:meter.Contact, mitigation:M05, mitigation:M14, remains:meter.Contact, residual:meter.Drift).
                    Q₁ Check which part was installed (residual:meter.Identity, assessment:meter.Change, remains:meter.Contact).
                """;
        var tree = parse(text);
        var refs = tree.entry(0).body().annotation().reference();
        if (!(refs.get(0) instanceof ETOParser.FallacyReferenceContext)
                || !refs.get(0).getText().equals("fallacy:RA096")
                || !(refs.get(1) instanceof ETOParser.InteractsReferenceContext)
                || !(refs.get(2) instanceof ETOParser.RiskDeclarationContext)
                || !(refs.get(3) instanceof ETOParser.AssessmentReferenceContext)
                || !(tree.entry(1).body().annotation().reference(0) instanceof ETOParser.MitigatesReferenceContext)
                || !(tree.entry(1).body().annotation().reference(3) instanceof ETOParser.RemainsReferenceContext)) {
            throw new AssertionError("Lost risk identifier, order or type");
        }
        var meter = new ETOReferences.Source("meter.eto", text);
        var other = new ETOReferences.Source("other.eto", """
                C₁ A separate test (risk:meter.Contact).
                    G₁ Uncatalogued mechanism (risk:other.Display, interacts:meter.Contact).
                    W₁ Check the argument (fallacy:RA052, assessment:other.Argument).
                """);
        var links = ETOReferences.resolve(List.of(meter, other), Map.of(), Map.of());
        if (!links.stream().map(ETOReferences.Link::reference).toList().equals(List.of(
                "interacts:meter.Preference", "mitigates:meter.Contact", "remains:meter.Contact",
                "remains:meter.Contact", "interacts:meter.Contact"))
                || !links.stream().map(l -> l.to().line()).toList().equals(List.of(1, 2, 2, 2, 1))
                || !links.get(4).to().site().file().equals(other.file())
                || links.get(1).column() != text.lines().toList().get(2).indexOf("mitigates:") + 1) {
            throw new AssertionError("Incorrect occurrence edges " + links);
        }
        var borrowed = new ETOReferences.Source("other.eto",
                "C₁ Wrong file (mitigation:M05, mitigates:meter.Contact).");
        try {
            ETOReferences.resolve(List.of(meter, borrowed), Map.of(), Map.of());
            throw new AssertionError("Cross-document risk link");
        } catch (IllegalArgumentException expected) {
            if (!expected.getMessage().startsWith("other.eto:1:")) throw expected;
        }

        String prefix = "C₁ A (risk:t.A).\n    G₁ B (risk:t.B).\n    W₁ C (";
        for (String group : List.of("risk:t.A", "risk:t.C, risk:t.D", "risk:t.C, interacts:t.C",
                "interacts:t.A", "risk:t.C, interacts:t.A, interacts:t.A", "mitigates:t.A",
                "remains:t.B", "mitigates:t.C, mitigation:M05", "residual:t.R, remains:t.C",
                "mitigation:M05, mitigates:t.A, mitigates:t.B", "residual:t.R, remains:t.A, remains:t.B",
                "mitigation:M05, mitigates:t.A, residual:t.R", "mitigation:M05, residual:t.R, remains:t.A",
                "mitigates:t.A, remains:t.B, residual:t.R, mitigation:M05",
                "assessment:t.Check", "risk:t.C, mitigates:t.A, mitigation:M05, assessment:t.Check")) {
            String outline = prefix + group + ").";
            parse(outline); // Ownership errors are semantic, not syntax errors.
            rejectProgression(outline);
        }
        rejectProgression("C₁ A (mitigates:t.B, mitigation:M05).\n    G₁ B (risk:t.B).");
        for (String bad : List.of("fallacy:RA96", "fallacy:RA0096", "fallacy:F15.11", "bias:RA096",
                "risk:RA096", "interacts:I01", "assessment:RA096", "remains:RA096", "mitigates:M05")) {
            rejectSyntax("C₁ x (" + bad + ").");
        }
        for (String tag : List.of("fallacy", "risk", "mitigates", "remains", "interacts", "assessment")) {
            String target = tag.equals("fallacy") ? "RA096" : "topic.Name";
            parse("C₁ Compare my" + tag + ":key. A " + tag + ": more prose.");
            rejectSyntax("C₁ x (" + tag.toUpperCase(java.util.Locale.ROOT) + ":" + target + ").");
            rejectSyntax("C₁ x (" + tag + ": " + target + ").");
            rejectSyntax("C₁ x (" + tag + " :" + target + ").");
            rejectSyntax("C₁ x (" + tag + ":" + target + "). More.");
        }
    }

    private static void checkVersionedMathematics() {
        String prior = """
                C₁ A constant command works if all menus contain it (math:actions.Constant@1).
                    D₁ A menu is a set of acceptable commands (math:actions.Menu@4, def:actions.Menu).
                    A₁ The input set is finite (assumption:actions.Finite@2).
                    A₂ Every table on these inputs is implementable (requires:actions.Finite@2, assumption:actions.Table@3).
                    C₂ The controller may choose from each nonempty menu independently (math:actions.Choice@5, requires:actions.Table@3, requires:actions.Finite@2).
                    A₃ Commands arrive intact (assumption:actions.Intact@3).
                """;
        String use = """
                C₁ Each message permits a command (bib:Tables) (applies:actions.Choice@5, requires:actions.Finite@2, requires:actions.Table@3, ejl:receiver.Commands).
                    W₁ The same command occurs in every menu (uses:actions.Menu, applies:actions.Menu@4, applies:actions.Constant@1).
                """;
        var tree = parse(prior);
        var refs = parse(use).root().body().annotation().reference();
        if (!(tree.root().body().annotation().reference(0) instanceof ETOParser.MathDeclarationContext)
                || !(tree.entry(1).body().annotation().reference(0) instanceof ETOParser.AssumptionDeclarationContext)
                || !(refs.get(0) instanceof ETOParser.MathApplicationContext)
                || !(refs.get(1) instanceof ETOParser.AssumptionDependencyContext)) {
            throw new AssertionError("Lost mathematical reference kind");
        }
        var provider = new ETOReferences.Source("09-actions.eto", prior);
        var receiver = new ETOReferences.Source("10-receiver.eto", use);
        var links = ETOReferences.resolve(List.of(provider, receiver), Map.of(), Map.of());
        if (!links.stream().map(ETOReferences.Link::reference).toList().equals(List.of(
                "requires:actions.Finite@2", "requires:actions.Table@3", "requires:actions.Finite@2",
                "applies:actions.Choice@5", "requires:actions.Finite@2", "requires:actions.Table@3",
                "uses:actions.Menu", "applies:actions.Menu@4", "applies:actions.Constant@1"))
                || !links.stream().map(l -> l.to().line()).toList().equals(List.of(3, 4, 3, 5, 3, 4, 2, 2, 1))
                || links.stream().anyMatch(l -> !l.to().site().file().equals(provider.file()))
                || !links.get(3).from().site().file().equals(receiver.file())
                || links.get(3).column() != use.indexOf("applies:") + 1) {
            throw new AssertionError("Incorrect mathematical links " + links);
        }
        String high = "meter-2._Limit@18446744073709551616";
        var large = new ETOReferences.Source("meter.eto",
                "C₁ Bound (math:" + high + ").\n    W₁ Used here (applies:" + high + ").");
        if (ETOReferences.resolve(List.of(large), Map.of(), Map.of()).size() != 1) {
            throw new AssertionError("Lost revision larger than a machine integer");
        }
        for (String tag : List.of("math", "assumption", "applies", "requires")) {
            parse("C₁ Compare my" + tag + ":x and δ" + tag + ":y. A " + tag + ": more prose.");
            parse("C₁ The calculation terminates (" + tag + ": finite inputs).");
            rejectSyntax("C₁ x (" + tag.toUpperCase(java.util.Locale.ROOT) + ":t.X@1).");
            rejectSyntax("C₁ x (" + tag + " :t.X@1).");
            rejectSyntax("C₁ x (" + tag + " : t.X@1).");
            rejectSyntax("C₁ x (" + tag + ":t.X@1). More.");
            for (String bad : List.of("t.X", "T.X@1", " t.X@1", "t.X@", "t.X@0", "t.X@01",
                    "t.X@+1", "t.X@-1", "t.X@1.2", "t.X@1@2", "t.X@latest", "t.X@ 1", "t.X @1")) {
                rejectSyntax("C₁ x (" + tag + ":" + bad + ").");
            }
        }
        rejectSyntax("C₁ x (uses:t.X@1).");
        rejectSyntax("C₁ x (lean:T.X@1).");
        for (String bad : List.of("C₁ x (assumption:t.X@1).", "C₁ x\n    A₁ y (math:t.X@1).",
                "C₁ x\n    G₁ y (math:t.X@1).", "C₁ x\n    D₁ y (math:t.X@1).",
                "C₁ x\n    D₁ y (def:t.Y, math:t.X@1).", "C₁ x (math:t.X@1, math:t.Y@1).",
                "C₁ x\n    A₁ y (assumption:t.X@1, assumption:t.Y@1).",
                "C₁ x (math:t.X@1, applies:t.X@1).", "C₁ x\n    A₁ y (requires:t.X@1, assumption:t.X@1).",
                "C₁ x (applies:t.X@1).\n    C₂ y (math:t.X@1).",
                "C₁ x (uses:t.X, applies:t.X@1).\n    D₁ y (def:t.X, math:t.X@1).",
                "C₁ x (uses:t.X).\n    D₁ y (def:t.X, math:t.X@1).",
                "C₁ x (requires:t.X@1).\n    A₁ y (assumption:t.X@1).",
                "C₁ x (math:t.X@1).\n    A₁ y (assumption:t.X@2).")) {
            rejectProgression(bad);
        }
        for (String bad : List.of("math:actions.Choice@5", "math:actions.Choice@6",
                "applies:actions.Unknown@1", "requires:actions.Unknown@1",
                "applies:actions.Constant@2", "requires:actions.Finite@1",
                "applies:actions.Finite@2", "requires:actions.Constant@1", "applies:actions.Menu@4",
                "uses:actions.Menu", "uses:actions.Menu, applies:actions.Constant@1",
                "applies:actions.Constant@1, applies:actions.Constant@1",
                "requires:actions.Finite@2, requires:actions.Finite@2", "requires:actions.Table@3",
                "applies:actions.Choice@5, requires:actions.Table@3",
                "applies:actions.Choice@5, requires:actions.Finite@2, requires:actions.Intact@3",
                "applies:actions.Choice@5, requires:actions.Finite@2")) {
            try {
                ETOReferences.resolve(List.of(provider, new ETOReferences.Source(receiver.file(),
                        "C₁ Invalid import (" + bad + ").")), Map.of(), Map.of());
                throw new AssertionError("Accepted invalid mathematics " + bad);
            } catch (IllegalArgumentException expected) {
                if (!expected.getMessage().startsWith(receiver.file() + ":1:")) throw expected;
            }
        }
    }

    private static void checkRevisionHistory() throws IOException {
        var directory = Path.of("examples/eto/mathematics");
        var actions = Files.readString(directory.resolve("actions.eto"));
        var receiver = Files.readString(directory.resolve("abstraction.eto"));
        var first = new ETOReferences.Source("actions.eto", actions);
        var second = new ETOReferences.Source("abstraction.eto", receiver);
        var baseline = ETOReferences.resolveVersioned(List.of(first, second), Map.of(), Map.of(), Map.of());
        var choice = baseline.bindings().get("actions.Choice");
        if (!choice.revision().equals("3") || choice.kind() != ETOReferences.MathKind.RESULT
                || !choice.assumptions().equals(List.of("requires:actions.Finite@1", "requires:actions.Tables@2"))
                || !choice.owner().site().equals(new ETOReferences.Site("actions.eto", "C2"))) {
            throw new AssertionError("Missing or incomplete declaration " + choice);
        }
        // Renumbering a label leaves the statement and its dependency pins unchanged.
        var moved = new ETOReferences.Source("actions.eto", actions.replace("C₂", "C₄"));
        ETOReferences.resolveVersioned(List.of(moved, second), Map.of(), Map.of(), baseline.bindings());
        for (String edit : List.of(actions.replace("every table", "one table"),
                actions.replace("Choice@3", "Choice@2"),
                actions.replace("Tables@2", "Tables@3"),
                actions.replace("math:actions.Choice@3", "math:actions.Choice@3, requires:actions.Extra@1")
                       .replace("    C₂", "    A₃ Extra (assumption:actions.Extra@1).\n    C₂"))) {
            try {
                ETOReferences.resolveVersioned(List.of(new ETOReferences.Source("actions.eto", edit)),
                        Map.of(), Map.of(), baseline.bindings());
                throw new AssertionError("Accepted an unversioned change or rollback");
            } catch (IllegalArgumentException expected) {
                if (!expected.getMessage().contains("incompatible revision")) throw expected;
            }
        }
        var updated = new ETOReferences.Source("actions.eto",
                actions.replace("nonempty menu", "menu with a member").replace("Choice@3", "Choice@10"));
        var consumer = new ETOReferences.Source("abstraction.eto", receiver.replace("Choice@3", "Choice@10"));
        ETOReferences.resolveVersioned(List.of(updated, consumer), Map.of(), Map.of(), baseline.bindings());
    }

    private static void checkNavigation() {
        var nested = new ETOReferences.Source("preface.eto", """
                C₁ Evidence supports a choice (uses:p.Evidence, uses:p.Decision).
                    D₁ Evidence (def:p.Evidence).
                    C₂ A decision (uses:p.Decision).
                        D₂ Decision (def:p.Decision, uses:p.Evidence).
                """);
        var forward = ETOReferences.resolve(List.of(nested), Map.of(), Map.of());
        if (!forward.stream().map(l -> l.to().line()).toList().equals(List.of(2, 4, 4, 2))) {
            throw new AssertionError("Claim subtree links or order changed " + forward);
        }
        var local = new ETOReferences.Source("local.eto", "C₁ x (uses:p.A).\n    D₁ y.");
        var owner = new ETOReferences.Site(local.file(), "D1");
        if (!ETOReferences.resolve(List.of(local), Map.of(owner, "p.A"), Map.of())
                .get(0).to().site().equals(owner)) throw new AssertionError("Registered descendant");
        try {
            ETOReferences.resolve(List.of(local, new ETOReferences.Source("later.eto", "C₁ y\n    D₁ z (def:p.A).")), Map.of(), Map.of());
            throw new AssertionError("Accepted a later file");
        } catch (IllegalArgumentException expected) {
            if (!expected.getMessage().startsWith("local.eto:")) throw expected;
        }
        var meter = new ETOReferences.Source("lab/meter.eto", """
                C₁ The reading is within range.
                    D₂ Range means 0 to 10 V (eal:rig.Range).
                    D₃ A sample is a reading in range (def:rig.Sample, uses:rig.Range).
                    G₁₂ The reading is 6 V.
                    G₁₃ The next reading is 8 V.
                """);
        var trip = new ETOReferences.Source("trip.eto", """
                C₁ By Meter G12 and G₁₃ the test uses R1 (uses:rig.Sample).
                    G₁₂ The relay responds to the reading (meter.eto, G12).
                    UC₁₀ Check G₁₂ and UM₂a (footnote:range, footnote:contact) (uses:rig.Range).
                        UM₂ The contact may stick (bib:RelayManual, bib:LabReport).
                """);
        var range = new ETOReferences.Site(meter.file(), "D2");
        var links = ETOReferences.resolve(List.of(meter, trip), Map.of(range, "rig.Range"),
                Map.of("Meter", meter.file(), "meter.eto", meter.file()));
        var targets = links.stream().map(link -> link.to().site()).toList();
        var reading = new ETOReferences.Site(meter.file(), "G₁₂");
        if (!targets.equals(List.of(range, reading, new ETOReferences.Site(meter.file(), "G₁₃"),
                new ETOReferences.Site(meter.file(), "D₃"), reading,
                new ETOReferences.Site(trip.file(), "G₁₂"), new ETOReferences.Site(trip.file(), "UM₂"), range))
                || links.get(1).from().line() != 1 || links.get(1).column() != 13
                || links.get(1).to().line() != 4 || !links.get(3).reference().equals("uses:rig.Sample")) {
            throw new AssertionError("Incorrect reference targets " + links);
        }

        for (String bad : new String[] {
                "C₁ x (def:lab.Name).", "C₁ x\n    G₁ y (def:lab.Name).",
                "C₁ x\n    D₁ y (def:a.B, def:a.C).", "C₁ x\n    D₁ y (def:a.B, uses:a.B).",
                "C₁ x\n    D₁ y (uses:a.B, def:a.B).", "C₁ x (eal:a.B, eal:a.B).",
                "C₁ x\n    D₁ y (def:a.B).\n    D₂ z (def:a.B).",
                "C₁ x\n    D₁ y (eal:a.B, eal:a.C).",
                "C₁ x\n    D₁ y (def:a.B).\n    Q₁ z (uses:a.B, uses:a.B).",
                "C₁ x\n    G₁ x (uses:a.B).\n    D₁ y (def:a.B).", "C₁ x (uses:missing.B).",
                "C₁ x\n    C₂ x (uses:a.B).\n    D₁ y (def:a.B).",
                "C₁ x\n    C₂ x (uses:a.B).\n    C₃ z\n        D₁ y (def:a.B).",
                "C₁ x\n    D₁ y (def:a.A, uses:a.B).\n    D₂ z (def:a.B, uses:a.A).",
                "C₁ x\n    D₁ y (eal:a.B).\n    W₁ z (uses:a.B).",
                "C₁ x\n    D₁ y (def:a.B).\n    W₁ z (uses:b.B).",
                "C₁ x (ejl:lab.Sample, ejl:lab.Sample).",
                "C₁ Missing UM₁.", "C₁ x\n    C₁ y", "C₁ x\n    A₁ y\n            Q₁ z",
                "C₁ By Meter G1.\n    G₁ Local reading."
        }) {
            try {
                ETOReferences.resolve(List.of(new ETOReferences.Source("test.eto", bad)),
                        Map.of(), Map.of("Meter", meter.file()));
                throw new AssertionError("Accepted invalid reference or structure " + bad);
            } catch (IllegalArgumentException expected) {
                if (!expected.getMessage().startsWith("test.eto:")) throw expected;
            }
        }
        try {
            ETOReferences.resolve(List.of(meter, new ETOReferences.Source("other.eto",
                    "C₁ x\n    D₂ z (def:rig.Sample).")), Map.of(range, "rig.Range"), Map.of());
            throw new AssertionError("Accepted a second owner in another file");
        } catch (IllegalArgumentException expected) {
            if (!expected.getMessage().contains("already defined")) throw expected;
        }
    }
}
