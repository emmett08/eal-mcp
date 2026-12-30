import java.util.ArrayList;
import java.util.Collections;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

import org.antlr.v4.runtime.BaseErrorListener;
import org.antlr.v4.runtime.CharStreams;
import org.antlr.v4.runtime.CommonTokenStream;
import org.antlr.v4.runtime.RecognitionException;
import org.antlr.v4.runtime.Recognizer;
import org.antlr.v4.runtime.Token;
import org.antlr.v4.runtime.tree.ParseTree;
import org.antlr.v4.runtime.tree.TerminalNode;

/** Lower a complete PPL/1 parse tree without resolving any references. */
public final class PPLReader extends PPLBaseVisitor<PPLReader.Field> {
    public record Plan(String name, String contract, List<Unit> units, List<Shortcut> shortcuts) {}
    public record Unit(String name, List<Step> steps) {}
    public record Shortcut(String from, String to) {}
    public record Step(String role, String id, String text, int line, int column,
                       Map<String, Field> fields) {}

    public sealed interface Field permits Scalar, Sequence, Bindings {}
    public record Scalar(String value, boolean quoted) implements Field {}
    public record Sequence(List<String> values, boolean quoted) implements Field {}
    public record Bindings(Map<String, String> entries) implements Field {}

    private static final BaseErrorListener ERRORS = new BaseErrorListener() {
        @Override
        public void syntaxError(Recognizer<?, ?> source, Object symbol, int line, int column,
                                String message, RecognitionException cause) {
            throw new IllegalArgumentException(source.getInputStream().getSourceName()
                    + ":" + line + ":" + (column + 1) + " " + message);
        }
    };

    static IllegalArgumentException error(Token token, String message) {
        return new IllegalArgumentException(token.getInputStream().getSourceName()
                + ":" + token.getLine() + ":" + (token.getCharPositionInLine() + 1) + " " + message);
    }

    static PPLParser parser(String file, String source) {
        var lexer = new PPLLexer(CharStreams.fromString(source, file));
        lexer.removeErrorListeners();
        lexer.addErrorListener(ERRORS);
        var parser = new PPLParser(new CommonTokenStream(lexer));
        parser.removeErrorListeners();
        parser.addErrorListener(ERRORS);
        return parser;
    }

    public static Plan parse(String file, String source) {
        return new PPLReader().lower(parser(file, source).document());
    }

    static boolean manuscript(PPLParser parser) {
        return "manuscript".equals(parser.getInputStream().LT(2).getText());
    }

    static Plan chapter(PPLParser parser) {
        return new PPLReader().lower(parser.document());
    }

    private Plan lower(PPLParser.DocumentContext doc) {
        String digest = decode(doc.STRING());
        if (!digest.matches("[a-f0-9]{64}")) {
            throw error(doc.STRING().getSymbol(), "expected a lowercase SHA-256 contract digest");
        }
        var names = new HashSet<String>();
        var units = new ArrayList<Unit>();
        for (var unit : doc.unitBlock()) {
            String name = unit.name().getText();
            if (!names.add(name)) throw error(unit.name().start, "duplicate unit " + name);
            units.add(new Unit(name, unit.step().stream().map(this::lower).toList()));
        }
        var shortcuts = doc.shortcut().stream()
                .map(s -> new Shortcut(s.name(0).getText(), s.name(1).getText())).toList();
        return new Plan(doc.name().getText(), digest, List.copyOf(units), shortcuts);
    }

    private Step lower(PPLParser.StepContext step) {
        var fields = new LinkedHashMap<String, Field>();
        for (var attr : step.attribute()) {
            String key = attr.start.getText();
            if (fields.putIfAbsent(key, visit(attr)) != null) {
                throw error(attr.start, "duplicate field " + key);
            }
        }
        Token at = step.start;
        return new Step(at.getText(), step.name().getText(), decode(step.STRING()),
                at.getLine(), at.getCharPositionInLine() + 1, Collections.unmodifiableMap(fields));
    }

    @Override public Field visitNamesAttribute(PPLParser.NamesAttributeContext ctx) {
        return new Sequence(ctx.name().stream().map(ParseTree::getText).toList(), false);
    }

    @Override public Field visitAnchorsAttribute(PPLParser.AnchorsAttributeContext ctx) {
        return new Sequence(ctx.ANCHOR().stream().map(ParseTree::getText).toList(), false);
    }

    @Override public Field visitSourcesAttribute(PPLParser.SourcesAttributeContext ctx) {
        return new Sequence(ctx.STRING().stream().map(PPLReader::decode).toList(), true);
    }

    @Override public Field visitRefAttribute(PPLParser.RefAttributeContext ctx) {
        return new Scalar(ctx.name().getText(), false);
    }

    @Override public Field visitTextAttribute(PPLParser.TextAttributeContext ctx) {
        return new Scalar(decode(ctx.STRING()), true);
    }

    @Override public Field visitBindingsAttribute(PPLParser.BindingsAttributeContext ctx) {
        var entries = new TreeMap<String, String>();
        for (var binding : ctx.binding()) {
            String key = binding.name().getText();
            if (entries.putIfAbsent(key, decode(binding.STRING())) != null) {
                throw error(binding.start, "duplicate binding " + key);
            }
        }
        return new Bindings(Collections.unmodifiableMap(entries));
    }

    // STRING has already checked escape syntax. Reject unpaired UTF-16 escapes
    // before output encoding could silently replace a character.
    static String decode(TerminalNode node) {
        String token = node.getText();
        var out = new StringBuilder();
        for (int i = 1; i < token.length() - 1; i++) {
            char ch = token.charAt(i);
            if (ch == '\\') {
                ch = switch (token.charAt(++i)) {
                    case 'b' -> '\b';
                    case 'f' -> '\f';
                    case 'n' -> '\n';
                    case 'r' -> '\r';
                    case 't' -> '\t';
                    case 'u' -> {
                        int codeUnit = Integer.parseInt(token, i + 1, i + 5, 16);
                        i += 4;
                        yield (char) codeUnit;
                    }
                    default -> token.charAt(i);
                };
            }
            out.append(ch);
        }
        if (out.codePoints().anyMatch(cp -> cp >= 0xd800 && cp <= 0xdfff)) {
            throw error(node.getSymbol(), "unpaired Unicode surrogate");
        }
        return out.toString();
    }
}
