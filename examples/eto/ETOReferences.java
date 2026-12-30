import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.regex.Pattern;

import org.antlr.v4.runtime.BaseErrorListener;
import org.antlr.v4.runtime.CharStreams;
import org.antlr.v4.runtime.CommonTokenStream;
import org.antlr.v4.runtime.RecognitionException;
import org.antlr.v4.runtime.Recognizer;
import org.antlr.v4.runtime.Token;
import org.antlr.v4.runtime.misc.ParseCancellationException;

/** Source navigation for the standalone ETO grammar. No file access or evaluation. */
public final class ETOReferences {
    public record Source(String file, String text) {}
    public record Site(String file, String label) {
        private static final Pattern ASCII = Pattern.compile("([A-Z]+)([1-9][0-9]*)");

        // Registers and qualified citations can use D12 for the source label D₁₂.
        public Site {
            var match = ASCII.matcher(label);
            if (match.matches()) {
                var canonical = new StringBuilder(match.group(1));
                match.group(2).chars().forEach(c -> canonical.append((char) ('₀' + c - '0')));
                label = canonical.toString();
            }
        }
    }
    public record Location(Site site, int line) {}
    public record Link(Location from, int column, String reference, Location to) {}

    private static final BaseErrorListener ERRORS = new BaseErrorListener() {
        @Override
        public void syntaxError(Recognizer<?, ?> source, Object token, int line, int column,
                                String message, RecognitionException cause) {
            throw new ParseCancellationException(source.getInputStream().getSourceName()
                    + ":" + line + ":" + (column + 1) + " " + message);
        }
    };

    public static ETOParser.DocumentContext parse(Source source) {
        var lexer = new ETOLexer(CharStreams.fromString(source.text(), source.file()));
        lexer.removeErrorListeners();
        lexer.addErrorListener(ERRORS);
        var parser = new ETOParser(new CommonTokenStream(lexer));
        parser.removeErrorListeners();
        parser.addErrorListener(ERRORS);
        return parser.document();
    }

    private final Map<Site, Location> labels = new HashMap<>();
    private final Map<String, Location> definitions = new HashMap<>();
    private final Map<String, Location> questions = new HashMap<>();
    private final Map<String, List<String>> files = new HashMap<>();
    private final Set<Location> earlier = new HashSet<>();
    // Only claims may look ahead, and only as far as their own subtree extends.
    private final Map<Site, Integer> subtreeEnd = new HashMap<>();
    private final Map<String, Location> localOwners = new HashMap<>();
    private final List<Link> links = new ArrayList<>();

    private ETOReferences() {}

    /** Sources are in reading order. Supply older definition names and known citation titles explicitly. */
    public static List<Link> resolve(List<Source> sources, Map<Site, String> registered,
                                     Map<String, String> titles) {
        var index = new ETOReferences();
        // A finding can raise a question whose introduction comes in another outline.
        // Index those names without making later labels or definitions available.
        var trees = sources.stream().map(ETOReferences::parse).toList();
        for (int i = 0; i < sources.size(); i++) {
            String file = sources.get(i).file();
            String base = file.substring(1 + Math.max(file.lastIndexOf('/'), file.lastIndexOf('\\')));
            index.files.computeIfAbsent(base, k -> new ArrayList<>()).add(file);
            var tree = trees.get(i);
            index.indexQuestions(file, tree.root().start, tree.root().body());
            for (var entry : tree.entry()) index.indexQuestions(file, entry.start, entry.body());
        }
        for (int i = 0; i < sources.size(); i++) {
            var source = sources.get(i);
            var tree = trees.get(i);
            index.localOwners.clear();
            var ancestors = new ArrayList<Site>();
            ancestors.add(new Site(source.file(), tree.root().start.getText()));
            index.declare(source.file(), tree.root().start);
            int depth = 0;
            for (var entry : tree.entry()) {
                int next = entry.start.getCharPositionInLine() / 4;
                if (next > depth + 1) throw error(source.file(), entry.start, "skipped indentation level");
                depth = next;
                index.declare(source.file(), entry.start);
                while (ancestors.size() > depth) {
                    index.subtreeEnd.put(ancestors.remove(ancestors.size() - 1), entry.start.getLine());
                }
                var site = new Site(source.file(), entry.start.getText());
                ancestors.add(site);
                if (entry.start.getType() == ETOLexer.DEFINITION) {
                    String owner = registered.get(site);
                    if (entry.body().annotation() != null) {
                        for (var ref : entry.body().annotation().reference()) {
                            if (ref instanceof ETOParser.DefinitionDeclarationContext def) {
                                owner = def.TOPIC().getText() + "." + def.NAME().getText();
                            }
                        }
                    }
                    if (owner != null) index.localOwners.putIfAbsent(owner, index.labels.get(site));
                }
            }
            for (var ancestor : ancestors) index.subtreeEnd.put(ancestor, Integer.MAX_VALUE);
            index.visit(source.file(), tree.root().start, tree.root().body(), registered, titles);
            for (var entry : tree.entry()) {
                index.visit(source.file(), entry.start, entry.body(), registered, titles);
            }
        }
        for (var site : registered.keySet()) {
            if (!index.labels.containsKey(site)) throw new IllegalArgumentException("Missing site " + site);
        }
        return List.copyOf(index.links);
    }

    private static IllegalArgumentException error(String file, Token at, String reason) {
        return new IllegalArgumentException(file + ":" + at.getLine() + ":"
                + (at.getCharPositionInLine() + 1) + " " + reason + " (" + at.getText() + ")");
    }

