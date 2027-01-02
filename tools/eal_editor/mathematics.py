"""Conservative plain-text protection and explicit dimensional checks.

check_prose requires the same sequence of recognised quantity and formula
tokens. Unmarked natural language still needs review. The separate
verify_equivalence API checks declared real-valued engineering expressions.
It never runs or evaluates manuscript code.
"""
from dataclasses import dataclass
from fractions import Fraction
import operator
import re

import z3


# Powers of kg, m, s, A and K in coherent SI units. Gram is scaled below.
_DIM = {
    "1": (0, 0, 0, 0, 0), "g": (1, 0, 0, 0, 0), "m": (0, 1, 0, 0, 0),
    "s": (0, 0, 1, 0, 0), "A": (0, 0, 0, 1, 0), "K": (0, 0, 0, 0, 1),
    "Hz": (0, 0, -1, 0, 0), "N": (1, 1, -2, 0, 0), "Pa": (1, -1, -2, 0, 0),
    "J": (1, 2, -2, 0, 0), "W": (1, 2, -3, 0, 0), "C": (0, 0, 1, 1, 0),
    "V": (1, 2, -3, -1, 0), "Ω": (1, 2, -3, -2, 0), "S": (-1, -2, 3, 2, 0),
    "F": (-1, -2, 4, 2, 0), "H": (1, 2, -2, -2, 0), "T": (1, 0, -2, -1, 0),
    "Wb": (1, 2, -2, -1, 0),
}
_DIM.update({alias: _DIM["Ω"] for alias in ("Ω", "ohm", "Ohm")})
_PREFIX = {"p": -12, "n": -9, "µ": -6, "μ": -6, "u": -6, "m": -3, "c": -2,
           "d": -1, "": 0, "da": 1, "h": 2, "k": 3, "M": 6, "G": 9, "T": 12}
_UNITS = {prefix + unit: (Fraction(10) ** (power - (3 if unit == "g" else 0)), dim)
          for unit, dim in _DIM.items() for prefix, power in _PREFIX.items()
          if unit != "1" or not prefix}
_NUMBER = r"(?:[0-9]+(?:\.[0-9]+)?|\.[0-9]+)(?:[Ee][+−-]?[0-9]+)?"
_PROSE = re.compile(_NUMBER + r"|°[CF]|\w+|<=|>=|!=|\S")
_OPERATORS = set("=<>≤≥≠≈±∝∈∉∧∨∀∃×⋅·+−*/÷^") | {"<=", ">=", "!="}
_SCRIPTS = re.compile(r"[⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻₀-₉]")
_NUMBER_TOKEN = re.compile(_NUMBER).fullmatch


def _protected(text):
    """Keep operands as well as operators, including prefixes at a scalar."""
    spans = list(_PROSE.finditer(text))
    tokens = [span[0] for span in spans]
    keep = set()
    symbols = {i for i, token in enumerate(tokens)
               if re.fullmatch(r"(?:[A-ZΑ-Ωα-ω]\w*|[a-z]_\w+)", token)
               and (len(token) == 1 or token.isupper() or "_" in token or _SCRIPTS.search(token))}
    for i, token in enumerate(tokens):
        left = tokens[i-1] if i else ""
        right = tokens[i+1] if i+1 < len(tokens) else ""
        if _NUMBER_TOKEN(token):
            keep.add(i)
            if right in _UNITS or right in ("°C", "°F", "%"):
                keep.add(i + 1)
        if _SCRIPTS.search(token):
            keep.add(i)
        if token in _OPERATORS or (token == "-" and
                (_NUMBER_TOKEN(right) or len(left) == len(right) == 1 or i-1 in symbols or i+1 in symbols)):
            keep.add(i)
            if right:
                keep.add(i + 1)
            if left and not (token in ("+", "−", "-", "±") and _NUMBER_TOKEN(right)
                             and len(left) > 1 and left.isalpha() and left.islower()):
                keep.add(i - 1)
    # Grouping matters. Preserve both delimiters and interior operands if a
    # bracketed expression touches a protected mathematical operator.
    stack = []
    count = 0
    for i, token in enumerate(tokens):
        if token in ("(", "["):
            _require(len(stack) < 64, "Review deeply nested maths separately")
            stack.append((i, count))
        elif token in (")", "]") and stack:
            start, previous = stack.pop()
            if start in keep or i in keep or previous != count:
                keep.update(range(start, i+1))
                if start and tokens[start-1].isalpha() and spans[start-1].end() == spans[start].start():
                    keep.add(start-1)
        elif token in _OPERATORS:
            count += 1
    # Preserve adjacent factors in I² R and grouped symbolic comparisons.
    for positions in (range(len(tokens)), reversed(range(len(tokens)))):
        for i in positions:
            if i in symbols and (i-1 in keep or i+1 in keep):
                keep.add(i)
    return [tokens[i] for i in sorted(keep)]


def check_prose(before: str, after: str) -> None:
    """Reject changes to recognised plain quantities, signs and formulae."""
    if not isinstance(before, str) or not isinstance(after, str):
        raise ValueError("Expected two passages")
    if _protected(before) != _protected(after):
        raise ValueError("Changed maths or a quantity in plain text")


@dataclass(frozen=True)
class _Term:
    value: object
    dimension: tuple
    degree: int


_TOKEN = re.compile(_NUMBER + r"|[A-Za-zµμΩΩ][A-Za-zµμΩΩ_0-9]*|<=|>=|!=|\S")
_REL = {"=": operator.eq, "!=": operator.ne, "≤": operator.le, "≥": operator.ge,
        ">=": operator.ge, "<=": operator.le, ">": operator.gt, "<": operator.lt}
