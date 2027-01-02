"""Regression tests for the prose guard and explicit SI contracts."""
import unittest

from eal_editor import mathematics as maths


class Prose(unittest.TestCase):
    def test_new_wording_same_symbolic_structure(self):
        for term in ("6 kΩ", "P ≤ L", "I²R", "P = I²R", "−1.25 mA", "1e-6 F", "3.5 Ω",
                     "R = (U − U₀)/I", r"$3.5,3.5,\ldots$"):
            with self.subTest(term=term):
                maths.check_prose("The chapter requires " + term + ".",
                                  "The contract requires " + term + " during operation.")

    def test_reject_changed_math_or_quantity(self):
        for a, b in (("6 kΩ", "6 mΩ"), ("P ≤ L", "L ≤ P"), ("−6 mA", "6 mA"),
                     ("6 kΩ", "6 mΩ"), ("6 kohm", "6 mohm"),
                     ("+2.0 A", "−2.0 A"), ("6 kΩ", "6"), ("6 kΩ", "6 kΩ"),
                     ("P = I²R", "P = IR²"), ("P = I²R", "P = IR"),
                     ("I²R", "IR"), ("P = I² R", "P = I² V"), ("f(R) ≥ L", "g(R) ≥ L"), ("R = (U − U₀)/I", "R = (U − U₁)/I"),
                     ("v = d/t", "v = d*t"), ("R_1-R_2", "R_2-R_1"), ("R₁ < R₂", "R₂ < R₁"),
                     ("6 Ω/K", "6 Ω/s"), ("mass ≤ maximum", "minimum ≤ maximum"),
                     ("6 MΩ", "6 mΩ"), ("−3.0e-4 V", "−3.0e-5 V")):
            with self.subTest(a=a, b=b), self.assertRaisesRegex(ValueError, "maths"):
                maths.check_prose(f"The chapter requires {a}.", f"The contract requires {b}.")

    def test_reviewed_candidate_cannot_silently_change_plain_math(self):
        from eal_editor import repair
        for old, new in (("6 kΩ", "6 mΩ"), ("P ≤ L", "L ≤ P")):
            original = f"Chapter 1 requires {old}."
            req = repair.request("Q7", original, original, "RE062", "requirement")
            proposal = dict(mode="replace", proposer="writer", request_sha256=repair.digest(req),
                            status=req["status"], note_key="", diagnosis="",
                            reason="Identify the authority for this requirement.",
                            correction=f"Under clause 1, the contract requires {new}.")
            with self.subTest(old=old), self.assertRaisesRegex(ValueError, "maths"):
                repair.validate(req, proposal)

    def test_plain_prose_changes_do_not_require_formalisation(self):
        maths.check_prose("The engineer made a test-only decision.",
                          "A second test would establish the missing premise.")


class EngineeringContracts(unittest.TestCase):
    electrical = {"R": "Ω", "I": "A", "P": "W", "L": "W", "U": "V"}

    def test_dimensioned_variable_named_like_its_unit(self):
        with self.assertRaisesRegex(ValueError, "Ambiguous"):
            maths.verify_equivalence("2 V", "2000 mV", {"V": "V"})
        self.assertTrue(maths.verify_equivalence("2*V", "V + V", {"V": "V"}))

    def test_equivalent_independently_formulated_claims(self):
        for a, b in (("P=I²R", "P = R * I * I"), ("P ≤ L", "L >= P"),
                     ("P = U*I", "P - U*I = 0 W"), ("6 kΩ", "6000 Ω"),
                     ("1 mA", "1000 µA"), ("1 W", "1 A * 1 V"), ("1 J", "1 W * 1 s"),
                     ("R < 6 Ω", "6000 mΩ > R"), ("U/I", "(2*U)/(2*I)"),
                     ("-2000 mV", "−2 V"), ("1e-6 F", "1 μF")):
            with self.subTest(a=a, b=b):
                self.assertTrue(maths.verify_equivalence(a, b, self.electrical))

    def test_non_equivalence(self):
        for a, b in (("P ≤ L", "L ≤ P"), ("P ≤ L", "P < L"), ("6 kΩ", "6 mΩ"),
                     ("P=I²R", "P=2*I²R"), ("6 V", "−6 V")):
            with self.subTest(a=a, b=b), self.assertRaisesRegex(ValueError, "differ"):
                maths.verify_equivalence(a, b, self.electrical)

    def test_dimensional_mismatch(self):
        for a, b in (("P", "I*R"), ("P=I²R", "P=I*R"), ("I + U", "I + U"),
                     ("1 V", "1 A"), ("1 V = 1 V", "1 A = 1 A")):
            with self.subTest(a=a, b=b), self.assertRaisesRegex(ValueError, "dimension"):
                maths.verify_equivalence(a, b, self.electrical)

    def test_preserve_definedness(self):
        with self.assertRaisesRegex(ValueError, "domain"):
            maths.verify_equivalence("P = I²R", "R = P / I²", self.electrical)
        with self.assertRaisesRegex(ValueError, "domain"):
            maths.verify_equivalence("1/0", "1/0", {})

    def test_unsupported_or_excessive_input(self):
        for bad in ("", "I.__class__", "log(I)", "P<I<L", "1e99999 A", "P^999",
                    "V_in + I", "1 unknown", "P +", "I == U", "I^2^2", "P(",
                    "(" * 100 + "P" + ")" * 100, "1" * 10000, "2 3"):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                maths.verify_equivalence(bad, bad, self.electrical)
        with self.assertRaises(ValueError):
            maths.verify_equivalence("R", "R", {"R": "invalid"})


if __name__ == "__main__":
    unittest.main()