    private void declare(String file, Token label) {
        var site = new Site(file, label.getText());
        if (labels.putIfAbsent(site, new Location(site, label.getLine())) != null) {
            throw error(file, label, "duplicate label");
        }
    }

    private void indexQuestions(String file, Token label, ETOParser.BodyContext body) {
        if (body.annotation() == null) return;
        for (var ref : body.annotation().reference()) {
            if (ref instanceof ETOParser.QuestionReferenceContext q) {
                String key = q.TOPIC().getText() + "." + q.NAME().getText();
                var here = new Location(new Site(file, label.getText()), label.getLine());
                var previous = questions.putIfAbsent(key, here);
                if (previous != null && !previous.equals(here)) {
                    throw error(file, ref.start, key + " already introduced at " + previous);
                }
            }
        }
    }

    private String outline(String topic, Map<String, String> titles) {
        String base = topic + ".eto";
        String alias = titles.getOrDefault(topic, titles.get(base));
        if (alias != null) return alias;
        var matches = files.getOrDefault(base, List.of());
        return matches.size() == 1 ? matches.get(0) : null;
    }

    private void visit(String file, Token label, ETOParser.BodyContext body,
                       Map<Site, String> registered, Map<String, String> titles) {
        var site = new Site(file, label.getText());
        var from = labels.get(site);
        mentions(from, body.proposition().atom(), titles);

        String owner = registered.get(site);
        boolean definition = label.getType() == ETOLexer.DEFINITION;
        if (body.annotation() != null) {
            var seen = new HashSet<String>();
            boolean hasEalName = false;
            for (var ref : body.annotation().reference()) {
                if (!seen.add(ref.getText())) throw error(file, ref.start, "repeated reference");
                if (ref instanceof ETOParser.DefinitionDeclarationContext def) {
                    String key = def.TOPIC().getText() + "." + def.NAME().getText();
                    if (owner != null && !owner.equals(key)) {
                        throw error(file, ref.start, "conflicting definition names");
                    }
                    owner = key;
                } else if (ref instanceof ETOParser.DefinitionUseContext use) {
                    String key = use.TOPIC().getText() + "." + use.NAME().getText();
                    var to = definitions.get(key);
                    if (to == null && (label.getType() == ETOLexer.ROOT || label.getType() == ETOLexer.CLAIM)) {
                        var local = localOwners.get(key);
                        if (local != null && from.line() < local.line() && local.line() < subtreeEnd.get(site)) {
                            to = local;
                        }
                    }
                    link(from, ref.start, ref.getText(), to);
                } else if (ref instanceof ETOParser.RaisesReferenceContext q) {
                    String key = q.TOPIC().getText() + "." + q.NAME().getText();
                    link(from, ref.start, ref.getText(), questions.get(key));
                } else if (ref instanceof ETOParser.AnswersReferenceContext q) {
                    var to = questions.get(q.TOPIC().getText() + "." + q.NAME().getText());
                    link(from, ref.start, ref.getText(), earlier.contains(to) ? to : null);
                } else if (ref instanceof ETOParser.BuildsReferenceContext b) {
                    String target = outline(b.TOPIC().getText(), titles);
                    var to = labels.get(new Site(target, b.NAME().getText()));
                    link(from, ref.start, ref.getText(), earlier.contains(to) ? to : null);
                } else if (definition && ref instanceof ETOParser.EalReferenceContext) {
                    if (hasEalName) throw error(file, ref.start, "ambiguous EAL term");
                    hasEalName = true;
                }
            }
        }
        // Register only after resolving the entire group, ruling out self-use in either order.
        if (owner != null) {
            if (!definition) throw error(file, label, "only D can own a definition");
            var previous = definitions.putIfAbsent(owner, from);
            if (previous != null) throw error(file, label, owner + " already defined at " + previous);
        }
        earlier.add(from);
    }

    private static final Pattern SUBSCRIPTS = Pattern.compile("[₀-₉]+");

    private void mentions(Location from, List<ETOParser.AtomContext> atoms, Map<String, String> titles) {
        String scope = null;
        int last = -1;
        for (int i = 0; i < atoms.size(); i++) {
            var atom = atoms.get(i);
            if (atom.MENTION() == null && atom.ASCII_LABEL() == null) continue;
            String prefix = i == 0 ? "" : atoms.get(i - 1).getText();
            if (i >= 2 && prefix.equals(",") && atoms.get(i - 2).FILE_NAME() != null) {
                String file = atoms.get(i - 2).getText();
                scope = titles.getOrDefault(file, file);
            } else if (last < 0 || i != last + 2 || !prefix.equals("and")) {
                // In "Meter G₁ and G₂" both mentions share the title.
                scope = titles.get(prefix);
            }
            last = i;
            String word = atom.getText();
            if (atom.ASCII_LABEL() != null && scope == null) continue; // R1 can be a component.
            String label = word;
            if (atom.MENTION() != null) {
                var digits = SUBSCRIPTS.matcher(word);
                digits.find(); // The lexer guarantees at least one subscript.
                label = word.substring(0, digits.end());
            }
            String file = scope == null ? from.site().file() : scope;
            link(from, atom.start, word, labels.get(new Site(file, label)));
        }
    }

    private void link(Location from, Token at, String reference, Location to) {
        if (to == null) throw error(from.site().file(), at, "unknown or premature reference " + reference);
        links.add(new Link(from, at.getCharPositionInLine() + 1, reference, to));
    }
}
