import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.charset.CharacterCodingException;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

import org.antlr.v4.runtime.Token;
import org.antlr.v4.runtime.misc.ParseCancellationException;

/** Read one bounded UTF-8 document. Source files cannot select paths or executables. */
public final class PPLFrontend {
    private static final String INPUT = "<stdin>";
    private static final int MAX_BYTES = 2 * 1024 * 1024;
    private PPLFrontend() {}

    private static final class Outline {
        final Map<String, List<String>> links = new LinkedHashMap<>();
        final Map<String, List<String>> owners = new LinkedHashMap<>();
        private final Set<String> questions = new LinkedHashSet<>();
        private final List<String> ancestors = new ArrayList<>();
        private final ETOReferences.MathScope math = new ETOReferences.MathScope(Map.of());
        private final ETOReferences.RiskScope risks = new ETOReferences.RiskScope();

        void add(Token token, ETOParser.BodyContext body) {
            int depth = token.getCharPositionInLine() / 4;
            if (depth > ancestors.size()) throw PPLReader.error(token, "skipped ETO indentation level");
            ancestors.subList(depth, ancestors.size()).clear();
            var label = new StringBuilder();
            for (char ch : token.getText().toCharArray()) {
                label.append(ch >= '₀' && ch <= '₉' ? (char) ('0' + ch - '₀') : ch);
            }
            String id = label.toString();
            boolean claim = token.getType() == ETOLexer.ROOT || token.getType() == ETOLexer.CLAIM;
            String owner = claim ? id : ancestors.get(depth - 1);
            ancestors.add(owner);
            if (owners.putIfAbsent(id, List.of(owner)) != null) {
                throw PPLReader.error(token, "duplicate ETO label " + id);
            }
            var refs = new LinkedHashSet<String>();
            if (body.annotation() != null) {
                var here = new ETOReferences.Location(new ETOReferences.Site(INPUT, id), token.getLine());
                risks.check(here, body.annotation());
                math.check(here, token, body, true);
                for (var ref : body.annotation().reference()) {
                    if (!refs.add(ref.getText())) throw PPLReader.error(ref.start, "duplicate ETO reference");
                    if (ref instanceof ETOParser.QuestionReferenceContext && !questions.add(ref.getText())) {
                        throw PPLReader.error(ref.start, "duplicate ETO question " + ref.getText());
                    }
                }
            }
            links.put(id, List.copyOf(refs));
        }
    }

    // Parse the supplied document in isolation. Cross-file scope and the truth
    // of a referenced proposition cannot be obtained from syntax alone.
    private static Outline outline(String source) {
        var doc = ETOReferences.parse(new ETOReferences.Source(INPUT, source));
        var index = new Outline();
        index.add(doc.root().start, doc.root().body());
        for (var entry : doc.entry()) index.add(entry.start, entry.body());
        return index;
    }

    static Map<String, List<String>> eto(String source) {
        return outline(source).links;
    }

    static Map<String, List<String>> ejl(String source) {
        var doc = EJLReferences.parse(new EJLReferences.Source(INPUT, source));
        var sites = new LinkedHashMap<String, List<String>>();
        for (var discipline : doc.discipline()) {
            for (var prop : discipline.proposition()) {
                var links = new LinkedHashSet<String>();
                var targets = prop.assertion().appliesTo();
                if (targets != null) {
                    for (var ref : targets.claimRef()) {
                        if (!links.add(ref.getText())) throw PPLReader.error(ref.start, "duplicate EJL target");
                    }
                }
                String id = prop.ID().getText();
                if (sites.putIfAbsent(id, List.copyOf(links)) != null) {
                    throw PPLReader.error(prop.ID().getSymbol(), "ambiguous EJL proposition " + id);
                }
            }
        }
        return sites;
    }

    static String run(String operation, String source) {
        return switch (operation) {
            case "parse", "format" -> {
                var parser = PPLReader.parser(INPUT, source);
                boolean json = operation.equals("parse");
                if (PPLReader.manuscript(parser)) {
                    var book = PPLManuscript.read(parser.manuscript());
                    yield json ? book.json() + "\n" : book.format();
                }
                var plan = PPLReader.chapter(parser);
                yield json ? PPLWriter.json(plan) + "\n" : PPLWriter.format(plan);
            }
            case "eto" -> PPLWriter.index(eto(source)) + "\n";
            case "owners" -> PPLWriter.index(outline(source).owners) + "\n";
            case "ejl" -> PPLWriter.index(ejl(source)) + "\n";
            default -> throw new IllegalArgumentException(INPUT + ":1:1 expected parse, format, eto, owners or ejl");
        };
    }

    public static void main(String[] args) {
        try {
            if (args.length != 1) throw new IllegalArgumentException(INPUT + ":1:1 expected one operation");
            byte[] bytes = System.in.readNBytes(MAX_BYTES + 1);
            if (bytes.length > MAX_BYTES) throw new IllegalArgumentException(INPUT + ":1:1 input exceeds 2 MiB");
            String source = StandardCharsets.UTF_8.newDecoder().decode(ByteBuffer.wrap(bytes)).toString();
            System.out.write(run(args[0], source).getBytes(StandardCharsets.UTF_8));
            System.out.flush();
        } catch (IllegalArgumentException | ParseCancellationException ex) {
            System.err.println(ex.getMessage());
            System.exit(2);
        } catch (IOException ex) {
            String reason = ex instanceof CharacterCodingException ? "invalid UTF-8" : ex.getMessage();
            System.err.println(INPUT + ":1:1 " + reason);
            System.exit(2);
        }
    }
}