_SUPERSCRIPTS = str.maketrans({"²": "^2", "³": "^3", "⁴": "^4", "−": "-", "×": "*",
                              "·": "*", "⋅": "*", "÷": "/", "≠": "!="})


def _require(ok, why):
    if not ok:
        raise ValueError(why)


def _same(a, b):
    _require(a.dimension == b.dimension, "Incompatible physical dimensions")


def _scalar(number, unit):
    factor, dimension = _UNITS[unit]
    return _Term(z3.RealVal(str(number * factor)), dimension, 1)


class _Expression:
    """Recursive descent for quantities, sums, products and bounded powers."""

    def __init__(self, text, variables):
        _require(isinstance(text, str) and 0 < len(text) <= 1024, "Invalid expression size")
        tokens = _TOKEN.findall(text.translate(_SUPERSCRIPTS))
        _require(0 < len(tokens) <= 96, "Invalid expression length")
        self.tokens = iter(tokens)
        self.next = next(self.tokens)
        self.variables = variables
        self.guards = []
        a = self.sum()
        self.relation = self.next in _REL
        if self.relation:
            op = self.take()
            b = self.sum()
            _same(a, b)
            self.value = _REL[op](a.value, b.value)
        else:
            self.value = a.value
        _require(self.next == "", "Unexpected token in expression " + self.next)
        self.dimension = a.dimension
        self.domain = z3.And(*self.guards)

    def take(self):
        current = self.next
        self.next = next(self.tokens, "")
        return current

    def sum(self):
        a = self.product()
        while self.next in ("+", "-"):
            sign = 1 if self.take() == "+" else -1
            b = self.product()
            _same(a, b)
            a = _Term(a.value + sign * b.value, a.dimension, max(a.degree, b.degree))
        return a

    def product(self):
        a = self.power()
        while self.next in ("*", "/") or self.next in self.variables:
            # Accept I²R as well as I^2 * R. A contiguous word such as IR
            # must be a declared symbol and is never split into factors.
            dividing = self.next not in self.variables and self.take() == "/"
            b = self.power()
            if dividing:
                self.guards.append(b.value != 0)
                value = a.value / b.value
            else:
                value = a.value * b.value
            degree = a.degree + b.degree
            _require(degree <= 16, "Expression degree exceeds the limit")
            dim = tuple(x - y if dividing else x + y for x, y in zip(a.dimension, b.dimension))
            a = _Term(value, dim, degree)
        return a

    def power(self):
        sign = 1
        if self.next in ("+", "-"):
            sign = -1 if self.take() == "-" else 1
        token = self.take()
        if token == "(":
            a = self.sum()
            _require(self.take() == ")", "Unbalanced expression")
        elif _NUMBER_TOKEN(token):
            _require(len(token) <= 48 and abs(int(token.lower().partition("e")[2] or "0")) <= 48,
                     "Number outside the supported range")
            _require(self.next not in self.variables or self.next not in _UNITS,
                     "Ambiguous symbol after number. Use explicit multiplication or rename the variable")
            unit = self.take() if self.next in _UNITS and self.next != "1" else "1"
            _require(unit == "1" or self.next != "^", "Use parentheses to raise an entire quantity to a power")
            a = _scalar(Fraction(token), unit)
        else:
            _require(token in self.variables, "Undeclared symbol or unsupported token " + token)
            a = self.variables[token]
        if self.next == "^":
            self.take()
            power = self.take()
            _require(power in ("1", "2", "3", "4"), "Only integer powers 1 to 4 are supported")
            n = int(power)
            _require(a.degree * n <= 16, "Expression degree exceeds the limit")
            a = _Term(a.value ** n, tuple(n * d for d in a.dimension), a.degree * n)
        return _Term(sign * a.value, a.dimension, a.degree)


def verify_equivalence(left: str, right: str, units: dict[str, str]) -> bool:
    """Verify equivalent real expressions or single relations in declared SI units.

    Example call
    verify_equivalence("P=I²R", "R*I*I=P", {"I":"A","P":"W","R":"Ω"}).
    Variables range over all reals. A literal may have a unit, e.g. 6 kΩ.
    Use 1 for the dimensionless unit. Use explicit products except I²R style
    juxtaposition. Expressions must have equal dimensions and identical
    domains. Unsupported, undecided or inequivalent pairs raise ValueError.
    """
    _require(isinstance(units, dict) and len(units) <= 32, "Invalid symbol table")
    variables = {}
    for name, unit in units.items():
        _require(isinstance(name, str) and re.fullmatch(r"[A-Za-z][A-Za-z_0-9]{0,31}", name)
                 and isinstance(unit, str) and unit in _UNITS, "Invalid symbol or SI unit")
        factor, dim = _UNITS[unit]
        variables[name] = _Term(z3.Real(name) * z3.RealVal(str(factor)), dim, 1)
    a, b = _Expression(left, variables), _Expression(right, variables)
    _require(a.relation == b.relation, "Compare two expressions or two relations")
    solver = z3.Solver()
    solver.set(timeout=1500, rlimit=1000000)
    _require(solver.check(a.domain) == z3.sat, "Empty or undecided expression domain")
    _require(solver.check(z3.Xor(a.domain, b.domain)) == z3.unsat,
             "Expression domains differ or could not be verified")
    _same(a, b)
    result = solver.check(a.domain, a.value != b.value)
    _require(result != z3.unknown, "Solver could not decide equivalence")
    _require(result == z3.unsat, "Engineering expressions differ")
    return True
