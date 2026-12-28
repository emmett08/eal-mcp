import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

import org.antlr.v4.runtime.BaseErrorListener;
import org.antlr.v4.runtime.CharStreams;
import org.antlr.v4.runtime.CommonTokenStream;
import org.antlr.v4.runtime.RecognitionException;
import org.antlr.v4.runtime.Recognizer;
import org.antlr.v4.runtime.Token;
import org.antlr.v4.runtime.misc.ParseCancellationException;
import org.antlr.v4.runtime.tree.TerminalNode;

/** Index EJL/1 references against a caller-supplied catalogue. No IO or assessment. */
public final class EJLReferences extends EJLBaseVisitor<Void> {
    public record Source(String file, String text) {}
    public record Location(String file, int line, int column) {
        @Override public String toString() { return file + ":" + line + ":" + column; }
    }
    public enum Kind { DEFINITION, CLAIM, ARGUMENT, SOURCE }
    public enum Relation {
        REQUIRES, DEFINITION, STATEMENT, JUSTIFICATION, SOURCE, APPLIES_TO, RELIANCE
    }
    public record Link(String owner, Relation relation, String target, Location at) {}
    public record Index(List<Link> links, List<String> conceptOrder) {}

    static final BaseErrorListener ERRORS = new BaseErrorListener() {
        @Override
        public void syntaxError(Recognizer<?, ?> source, Object token, int line, int column,
                                String message, RecognitionException cause) {
            var at = new Location(source.getInputStream().getSourceName(), line, column + 1);
            throw new ParseCancellationException(at + " " + message);
        }
    };

    public static EJLParser.DocumentContext parse(Source source) {
        var lexer = new EJLLexer(CharStreams.fromString(source.text(), source.file()));
        lexer.removeErrorListeners();
        lexer.addErrorListener(ERRORS);
        var parser = new EJLParser(new CommonTokenStream(lexer));
        parser.removeErrorListeners();
        parser.addErrorListener(ERRORS);
        return parser.document();
    }

    private final Map<String, Location> declarations = new LinkedHashMap<>();
    private final Map<String, List<Link>> prerequisites = new LinkedHashMap<>();
    private final List<Link> links = new ArrayList<>();
    private String discipline;
    private String owner;

    private EJLReferences() {}

    public static Index resolve(List<Source> files, Map<String, Kind> catalogue) {
        var index = new EJLReferences();
        for (var file : files) index.visit(parse(file));
        return index.resolve(catalogue);
    }

    static EJLParser.DocumentContext checkedDocument(Source file, Map<String, Kind> catalogue) {
        var tree = parse(file);
        var index = new EJLReferences();
        index.visit(tree);
        index.resolve(catalogue);
        return tree;
    }

    private Index resolve(Map<String, Kind> catalogue) {
        for (var link : links) check(link, catalogue);
        return new Index(List.copyOf(links), order());
    }

    private static Location location(Token token) {
        return new Location(token.getInputStream().getSourceName(),
                token.getLine(), token.getCharPositionInLine() + 1);
    }

    private String declare(String prefix, TerminalNode name) {
        String id = prefix + name.getText();
        var at = location(name.getSymbol());
        var previous = declarations.putIfAbsent(id, at);
        if (previous != null) {
            throw new IllegalArgumentException(at + " duplicate " + id + ", first declared at " + previous);
        }
        return id;
    }

    @Override public Void visitDiscipline(EJLParser.DisciplineContext ctx) {
        discipline = declare("", ctx.ID());
        return visitChildren(ctx);
    }

    @Override public Void visitConcept(EJLParser.ConceptContext ctx) {
        owner = declare(discipline + ".", ctx.ID());
        prerequisites.put(owner, new ArrayList<>());
        return visitChildren(ctx);
    }

    @Override public Void visitProposition(EJLParser.PropositionContext ctx) {
        owner = declare(discipline + ".", ctx.ID());
        return visitChildren(ctx);
    }

    @Override public Void visitDistinction(EJLParser.DistinctionContext ctx) {
        String concept = owner;
        owner = declare(concept + ".", ctx.ID());
        visitChildren(ctx);
        owner = concept;
        return null;
    }

    @Override public Void visitTerminal(TerminalNode node) {
        var token = node.getSymbol();
        if (token.getType() == EJLLexer.TEXT) {
            String text = token.getText();
            if (text.substring(1, text.length() - 1).isBlank()) {
                throw new IllegalArgumentException(location(token) + " blank text");
            }
        }
        return null;
    }

