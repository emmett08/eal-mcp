import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

/** Model checks independent of EJL parsing, reference binding and the bench case. */
public final class J0ModelTest {
    private static final J0Model.Atom P = new J0Model.Atom("P");
    private static final J0Model.Atom Q = new J0Model.Atom("Q");
    private static final J0Model.Name S = new J0Model.Name("s");
    private static final J0Model.Name T = new J0Model.Name("t");

    private static void check(boolean condition, String reason) {
        if (!condition) throw new AssertionError(reason);
    }

    public static void main(String[] args) {
        checkTruthAndEvidence();
        checkNestedApplication();
        checkAllPairs();
        System.out.println("J0 model checks passed.");
    }

    private static void checkTruthAndEvidence() {
        var reason = new J0Model.Justified(T, P);
        var objection = new J0Model.Not(reason);
        var model = new J0Model(Map.of("t", Set.of(P), "s", Set.of(objection)), Set.of());
        check(model.holds(reason) && !model.holds(P), "a false proposition can have a reason");
        check(!model.holds(new J0Model.Implies(reason, P)), "factivity imposed");
        check(!model.holds(objection) && model.holds(new J0Model.Justified(S, objection)),
                "evidence against a reason must not revoke it");
        check(!model.holds(new J0Model.Justified(T, reason)), "implicit introspection");
        var tautology = new J0Model.Implies(P, P);
        check(model.holds(tautology) && !model.holds(new J0Model.Justified(T, tautology)),
                "a tautology was automatically justified");
        check(model.holds(new J0Model.Not(new J0Model.Justified(T, Q)))
                && !model.holds(new J0Model.Justified(T, new J0Model.Not(Q))),
                "absence of evidence confused with evidence for negation");

        var sameTruth = new J0Model(Map.of("t", Set.of(P)), Set.of("P", "Q"));
        check(sameTruth.holds(P) && sameTruth.holds(Q), "atom valuation");
        check(!sameTruth.holds(new J0Model.Justified(T, Q)), "equal truth substituted for identity");
        check(!sameTruth.holds(new J0Model.Justified(T, new J0Model.Not(new J0Model.Not(P)))),
                "equivalence substituted for identity");
    }

    private static void checkNestedApplication() {
        var rule = new J0Model.Implies(P, new J0Model.Implies(Q, new J0Model.Not(P)));
        var model = new J0Model(Map.of("s", Set.of(rule), "t", Set.of(P, Q)), Set.of("P"));
        var once = new J0Model.Apply(S, T);
        check(model.evidence(once).equals(Set.of(rule.right())), "application must take one step");
        check(model.holds(new J0Model.Justified(new J0Model.Apply(once, T), new J0Model.Not(P))),
                "missing second application");
    }

    // Independent truth table for the two possible rules. Bits 0..3 denote P, Q, P→Q, Q→P.
    private static Set<J0Model.Formula> subset(int mask) {
        List<J0Model.Formula> universe = List.of(P, Q, new J0Model.Implies(P, Q), new J0Model.Implies(Q, P));
        var result = new HashSet<J0Model.Formula>();
        for (int i = 0; i < universe.size(); i++) {
            if ((mask & (1 << i)) != 0) result.add(universe.get(i));
        }
        return result;
    }

    private static void checkAllPairs() {
        for (int left = 0; left < 16; left++) {
            for (int right = 0; right < 16; right++) {
                var model = new J0Model(Map.of("s", subset(left), "t", subset(right)), Set.of());
                String pair = left + ", " + right;
                check(model.evidence(new J0Model.Sum(S, T)).equals(subset(left | right)), "sum " + pair);
                int expected = 0;
                if ((left & 4) != 0 && (right & 1) != 0) expected |= 2;
                if ((left & 8) != 0 && (right & 2) != 0) expected |= 1;
                check(model.evidence(new J0Model.Apply(S, T)).equals(subset(expected)), "apply " + pair);
            }
        }
    }
}
