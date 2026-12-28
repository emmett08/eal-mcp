import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;

import org.antlr.v4.runtime.Token;

/** Resolve one ETO and its local EJL companion, independently of proof or evidential status. */
public final class EJLCompanion {
    public record Link(ETOReferences.Site site, String claim, String proposition,
                       EJLReferences.Location target) {}
    private record Use(ETOReferences.Site site, String claim, ETOParser.EjlReferenceContext ref) {}
    private record Application(String name, String claim) {}

    private final String topic;
    private final List<Use> uses = new ArrayList<>();
    private final Set<String> labels = new HashSet<>();
    private final List<String> parents = new ArrayList<>();
    private final Map<String, EJLReferences.Kind> catalogue = new HashMap<>();

    private EJLCompanion(String topic, Map<String, EJLReferences.Kind> external) {
        if (!topic.matches("[a-z][a-z0-9-]*")) throw new IllegalArgumentException("Invalid topic " + topic);
        this.topic = topic;
        // The outline alone declares its own claim labels.
        external.forEach((key, kind) -> {
            if (!key.startsWith(topic + ".C")) catalogue.put(key, kind);
        });
    }

    /** Pass the normal EJL catalogue. Local claims are derived from the ETO. */
    public static List<Link> resolve(String topic, ETOReferences.Source outline, EJLReferences.Source note,
                                     Map<String, EJLReferences.Kind> external) {
        var pair = new EJLCompanion(topic, external);
        var tree = ETOReferences.parse(outline);
        pair.read(tree.root().start, tree.root().body());
        for (var entry : tree.entry()) pair.read(entry.start, entry.body());
        return pair.match(EJLReferences.checkedDocument(note, pair.catalogue));
    }

    private static EJLReferences.Location at(Token token) {
        return new EJLReferences.Location(token.getInputStream().getSourceName(),
                token.getLine(), token.getCharPositionInLine() + 1);
    }

    private void read(Token token, ETOParser.BodyContext body) {
        int depth = token.getCharPositionInLine() / 4;
        if (depth > parents.size()) throw new IllegalArgumentException(at(token) + " skipped indentation level");
        parents.subList(depth, parents.size()).clear();
        String label = token.getText();
        if (!labels.add(label)) throw new IllegalArgumentException(at(token) + " duplicate " + label);
        String claim;
        if (token.getType() == ETOLexer.ROOT || token.getType() == ETOLexer.CLAIM) {
            var id = new StringBuilder(topic).append(".C");
            label.substring(1).chars().forEach(c -> id.append(c - '₀'));
            claim = id.toString();
            catalogue.put(claim, EJLReferences.Kind.CLAIM);
        } else {
            claim = parents.get(depth - 1);
        }
        parents.add(claim);
        if (body.annotation() == null) return;
        var seen = new HashSet<String>();
        for (var ref : body.annotation().reference()) {
            if (!(ref instanceof ETOParser.EjlReferenceContext ejl)) continue;
            if (!ejl.TOPIC().getText().equals(topic) || !seen.add(ejl.getText())) {
                throw new IllegalArgumentException(at(ejl.start) + " wrong topic or repeated " + ejl.getText());
            }
            uses.add(new Use(new ETOReferences.Site(at(token).file(), label), claim, ejl));
        }
    }

    private List<Link> match(EJLParser.DocumentContext tree) {
        var targets = new HashMap<String, EJLReferences.Location>();
        var ambiguous = new HashSet<String>();
        var expected = new LinkedHashMap<Application, EJLReferences.Location>();
        for (var discipline : tree.discipline()) {
            for (var prop : discipline.proposition()) {
                String name = prop.ID().getText();
                var location = at(prop.ID().getSymbol());
                if (targets.putIfAbsent(name, location) != null) ambiguous.add(name);
                var applies = prop.assertion().appliesTo();
                if (applies == null) continue;
                for (var ref : applies.claimRef()) {
                    if (ref.CLAIM_SITE() != null && ref.getText().startsWith(topic + ".")) {
                        expected.put(new Application(name, ref.getText()), at(ref.start));
                    }
                }
            }
        }
        var found = new HashSet<Application>();
        var links = new ArrayList<Link>();
        for (var use : uses) {
            String name = use.ref().NAME().getText();
            var key = new Application(name, use.claim());
            if (ambiguous.contains(name) || !expected.containsKey(key)) {
                throw new IllegalArgumentException(at(use.ref().start) + " expected a unique proposition "
                        + name + " applying to " + use.claim());
            }
            found.add(key);
            links.add(new Link(use.site(), use.claim(), name, targets.get(name)));
        }
        expected.keySet().removeAll(found);
        if (!expected.isEmpty()) {
            var missing = expected.entrySet().iterator().next();
            throw new IllegalArgumentException(missing.getValue() + " missing ejl:" + topic + "."
                    + missing.getKey().name() + " for " + missing.getKey().claim());
        }
        return List.copyOf(links);
    }
}
