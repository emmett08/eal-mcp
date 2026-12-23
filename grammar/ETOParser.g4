// Standalone concrete syntax. The visitor handles comparisons between lines.
parser grammar ETOParser;
options { tokenVocab=ETOLexer; }

// Exactly one unindented C₁. Its first child, if present, is one level down.
// Later children may return any number of levels. Check relative depth,
// declaration uniqueness and local names after recognition.
document
    : root (EOL LEVEL entry (EOL LEVEL+ entry)*)? EOL? EOF
    ;

root : ROOT GAP body ;
entry : label GAP body ;
label
    : ROOT | CLAIM | DEFINITION | ASSUMPTION | GROUND | WARRANT
    | BACKING | QUALIFIER | REBUTTAL | UNDERMINER | UNDERCUTTER
    ;

body : proposition annotation? ;

// Parentheses need not balance in prose, e.g. a half-open interval.
// A reserved machine tag cannot be consumed by a proposition.
proposition : atom ((SPACE | OTHER_SPACE)? atom)* ;
atom : WORD | MENTION | ANCHOR_TAG | LPAREN | PUNCT ;

annotation : SPACE LPAREN reference (COMMA reference)* CLOSE ;
reference
    : EAL    TOPIC DOT NAME    # ealReference
    | Z3     TOPIC DOT NAME    # z3Reference
    | FINITE TOPIC DOT NAME    # finiteReference
    | LEAN   NAME (DOT NAME)+  # leanReference
    ;
