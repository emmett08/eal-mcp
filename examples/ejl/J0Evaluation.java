import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;
import java.util.Set;

import org.antlr.v4.runtime.CharStreams;
import org.antlr.v4.runtime.CommonTokenStream;
import org.antlr.v4.runtime.Token;
import org.antlr.v4.runtime.misc.ParseCancellationException;
import org.antlr.v4.runtime.tree.TerminalNode;

/** Bind a J0 model document to one EJL assertion. Never infer formulas from prose. */
public final class J0Evaluation {
    public record Test(String label, J0Model.Formula formula) {}
    public record Case(String name, J0Model model) {}
    public record Analysis(String owner, List<Test> tests, List<Case> cases) {}

    private final Set<String> atoms = new HashSet<>();
    private final Map<String, Set<J0Model.Formula>> base = new HashMap<>();
    private final List<Test> tests = new ArrayList<>();

    private J0Evaluation() {}

    private static void require(boolean ok, Token at, String message) {
        if (!ok) throw new IllegalArgumentException(at.getInputStream().getSourceName() + ":"
                + at.getLine() + ":" + (at.getCharPositionInLine() + 1) + " " + message);
    }

    private static J0Parser.DocumentContext parse(EJLReferences.Source input) {
        var lexer = new J0Lexer(CharStreams.fromString(input.text(), input.file()));
        lexer.removeErrorListeners();
        lexer.addErrorListener(EJLReferences.ERRORS);
        var tokens = new CommonTokenStream(lexer);
        tokens.fill();
        // Bound recursive descent before entering the generated expression rules.
        int count = 0;
        int depth = 0;
        for (Token token : tokens.getTokens()) {
            if (token.getChannel() != Token.DEFAULT_CHANNEL || token.getType() == Token.EOF) continue;
            require(++count <= 8192, token, "J0 token limit exceeded");
            switch (token.getText()) {
                case "evidence", "check", "by" -> depth = 0;
                case "(", "!", ":" -> require(++depth <= 64, token, "J0 expression limit exceeded");
                default -> {}
            }
        }
        var parser = new J0Parser(tokens);
        parser.removeErrorListeners();
        parser.addErrorListener(EJLReferences.ERRORS);
        return parser.document();
    }

    private J0Model.Atom atom(TerminalNode node) {
        require(atoms.contains(node.getText()), node.getSymbol(), "unknown atom " + node.getText());
        return new J0Model.Atom(node.getText());
    }

    private J0Model.Term term(J0Parser.TermContext ctx) {
        if (ctx instanceof J0Parser.VariableContext v) {
            require(base.containsKey(v.getText()), v.start, "undeclared term " + v.getText());
            return new J0Model.Name(v.getText());
        }
        if (ctx instanceof J0Parser.ApplicationContext a) {
            return new J0Model.Apply(term(a.term(0)), term(a.term(1)));
        }
        var s = (J0Parser.SumContext) ctx;
        return new J0Model.Sum(term(s.term(0)), term(s.term(1)));
    }

    private J0Model.Formula formula(J0Parser.FormulaContext ctx) {
        if (ctx instanceof J0Parser.LetterContext p) return atom(p.ID());
        if (ctx instanceof J0Parser.NegationContext n) return new J0Model.Not(formula(n.formula()));
        if (ctx instanceof J0Parser.ImplicationContext i) {
            return new J0Model.Implies(formula(i.formula(0)), formula(i.formula(1)));
        }
        var j = (J0Parser.JustificationContext) ctx;
        return new J0Model.Justified(term(j.term()), formula(j.formula()));
    }

    private static EJLParser.AssertionContext find(EJLParser.DocumentContext ejl, J0Parser.OwnerContext ref) {
        String[] path = ref.getText().split("[.]");
        for (var field : ejl.discipline()) {
            if (!field.ID().getText().equals(path[0])) continue;
            if (path.length == 2) {
                for (var p : field.proposition()) {
                    if (p.ID().getText().equals(path[1])) return p.assertion();
                }
            } else {
                for (var c : field.concept()) {
                    if (!c.ID().getText().equals(path[1])) continue;
                    for (var d : c.distinction()) {
                        if (d.ID().getText().equals(path[2])) return d.assertion();
                    }
                }
            }
        }
        throw new IllegalArgumentException(ref.start.getInputStream().getSourceName() + ":"
                + ref.start.getLine() + " unknown EJL assertion " + ref.getText());
    }

    private static void match(Token at, TerminalNode ref) {
        String expected = ref == null ? "local" : ref.getText();
        require(expected.equals(at.getText()), at, "expected EJL binding " + expected);
    }

