import java.util.Comparator;
import java.util.List;
import java.util.Map;
import java.util.StringJoiner;

/** Two deterministic views of the same typed plan. Comments are not semantic. */
public final class PPLWriter {
    private PPLWriter() {}

    private static final List<String> ORDER = List.of(
            "needs", "components", "history", "withdraw", "sources", "anchors",
            "term", "question", "finding", "topic", "partner", "challenge", "worked",
            "scope", "result", "mechanism", "rival", "discriminator", "actors", "control",
            "justification", "cost", "residual", "boundary", "impact", "reopening",
            "criterion", "task", "context", "solution", "fatal", "status", "inputs",
            "obtain", "operation", "warrant", "output", "stop", "remedy", "premises", "rubric");

    private static String quote(String text) {
        var out = new StringBuilder("\"");
        for (int i = 0; i < text.length(); i++) {
            char ch = text.charAt(i);
            switch (ch) {
                case '"' -> out.append("\\\"");
                case '\\' -> out.append("\\\\");
                case '\n' -> out.append("\\n");
                case '\t' -> out.append("\\t");
                case '\r' -> out.append("\\r");
                default -> {
                    if (ch < 32) out.append(String.format("\\u%04x", (int) ch));
                    else out.append(ch);
                }
            }
        }
        return out.append('"').toString();
    }

    private static String array(List<String> values, boolean quoted) {
        var out = new StringJoiner(", ", "[", "]");
        for (String item : values) out.add(quoted ? quote(item) : item);
        return out.toString();
    }

    private static String field(PPLReader.Field field, boolean json) {
        if (field instanceof PPLReader.Scalar value) {
            return json || value.quoted() ? quote(value.value()) : value.value();
        }
        if (field instanceof PPLReader.Sequence list) {
            return array(list.values(), json || list.quoted());
        }
        var out = new StringJoiner(", ", "{", "}");
        var bindings = (PPLReader.Bindings) field;
        bindings.entries().forEach((k, v) -> out.add((json ? quote(k) : k) + ": " + quote(v)));
        return out.toString();
    }

    public static String format(PPLReader.Plan plan) {
        var out = new StringBuilder("PPL/1 plan ").append(plan.name())
                .append(" contract ").append(quote(plan.contract())).append(" {\n");
        for (var unit : plan.units()) {
            out.append("  unit ").append(unit.name()).append(" {\n");
            for (var step : unit.steps()) {
                out.append("    ").append(step.role()).append(' ').append(step.id())
                        .append(' ').append(quote(step.text()));
                step.fields().keySet().stream().sorted(Comparator.comparingInt(ORDER::indexOf))
                        .forEach(k -> out.append("\n      ").append(k).append(' ')
                                .append(field(step.fields().get(k), false)));
                out.append(";\n");
            }
            out.append("  }\n");
        }
        for (var route : plan.shortcuts()) {
            out.append("  shortcut ").append(route.from()).append(" to ").append(route.to()).append(";\n");
        }
        return out.append("}\n").toString();
    }

    public static String json(PPLReader.Plan plan) {
        var steps = new StringJoiner(",", "[", "]");
        for (var unit : plan.units()) {
            for (var step : unit.steps()) {
                var item = new StringJoiner(",", "{", "}");
                item.add("\"id\":" + quote(step.id())).add("\"role\":" + quote(step.role()))
                        .add("\"unit\":" + quote(unit.name())).add("\"text\":" + quote(step.text()))
                        .add("\"line\":" + step.line()).add("\"column\":" + step.column());
                step.fields().forEach((k, v) -> item.add(quote(k) + ":" + field(v, true)));
                steps.add(item.toString());
            }
        }
        var routes = new StringJoiner(",", "[", "]");
        for (var route : plan.shortcuts()) routes.add(array(List.of(route.from(), route.to()), true));
        return "{\"version\":\"PPL/1\",\"plan\":" + quote(plan.name())
                + ",\"contract\":" + quote(plan.contract())
                + ",\"units\":" + array(plan.units().stream().map(PPLReader.Unit::name).toList(), true)
                + ",\"steps\":" + steps + ",\"shortcuts\":" + routes + "}";
    }

    static String index(Map<String, List<String>> sites) {
        var out = new StringJoiner(",", "{", "}");
        sites.forEach((id, links) -> out.add(quote(id) + ":" + array(links, true)));
        return out.toString();
    }
}
