"""Typed proof imports with independent case evidence and ordinary exposition."""
from copy import deepcopy
import unittest

from core import Graph, Problem, semantics
import practice
import progression
import proof_links
import sources


def event(name, role, text, needs=(), refs=(), **fields):
    return dict(id=name, role=role, text=text, needs=list(needs), sources=list(refs),
                line=1, column=0, **fields)


def chapter(steps, imports, contract, records, results):
    return dict(requirements=contract, graph=Graph(steps, set(imports), set(), []),
                by={s["id"]: s for s in steps}, active={s["id"] for s in steps},
                index=(records, {}, results))


class ProofImportTests(unittest.TestCase):
    def setUp(self):
        self.book = dict(chapters=["Bounds", "Decision"], supplies={"Decision.limit": "Bounds.bound"})
        self.contract = dict(chapters={"Bounds": dict(imports={}),
                                       "Decision": dict(imports={"limit": "Bounds.bound"})},
                             skills={"arithmetic": "Arithmetic"})
        self.interface = dict(parameters=["x"], hypotheses=["atMost"])
        self.state = event("state", "state", "Then 2x ≤ 6.", ["atMost"], result="upper")
        self.proof = event("bound", "prove", "Multiply by 2.", ["state"], result="upper")
        result = dict(statement=self.state["text"], proof=self.proof["text"], requires=[])
        steps = [event("atMost", "assume", "x ≤ 3.", scope="general"), self.state, self.proof]
        owner = chapter(steps, [], dict(proof_exports={"bound": self.interface}),
                        {"math:bounds.upper": result}, {"upper": ("math:bounds.upper", [])})
        self.use = dict(substitution={"x": "Mass per container in kg."}, warrant="eto:decision.W1",
                        hypotheses={"atMost": dict(step="mass", reason="Each container weighs at most 3 kg.")})
        self.link = dict(provider="Bounds.bound", result="upper", uses={"load": self.use},
                         sha256=proof_links.version("Bounds.bound", self.proof, self.state,
                                                   result, self.interface, {}, owner["by"]))
        self.consumer = dict(proof_imports={"limit": self.link}, obligations={"load": dict(premises=["mass"])},
                             questions={"question": "answer"},
                             outcomes=[dict(worked="load", transfer="test", criteria=["weight"],
                                            ability="Check a pair.")])
        self.application = event("load", "apply", "The combined load is at most 6 kg.",
                                 ["limit", "mass"], ["eto:decision.W1"], result="limit",
                                 scope="pair", status="conditional", premises={"mass": "stipulated: 3 kg"})
        self.practice = dict(proof="limit", result="limit", inputs={"mass": "Substitute the label."},
                             calculation="Two times three.", decision="Allow six.", check="Weigh each.",
                             limit="Only labelled containers.")
        steps = [event("question", "question", "Can two exceed 6 kg?"),
                 event("mass", "assume", "Each mass is bounded by 3 kg.", scope="one batch"),
                 self.application,
                 event("answer", "answer", "No.", ["question", "load"], question="question", finding="load"),
                 event("test", "transfer", "New batch", ["load"], task="Change the maximum.",
                       status="designed", worked="load", rubric={"weight": "Compute total."})]
        receiver = chapter(steps, ["limit"], self.consumer, {"eto:decision.W1": []}, {})
        self.chapters = dict(Bounds=owner, Decision=receiver)

    def resolve(self):
        owner = self.chapters["Bounds"]
        proof_links.local(owner["requirements"], owner["graph"], {"upper": "bound"}, {"upper": "state"})
        chapter = self.chapters["Decision"]
        graph = chapter["graph"]
        symbols = semantics(self.consumer, graph)
        sources.resolve(graph, symbols, chapter["index"])
        practice._application(self.application, self.practice, chapter["by"], self.consumer["proof_imports"])
        return progression.dependencies(self.book, self.contract, self.chapters)

    def reject(self, code):
        with self.assertRaises(Problem) as failure:
            self.resolve()
        self.assertEqual(failure.exception.issue["code"], "PPL_" + code)

    def test_apply_earlier_proof_without_local_copy(self):
        self.assertEqual(self.resolve(), ({}, self.book["supplies"]))
        self.application["status"] = "supported"
        self.reject("CONDITIONAL")

    def test_wrong_kind_same_name_and_redirected_supply(self):
        for role in ["background", "define"]:
            with self.subTest(role=role):
                self.proof["role"] = role
                self.chapters["Bounds"]["requirements"]["proof_exports"].clear()
                self.reject("PROOF_IMPORT")
        self.contract["chapters"]["Decision"]["imports"]["limit"] = "arithmetic"
        self.book["supplies"].clear()
        self.reject("PROOF_IMPORT")

    def test_redirected_proof_with_same_result_id(self):
        owner = self.chapters["Bounds"]
        self.proof["id"] = "different"
        owner["by"]["different"] = owner["by"].pop("bound")
        owner["active"].add("different")
        owner["active"].remove("bound")
        owner["requirements"]["proof_exports"] = {"different": self.interface}
        self.contract["chapters"]["Decision"]["imports"]["limit"] = "Bounds.different"
        self.book["supplies"]["Decision.limit"] = "Bounds.different"
        self.reject("PROOF_IMPORT")

    def test_expired_and_optional_proof(self):
        owner = self.chapters["Bounds"]
        owner["active"].remove("bound")
        self.reject("IMPORT")
        owner["active"].add("bound")
        owner["graph"].optional.add("bound")
        self.reject("IMPORT")

    def test_missing_or_extra_binding(self):
        for field in ["substitution", "hypotheses"]:
            original = deepcopy(self.use[field])
            self.use[field] = {}
            self.reject("HYPOTHESES")
            self.use[field] = original
        self.use["hypotheses"]["atMost"]["step"] = "question"
        self.reject("HYPOTHESES")

    def test_unrelated_warrant(self):
        self.use["warrant"] = "eto:decision.W2"
        self.reject("PROOF_USE")

    def test_dropped_assumption_from_export(self):
        self.interface["hypotheses"].clear()
        self.reject("HYPOTHESES")

    def test_changed_statement_proof_or_index(self):
        for item in [self.state, self.proof, self.chapters["Bounds"]["by"]["atMost"]]:
            original = item["text"]
            item["text"] += " Revised."
            self.reject("PROOF_VERSION")
            item["text"] = original
        self.chapters["Bounds"]["index"][0]["math:bounds.upper"]["proof"] += " Revised."
        self.reject("PROOF_VERSION")

    def test_specialisation_must_list_the_import_in_the_proof_inventory(self):
        receiver = self.chapters["Decision"]
        step = event("local", "prove", "Use the bound on both containers.", ["claim", "limit", "mass"],
                     ["eto:decision.W1", "math:decision.local"], result="local")
        state = event("claim", "state", "A pair weighs at most 6 kg.", ["mass"],
                      ["math:decision.local"], result="local")
        receiver["graph"].steps[2:2] = [state, step]
        receiver["by"].update(claim=state, local=step)
        receiver["by"]["mass"]["scope"] = "general"
        receiver["index"][0]["math:decision.local"] = {}
        receiver["index"][2]["local"] = ("math:decision.local", [])
        self.link["uses"]["local"] = deepcopy(self.use)
        self.reject("MATH")
        receiver["index"][2]["local"][1].append("limit")
        self.resolve()
        receiver["by"]["mass"]["scope"] = "one batch"
        self.reject("SCOPE")

    def review_application(self, standing="conditional"):
        self.consumer["plan"] = "decision"
        self.use["review"] = dict(kind="application", scope="pair", consumer="decision.load",
                                  result="limit", domains={"x": "Nonnegative masses in kg."},
                                  standing={"atMost": standing},
                                  challenge="A change of container invalidates the mass limit.")
        self.use["review"]["sha256"] = proof_links.use_version(
            self.link, self.application, self.use, self.chapters["Decision"]["by"])

    def test_placeholder_rejected_even_after_refresh(self):
        self.use["substitution"]["x"] = "UNRESOLVED"
        self.review_application()
        self.reject("PROOF_USE")

    def test_expired_reason_even_after_review_digest_refresh(self):
        self.use["hypotheses"]["atMost"]["reason"] = "The scale calibration has expired."
        self.review_application()
        self.reject("HYPOTHESES")

    def test_cited_claim_cannot_replace_the_warrant(self):
        self.application["sources"].append("eto:decision.C1")
        self.chapters["Decision"]["index"][0]["eto:decision.C1"] = []
        self.use["warrant"] = "eto:decision.C1"
        self.review_application()
        self.reject("PROOF_USE")

    def test_changed_variable_or_evidence_text_requires_reassessment(self):
        self.review_application()
        self.resolve()
        self.use["substitution"]["x"] = "Volume in litres."
        self.reject("PROOF_REVIEW")
        self.use["substitution"]["x"] = "Mass per container in kg."
        self.chapters["Decision"]["by"]["mass"]["text"] = "A different container weighs 3 kg."
        self.reject("PROOF_REVIEW")

    def test_wrong_direction_or_scope(self):
        for key, value in (("consumer", "Bounds.bound"), ("kind", "specialisation"),
                           ("scope", "general"), ("domains", {}), ("result", "upper")):
            with self.subTest(key=key):
                self.review_application()
                self.use["review"][key] = value
                self.reject("PROOF_SCOPE")

    def test_cannot_promote_a_stipulation_by_changing_its_prefix(self):
        self.application.update(status="supported", premises={"mass": "measured: 3 kg"})
        self.review_application("current")
        self.reject("BASIS")

    def test_supported_case_requires_current_evidence(self):
        self.chapters["Decision"]["by"]["mass"]["role"] = "evidence"
        self.application.update(status="supported", premises={"mass": "measured: trace 123, 3 kg"})
        self.reject("PROOF_STANDING")
        for state in ("expired", "open", "withdrawn"):
            self.review_application(state)
            self.reject("PROOF_STANDING")
        self.review_application("current")
        self.resolve()
        self.application["premises"]["mass"] = "measured: calibration expired yesterday"
        self.reject("BASIS")
