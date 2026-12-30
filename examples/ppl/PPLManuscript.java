import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.StringJoiner;
import org.antlr.v4.runtime.tree.ParseTree;

/** The manuscript declares scope and order. Only host records may supply files. */
record PPLManuscript(String name, String contract, String inquiry, List<String> chapters,
                     Map<String, String> supplies, Map<String, List<String>> profiles,
                     Map<String, Itinerary> routes) {
    record Itinerary(String profile, String style) {}

    static PPLManuscript read(PPLParser.ManuscriptContext doc) {
        String digest = PPLReader.decode(doc.STRING());
        if (!digest.matches("[a-f0-9]{64}")) {
            throw PPLReader.error(doc.STRING().getSymbol(), "expected a lowercase SHA-256 contract digest");
        }
        String inquiry = null;
        if (doc.inquiry() != null) {
            var value = doc.inquiry().STRING();
            inquiry = PPLReader.decode(value);
            if (!inquiry.matches("[a-f0-9]{64}")) {
                throw PPLReader.error(value.getSymbol(), "expected a lowercase SHA-256 inquiry digest");
            }
        }
        var chapters = new ArrayList<String>();
        var supplies = new LinkedHashMap<String, String>();
        var profiles = new LinkedHashMap<String, List<String>>();
        var routes = new LinkedHashMap<String, Itinerary>();
        for (var chapter : doc.chapter()) {
            String id = chapter.name().getText();
            if (chapters.contains(id)) throw PPLReader.error(chapter.start, "duplicate chapter " + id);
            chapters.add(id);
        }
        for (var link : doc.supply()) {
            String key = link.name(0).getText() + "." + link.name(1).getText();
            String value = link.name(2).getText() + "." + link.name(3).getText();
            if (supplies.putIfAbsent(key, value) != null) {
                throw PPLReader.error(link.start, "duplicate supply " + key);
            }
        }
        for (var item : doc.profile()) {
            String id = item.name(0).getText();
            var skills = item.name().stream().skip(1).map(ParseTree::getText).toList();
            if (profiles.putIfAbsent(id, skills) != null || skills.stream().distinct().count() != skills.size()) {
                throw PPLReader.error(item.start, "duplicate profile or entry skill in " + id);
            }
        }
        for (var path : doc.itinerary()) {
            String id = path.name(0).getText();
            var route = new Itinerary(path.name(1).getText(), path.style().getText());
            if (routes.putIfAbsent(id, route) != null) {
                throw PPLReader.error(path.start, "duplicate route " + id);
            }
        }
        return new PPLManuscript(doc.name().getText(), digest, inquiry, chapters, supplies, profiles, routes);
    }

    String json() {
        var links = new StringJoiner(",", "{", "}");
        var paths = new StringJoiner(",", "{", "}");
        supplies.forEach((k, v) -> links.add(PPLWriter.quote(k) + ":" + PPLWriter.quote(v)));
        routes.forEach((k, v) -> paths.add(PPLWriter.quote(k) + ":{\"profile\":" + PPLWriter.quote(v.profile)
                + ",\"style\":" + PPLWriter.quote(v.style) + "}"));
        return "{\"version\":\"PPL/1\",\"manuscript\":" + PPLWriter.quote(name)
                + ",\"contract\":" + PPLWriter.quote(contract)
                + (inquiry == null ? "" : ",\"inquiry\":" + PPLWriter.quote(inquiry))
                + ",\"chapters\":" + PPLWriter.array(chapters, true)
                + ",\"supplies\":" + links + ",\"profiles\":" + PPLWriter.index(profiles)
                + ",\"routes\":" + paths + "}";
    }

    String format() {
        var out = new StringBuilder("PPL/1 manuscript " + name + " contract \"" + contract + "\" {\n");
        if (inquiry != null) out.append("  inquiry \"").append(inquiry).append("\";\n");
        chapters.forEach(k -> out.append("  chapter ").append(k).append(";\n"));
        supplies.forEach((k, v) -> out.append("  supply ").append(k).append(" from ").append(v).append(";\n"));
        profiles.forEach((k, v) -> out.append("  profile ").append(k).append(" knows ")
                .append(PPLWriter.array(v, false)).append(";\n"));
        routes.forEach((k, v) -> out.append("  route ").append(k).append(" for ")
                .append(v.profile).append(" ").append(v.style).append(";\n"));
        return out.append("}\n").toString();
    }
}