    private void link(Relation relation, TerminalNode ref) {
        if (ref != null) links.add(new Link(owner, relation, ref.getText(), location(ref.getSymbol())));
    }

    @Override public Void visitDefinition(EJLParser.DefinitionContext ctx) {
        link(Relation.DEFINITION, ctx.DEF_REF());
        link(Relation.DEFINITION, ctx.EAL_REF());
        return visitChildren(ctx);
    }

    @Override public Void visitAssertion(EJLParser.AssertionContext ctx) {
        link(Relation.STATEMENT, ctx.EAL_REF());
        return visitChildren(ctx);
    }

    @Override public Void visitJustification(EJLParser.JustificationContext ctx) {
        link(Relation.JUSTIFICATION, ctx.EAL_REF());
        return visitChildren(ctx);
    }

    @Override public Void visitReliance(EJLParser.RelianceContext ctx) {
        link(Relation.RELIANCE, ctx.EAL_REF());
        return visitChildren(ctx);
    }

    @Override public Void visitPrerequisites(EJLParser.PrerequisitesContext ctx) {
        list(Relation.REQUIRES, ctx.conceptRef());
        return null;
    }

    @Override public Void visitSource(EJLParser.SourceContext ctx) {
        list(Relation.SOURCE, ctx.key());
        return null;
    }

    @Override public Void visitAppliesTo(EJLParser.AppliesToContext ctx) {
        list(Relation.APPLIES_TO, ctx.claimRef());
        return null;
    }

    private void list(Relation relation, List<? extends org.antlr.v4.runtime.ParserRuleContext> entries) {
        var seen = new HashSet<String>();
        for (var entry : entries) {
            String target = entry.getText();
            if (relation == Relation.REQUIRES && !target.contains(".")) target = discipline + "." + target;
            var at = location(entry.start);
            if (!seen.add(target)) throw new IllegalArgumentException(at + " repeated reference " + target);
            links.add(new Link(owner, relation, target, at));
        }
    }

    private void check(Link link, Map<String, Kind> catalogue) {
        if (link.relation() == Relation.REQUIRES) {
            if (!prerequisites.containsKey(link.target())) {
                throw new IllegalArgumentException(link.at() + " expected a concept: " + link.target());
            }
            // Only concepts can be targets, so only their edges can form cycles.
            if (prerequisites.containsKey(link.owner())) prerequisites.get(link.owner()).add(link);
            return;
        }
        Kind expected = switch (link.relation()) {
            case DEFINITION -> Kind.DEFINITION;
            case STATEMENT, APPLIES_TO -> Kind.CLAIM;
            case JUSTIFICATION, RELIANCE -> Kind.ARGUMENT;
            case SOURCE -> Kind.SOURCE;
            case REQUIRES -> throw new AssertionError();
        };
        Kind found = catalogue.get(link.target());
        if (found != expected) {
            throw new IllegalArgumentException(link.at() + " expected " + expected + " for "
                    + link.target() + ", found " + (found == null ? "no entry" : found));
        }
    }

    // Iterative depth-first traversal keeps long prerequisite chains off the call stack.
    private List<String> order() {
        var ordered = new ArrayList<String>();
        var done = new HashSet<String>();
        var active = new HashSet<String>();
        record Frame(String concept, java.util.Iterator<Link> edges) {}
        var stack = new ArrayDeque<Frame>();
        for (var root : prerequisites.keySet()) {
            if (done.contains(root)) continue;
            active.add(root);
            stack.push(new Frame(root, prerequisites.get(root).iterator()));
            while (!stack.isEmpty()) {
                var frame = stack.peek();
                if (frame.edges().hasNext()) {
                    var edge = frame.edges().next();
                    if (done.contains(edge.target())) continue;
                    if (!active.add(edge.target())) {
                        throw new IllegalArgumentException(edge.at() + " prerequisite cycle from "
                                + edge.owner() + " to " + edge.target());
                    }
                    stack.push(new Frame(edge.target(), prerequisites.get(edge.target()).iterator()));
                } else {
                    stack.pop();
                    active.remove(frame.concept());
                    done.add(frame.concept());
                    ordered.add(frame.concept());
                }
            }
        }
        return List.copyOf(ordered);
    }
}
