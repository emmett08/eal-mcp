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
// TOPIC cannot occur in prose. Only an unqualified colon at a word
// boundary (e.g. "two uses: ...") can take the prose alternative.
proposition : atom ((SPACE | OTHER_SPACE)? atom)* ;
atom : WORD | MENTION | ASCII_LABEL | FILE_NAME | ANCHOR_TAG | LPAREN | PUNCT
     | ALLOY | ABA | ASPIC | DELP | ADF | CP | MCMAS | MUTATION
     | DEF | USES | DJL | EJL | KNOWLEDGE | OTHER_CASE
     | MATH | APPLIES | ASSUMPTION_TAG | REQUIRES
     | PROBLEM | QUESTION | STAGE | ANSWERS | BUILDS | RAISES
     | BIAS | FAILURE | INTERACTION | MITIGATION | RESIDUAL
     | FALLACY | RISK | MITIGATES | REMAINS | INTERACTS | ASSESSMENT ;

// Preserve order and kind. The consumer checks ownership against the
// enclosing label, repeated references and resolution across outlines.
annotation : SPACE LPAREN reference (COMMA reference)* CLOSE ;
reference
    : EAL    TOPIC DOT NAME    # ealReference
    | Z3     TOPIC DOT NAME    # z3Reference
    | FINITE TOPIC DOT NAME    # finiteReference
    | LEAN   NAME (DOT NAME)+  # leanReference
    | ALLOY  TOPIC DOT NAME    # alloyReference
    | ABA    TOPIC DOT NAME    # abaReference
    | ASPIC  TOPIC DOT NAME    # aspicReference
    | DELP   TOPIC DOT NAME    # delpReference
    | ADF    TOPIC DOT NAME    # adfReference
    | CP     TOPIC DOT NAME    # cpReference
    | MCMAS  TOPIC DOT NAME    # mcmasReference
    | MUTATION TOPIC DOT NAME  # mutationReference
    | DEF    TOPIC DOT NAME    # definitionDeclaration
    | USES   TOPIC DOT NAME    # definitionUse
    | DJL    TOPIC DOT NAME    # djlReference
    | EJL    TOPIC DOT NAME    # ejlReference
    | KNOWLEDGE TOPIC DOT NAME # knowledgeReference
    | MATH           TOPIC DOT NAME REVISION # mathDeclaration
    | APPLIES        TOPIC DOT NAME REVISION # mathApplication
    | ASSUMPTION_TAG TOPIC DOT NAME REVISION # assumptionDeclaration
    | REQUIRES       TOPIC DOT NAME REVISION # assumptionDependency
    | PROBLEM  TOPIC DOT NAME  # problemReference
    | QUESTION TOPIC DOT NAME  # questionReference
    | STAGE    TOPIC DOT NAME  # stageReference
    | ANSWERS  TOPIC DOT NAME  # answersReference
    | BUILDS   TOPIC DOT NAME  # buildsReference
    | RAISES   TOPIC DOT NAME  # raisesReference
    | BIAS        (TOPIC DOT NAME | HUMAN_ID)       # biasReference
    | FAILURE     (TOPIC DOT NAME | FAILURE_ID)     # failureReference
    | INTERACTION (TOPIC DOT NAME | INTERACTION_ID) # interactionReference
    | MITIGATION  (TOPIC DOT NAME | MITIGATION_ID)  # mitigationReference
    | RESIDUAL TOPIC DOT NAME  # residualReference
    | FALLACY    FALLACY_ID     # fallacyReference
    | RISK       TOPIC DOT NAME # riskDeclaration
    | MITIGATES  TOPIC DOT NAME # mitigatesReference
    | REMAINS    TOPIC DOT NAME # remainsReference
    | INTERACTS  TOPIC DOT NAME # interactsReference
    | ASSESSMENT TOPIC DOT NAME # assessmentReference
    ;