    private void bind(J0Parser.DocumentContext doc, EJLParser.AssertionContext assertion) {
        match(doc.origin().start, assertion.EAL_REF());
        var claim = atom(doc.ID());
        tests.add(new Test("statement value", claim));
        require(doc.reason().size() == assertion.justification().size(), doc.start,
                "bind each EJL justification in source order");
        for (int i = 0; i < doc.reason().size(); i++) {
            var reason = doc.reason(i);
            match(reason.origin().start, assertion.justification(i).EAL_REF());
            tests.add(new Test("reason " + (i + 1), new J0Model.Justified(term(reason.term()), claim)));
        }
        require(doc.decision().size() == assertion.reliance().size(), doc.start,
                "bind each EJL reliance in source order");
        for (int i = 0; i < doc.decision().size(); i++) {
            var use = doc.decision(i);
            match(use.EAL_REF().getSymbol(), assertion.reliance(i).EAL_REF());
            var target = atom(use.ID());
            require(!target.equals(claim), use.start, "identify the decision's own proposition");
            tests.add(new Test("reliance " + (i + 1) + " value", target));
            tests.add(new Test("reliance " + (i + 1) + " reason",
                    new J0Model.Justified(term(use.term()), target)));
        }
    }

    private static Set<String> names(J0Parser.NamesContext ctx, Set<String> declared) {
        var result = new HashSet<String>();
        for (var id : ctx.ID()) {
            require(declared.contains(id.getText()), id.getSymbol(), "unknown name " + id.getText());
            require(result.add(id.getText()), id.getSymbol(), "repeated name " + id.getText());
        }
        return result;
    }

    private Analysis compile(J0Parser.DocumentContext doc, EJLParser.AssertionContext assertion) {
        for (var a : doc.atom()) {
            require(atoms.add(a.ID().getText()), a.start, "duplicate atom");
            require(!a.TEXT().getText().substring(1, a.TEXT().getText().length() - 1).isBlank(),
                    a.start, "blank atom meaning");
        }
        for (var a : doc.assignment()) base.put(a.ID().getText(), new HashSet<>());
        for (var a : doc.assignment()) {
            require(base.get(a.ID().getText()).add(formula(a.formula())), a.start, "duplicate evidence");
        }
        bind(doc, assertion);
        var checks = new HashSet<String>();
        for (var query : doc.query()) {
            require(checks.add(query.ID().getText()), query.start, "duplicate check");
            tests.add(new Test("check " + query.ID().getText(), formula(query.formula())));
        }
        require((long) tests.size() * doc.scenario().size() <= 100_000, doc.start,
                "J0 result limit exceeded");
        var cases = new ArrayList<Case>();
        var seen = new HashSet<String>();
        for (var scenario : doc.scenario()) {
            require(seen.add(scenario.ID().getText()), scenario.start, "duplicate case");
            var selected = new HashMap<String, Set<J0Model.Formula>>();
            for (var name : names(scenario.names(0), base.keySet())) selected.put(name, base.get(name));
            var yes = names(scenario.names(1), atoms);
            var no = names(scenario.names(2), atoms);
            require(java.util.Collections.disjoint(yes, no) && yes.size() + no.size() == atoms.size(),
                    scenario.start, "assign every atom exactly one truth value");
            cases.add(new Case(scenario.ID().getText(), new J0Model(selected, yes)));
        }
        return new Analysis(doc.owner().getText(), List.copyOf(tests), List.copyOf(cases));
    }

    private static String revision(String text) {
        try {
            var sha = MessageDigest.getInstance("SHA-256");
            return HexFormat.of().formatHex(sha.digest(text.getBytes(StandardCharsets.UTF_8)));
        } catch (NoSuchAlgorithmException impossible) {
            throw new AssertionError(impossible);
        }
    }

    public static Analysis analyse(EJLReferences.Source ejl, EJLReferences.Source formal,
                                   Map<String, EJLReferences.Kind> catalogue) {
        var doc = parse(formal);
        if (doc.TEXT() != null) {
            String expected = doc.TEXT().getText();
            require(expected.substring(1, expected.length() - 1).equals(revision(ejl.text())),
                    doc.TEXT().getSymbol(), "EJL revision mismatch, review the formal bindings");
        }
        var tree = EJLReferences.checkedDocument(ejl, catalogue);
        return new J0Evaluation().compile(doc, find(tree, doc.owner()));
    }

    static Map<String, EJLReferences.Kind> catalogue(List<String> lines) {
        var entries = new HashMap<String, EJLReferences.Kind>();
        for (String line : lines) {
            if (line.isBlank()) continue;
            String[] pair = line.strip().split("\\s+");
            if (pair.length != 2 || entries.putIfAbsent(pair[1], EJLReferences.Kind.valueOf(pair[0])) != null) {
                throw new IllegalArgumentException("invalid or repeated catalogue entry " + line);
            }
        }
        return Map.copyOf(entries);
    }

    private static EJLReferences.Source read(String file) throws IOException {
        return new EJLReferences.Source(file, Files.readString(Path.of(file)));
    }

    public static void main(String[] args) {
        try {
            if (args.length != 3) throw new IllegalArgumentException("expected EJL, J0 and catalogue files");
            var analysis = analyse(read(args[0]), read(args[1]), catalogue(Files.readAllLines(Path.of(args[2]))));
            System.out.println("assertion\tcase\tquery\tformula\tholds");
            for (var scenario : analysis.cases()) {
                for (var test : analysis.tests()) {
                    System.out.printf("%s\t%s\t%s\t%s\t%b%n", analysis.owner(), scenario.name(),
                            test.label(), test.formula(), scenario.model().holds(test.formula()));
                }
            }
        } catch (IllegalArgumentException | ParseCancellationException | IOException error) {
            System.err.println(error.getMessage());
            System.exit(1);
        }
    }
}
