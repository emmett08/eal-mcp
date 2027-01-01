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

    private final MathScope math;

    private ETOReferences(Map<String, Binding> previous) {
        math = new MathScope(previous);
    }

    public enum MathKind { DEFINITION, RESULT, ASSUMPTION }
    /** The exact authored body includes the dependency pins. Location is diagnostic only. */
    public record Binding(Location owner, MathKind kind, String revision, String body,
                          List<String> assumptions) {}
    public record Resolution(List<Link> links, Map<String, Binding> bindings) {}

    /** One active revision per qualified name. Declarations take effect after the whole group. */
    static final class MathScope {
        private final Map<String, Binding> bindings = new HashMap<>();
        private final Map<String, Binding> previous;
        private final Map<String, Location> unpinnedUses = new HashMap<>();

        MathScope(Map<String, Binding> previous) {
            this.previous = previous;
        }

        private record Key(String name, String revision) {
            static Key of(ETOParser.ReferenceContext ref) {
                String text = ref.getText();
                int at = text.lastIndexOf('@');
                return new Key(text.substring(ref.start.getText().length(), at), text.substring(at + 1));
            }

            // Canonical positive decimal strings, including revisions wider than a machine word.
            boolean olderThan(String other) {
                return revision.length() < other.length()
                        || (revision.length() == other.length() && revision.compareTo(other) < 0);
            }
        }

        private void resolveUses(Location from, List<ETOParser.ReferenceContext> refs, Set<String> group,
                                 Map<ETOParser.ReferenceContext, Location> links) {
            String file = from.site().file();
            for (var ref : refs) {
                if (ref instanceof ETOParser.DefinitionUseContext use) {
                    String name = use.TOPIC().getText() + "." + use.NAME().getText();
                    var target = bindings.get(name);
                    if (target == null) {
                        // A claim can introduce an unversioned definition in its own subtree.
                        unpinnedUses.putIfAbsent(name, from);
                    } else if (target.kind() == MathKind.DEFINITION
                            && !group.contains("applies:" + name + "@" + target.revision())) {
                        throw error(file, ref.start, "versioned definition requires applies:" + name
                                + "@" + target.revision());
                    }
                }
                boolean premise = ref instanceof ETOParser.AssumptionDependencyContext;
                if (!premise && !(ref instanceof ETOParser.MathApplicationContext)) continue;
                var key = Key.of(ref);
                var target = bindings.get(key.name());
                if (target == null) {
                    throw error(file, ref.start, "unknown or premature dependency " + ref.getText());
                }
                if (premise != (target.kind() == MathKind.ASSUMPTION)) {
                    throw error(file, ref.start, "wrong dependency kind for " + key.name());
                }
                if (!key.revision().equals(target.revision())) {
                    throw error(file, ref.start, "expected " + key.name() + "@" + target.revision()
                            + " at " + target.owner() + ", found " + ref.getText());
                }
                if (target.kind() == MathKind.DEFINITION && !group.contains("uses:" + key.name())) {
                    throw error(file, ref.start, "versioned definition requires uses:" + key.name());
                }
                // Induction in source order: each earlier owner has already listed its
                // inherited premises. Requiring those exact pins also rules out substitution.
                for (String required : target.assumptions()) {
                    if (!group.contains(required)) {
                        throw error(file, ref.start, ref.getText() + " needs " + required);
                    }
                }
                links.put(ref, target.owner());
            }
        }

        // An isolated PPL document can check ownership but may lack earlier chapters.
        Map<ETOParser.ReferenceContext, Location> check(Location from, Token label,
                                                       ETOParser.BodyContext body, boolean isolated) {
            var links = new HashMap<ETOParser.ReferenceContext, Location>();
            String file = from.site().file();
            var refs = body.annotation().reference();
            var group = new HashSet<String>();
            var assumptions = new ArrayList<String>();
            ETOParser.ReferenceContext declaration = null;
            for (var ref : refs) {
                group.add(ref.getText());
                if (ref instanceof ETOParser.AssumptionDependencyContext) assumptions.add(ref.getText());
                if (ref instanceof ETOParser.MathDeclarationContext
                        || ref instanceof ETOParser.AssumptionDeclarationContext) {
                    if (declaration != null) throw error(file, ref.start, "one versioned owner per entry");
                    declaration = ref;
                }
            }
            // PPL resolves dependencies over its complete ordered source index.
            if (!isolated) resolveUses(from, refs, group, links);
            if (declaration == null) return links;
            var key = Key.of(declaration);
            if (label.getType() != ETOLexer.DEFINITION && group.stream().anyMatch(s -> s.startsWith("def:"))) {
                throw error(file, declaration.start, "only D can own a definition");
            }
            MathKind kind;
            if (declaration instanceof ETOParser.AssumptionDeclarationContext) {
                if (label.getType() != ETOLexer.ASSUMPTION) {
                    throw error(file, declaration.start, "only A can declare an assumption");
                }
                kind = MathKind.ASSUMPTION;
            } else if (label.getType() == ETOLexer.DEFINITION) {
                if (unpinnedUses.containsKey(key.name())) {
                    throw error(file, declaration.start, "premature definition use at " + unpinnedUses.get(key.name()));
                }
                if (!group.contains("def:" + key.name())
                        || group.stream().filter(s -> s.startsWith("def:")).count() != 1) {
                    throw error(file, declaration.start, "versioned definition requires def:" + key.name());
                }
                kind = MathKind.DEFINITION;
            } else if (label.getType() == ETOLexer.ROOT || label.getType() == ETOLexer.CLAIM) {
                kind = MathKind.RESULT;
            } else {
                throw error(file, declaration.start, "only C or D can declare mathematics");
            }
            var binding = new Binding(from, kind, key.revision(), body.getText(), List.copyOf(assumptions));
            var prior = bindings.putIfAbsent(key.name(), binding);
            if (prior != null) {
                throw error(file, declaration.start, key.name() + " already declared at " + prior.owner());
            }
            var old = previous.get(key.name());
            if (old != null && (old.kind() != kind || key.olderThan(old.revision())
                    || (key.revision().equals(old.revision()) && !old.body().equals(binding.body())))) {
                throw error(file, declaration.start, "incompatible revision of " + key.name()
                        + " relative to " + old.owner() + "@" + old.revision());
            }
            return links;
        }
    }

    /** Occurrences are local to one ETO, even when several outlines share a catalogue.
     *  Both the standalone resolver and PPL's isolated outline index use this check. */
    static final class RiskScope {
        private final Map<String, Location> declared = new HashMap<>();

        // A qualified occurrence has the same key under each of the four tags.
        private static String key(ETOParser.ReferenceContext ref) {
            return ref.getText().substring(ref.start.getText().length());
        }

        Map<ETOParser.ReferenceContext, Location> check(Location from, ETOParser.AnnotationContext group) {
            var links = new HashMap<ETOParser.ReferenceContext, Location>();
            String file = from.site().file();
            ETOParser.ReferenceContext risk = null, control = null, remainder = null;
            Token interaction = null, assessment = null;
            boolean fallacy = false, mitigation = false, residual = false;
            for (var ref : group.reference()) {
                if (ref instanceof ETOParser.RiskDeclarationContext) {
                    if (risk != null) throw error(file, ref.start, "only one risk occurrence per entry");
                    risk = ref;
                } else if (ref instanceof ETOParser.FallacyReferenceContext) {
                    fallacy = true;
                } else if (ref instanceof ETOParser.MitigationReferenceContext) {
                    mitigation = true;
                } else if (ref instanceof ETOParser.ResidualReferenceContext) {
                    residual = true;
                } else if (ref instanceof ETOParser.AssessmentReferenceContext) {
                    assessment = ref.start;
                } else {
                    if (ref instanceof ETOParser.MitigatesReferenceContext) {
                        if (control != null) throw error(file, ref.start, "only one mitigates target per entry");
                        control = ref;
                    } else if (ref instanceof ETOParser.RemainsReferenceContext) {
                        if (remainder != null) throw error(file, ref.start, "only one remains target per entry");
                        remainder = ref;
                    } else if (ref instanceof ETOParser.InteractsReferenceContext) {
                        interaction = ref.start;
                    } else {
                        continue;
                    }
                    var target = declared.get(key(ref));
                    if (target == null) throw error(file, ref.start, "unknown or premature risk " + key(ref));
                    links.put(ref, target);
                }
            }
            if (control != null && !mitigation) throw error(file, control.start, "mitigates requires mitigation");
            if (remainder != null && !residual) throw error(file, remainder.start, "remains requires residual");
            if (control != null && residual && remainder == null) {
                throw error(file, control.start, "a residual on a named control requires remains");
            }
            if (remainder != null && mitigation && control == null) {
                throw error(file, remainder.start, "a mitigation on a named residual requires mitigates");
            }
            if (control != null && remainder != null && !key(control).equals(key(remainder))) {
                throw error(file, remainder.start, "mitigates and remains must name the same risk");
            }
            if (interaction != null && risk == null) {
                throw error(file, interaction, "interacts requires a risk on this entry");
            }
            if (assessment != null) {
                if (control == null && remainder == null && risk == null && !fallacy) {
                    throw error(file, assessment, "assessment requires a risk, fallacy, mitigates or remains");
                }
                if (risk != null && (control != null || remainder != null)) {
                    throw error(file, assessment, "assessment has two possible risk owners");
                }
            }
            // Delayed registration excludes self-links in either annotation order.
            if (risk != null && declared.putIfAbsent(key(risk), from) != null) {
                throw error(file, risk.start, "duplicate risk " + key(risk));
            }
            return links;
        }
    }

    /** Sources are in reading order. Supply older definition names and known citation titles explicitly. */
    public static List<Link> resolve(List<Source> sources, Map<Site, String> registered,
                                     Map<String, String> titles) {
        return resolveVersioned(sources, registered, titles, Map.of()).links();
    }

    /** Check against the last reviewed declarations when available. Never infer a revision. */
    public static Resolution resolveVersioned(List<Source> sources, Map<Site, String> registered,
                                               Map<String, String> titles, Map<String, Binding> previous) {
        var index = new ETOReferences(previous);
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
            var risks = new RiskScope();
            index.visit(source.file(), tree.root().start, tree.root().body(), registered, titles, risks);
            for (var entry : tree.entry()) {
                index.visit(source.file(), entry.start, entry.body(), registered, titles, risks);
            }
        }
        for (var site : registered.keySet()) {
            if (!index.labels.containsKey(site)) throw new IllegalArgumentException("Missing site " + site);
        }
        return new Resolution(List.copyOf(index.links), Map.copyOf(index.math.bindings));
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
                       Map<Site, String> registered, Map<String, String> titles, RiskScope risks) {
        var site = new Site(file, label.getText());
        var from = labels.get(site);
        mentions(from, body.proposition().atom(), titles);

        String owner = registered.get(site);
        boolean definition = label.getType() == ETOLexer.DEFINITION;
        if (body.annotation() != null) {
            var targets = risks.check(from, body.annotation());
            targets.putAll(math.check(from, label, body, false));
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
                } else if (targets.containsKey(ref)) {
                    link(from, ref.start, ref.getText(), targets.get(ref));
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
