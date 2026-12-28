import java.util.HashMap;
import java.util.HashSet;
import java.util.Map;
import java.util.Set;

/** Least modular evidence function for J0 with empty constant specification. */
public final class J0Model {
    public sealed interface Term permits Name, Apply, Sum {}
    public record Name(String name) implements Term {
        @Override public String toString() { return name; }
    }
    public record Apply(Term left, Term right) implements Term {
        @Override public String toString() { return "(" + left + " * " + right + ")"; }
    }
    public record Sum(Term left, Term right) implements Term {
        @Override public String toString() { return "(" + left + " + " + right + ")"; }
    }

    public sealed interface Formula permits Atom, Not, Implies, Justified {}
    public record Atom(String name) implements Formula {
        @Override public String toString() { return name; }
    }
    public record Not(Formula body) implements Formula {
        @Override public String toString() { return "!" + body; }
    }
    public record Implies(Formula left, Formula right) implements Formula {
        @Override public String toString() { return "(" + left + " -> " + right + ")"; }
    }
    public record Justified(Term term, Formula body) implements Formula {
        @Override public String toString() { return term + ":" + body; }
    }

    private final Map<Term, Set<Formula>> cache = new HashMap<>();
    private final Set<String> trueAtoms;

    /** The caller supplies the entire set of atoms valued true in this case. */
    public J0Model(Map<String, Set<Formula>> base, Set<String> trueAtoms) {
        base.forEach((name, formulas) -> cache.put(new Name(name), Set.copyOf(formulas)));
        this.trueAtoms = Set.copyOf(trueAtoms);
    }

    public Set<Formula> evidence(Term term) {
        var known = cache.get(term);
        if (known != null) return known;
        if (term instanceof Name) return Set.of();
        var result = new HashSet<Formula>();
        if (term instanceof Sum sum) {
            result.addAll(evidence(sum.left()));
            result.addAll(evidence(sum.right()));
        } else {
            var application = (Apply) term;
            var arguments = evidence(application.right());
            for (var formula : evidence(application.left())) {
                if (formula instanceof Implies rule && arguments.contains(rule.left())) {
                    result.add(rule.right());
                }
            }
        }
        var frozen = Set.copyOf(result);
        cache.put(term, frozen);
        return frozen;
    }

    public boolean holds(Formula formula) {
        if (formula instanceof Atom atom) return trueAtoms.contains(atom.name());
        if (formula instanceof Not not) return !holds(not.body());
        if (formula instanceof Implies rule) return !holds(rule.left()) || holds(rule.right());
        var assertion = (Justified) formula;
        return evidence(assertion.term()).contains(assertion.body());
    }
}
