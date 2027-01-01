// FitM Extended Toulmin Outlines, UTF-8. No target-specific actions.
// Keep all input on the default channel, including indentation and newlines.
lexer grammar ETOLexer;

fragment POSITIVE : [₁-₉] [₀-₉]* ;
fragment ROLE : 'UC' | 'UM' | [ACDWGBQR] ;

LEVEL       : '    ' ;
ROOT        : 'C₁'          -> mode(SEPARATOR) ;
CLAIM       : 'C'  POSITIVE -> mode(SEPARATOR) ;
DEFINITION  : 'D'  POSITIVE -> mode(SEPARATOR) ;
ASSUMPTION  : 'A'  POSITIVE -> mode(SEPARATOR) ;
GROUND      : 'G'  POSITIVE -> mode(SEPARATOR) ;
WARRANT     : 'W'  POSITIVE -> mode(SEPARATOR) ;
BACKING     : 'B'  POSITIVE -> mode(SEPARATOR) ;
QUALIFIER   : 'Q'  POSITIVE -> mode(SEPARATOR) ;
REBUTTAL    : 'R'  POSITIVE -> mode(SEPARATOR) ;
UNDERMINER  : 'UM' POSITIVE -> mode(SEPARATOR) ;
UNDERCUTTER : 'UC' POSITIVE -> mode(SEPARATOR) ;

mode SEPARATOR;
GAP : ' ' -> mode(PROSE) ;

mode PROSE;
EOL : '\r'? '\n' -> mode(DEFAULT_MODE) ;

// A reference marker must follow a word boundary. WORD wins by length for
// "deal:" and "δG₁". MENTION wins ties for "G₁" and "G₁a". Only its initial
// role and subscript digits participate in local name lookup.
fragment LETTER_OR_NUMBER : [\p{L}\p{N}_] ;
MENTION : ROLE [₀-₉] LETTER_OR_NUMBER* ;
// A plain number can also identify a component (R1). Only a consumer
// with a known outline qualifier can interpret this as a citation.
ASCII_LABEL : ROLE [1-9] [0-9]* ;
// A filename citation such as "(meter.eto, A7)" stays in the proposition.
FILE_NAME : ([A-Za-z0-9_-]+ '.')+ 'eto' ;
// The manuscript key stays in prose. Consuming it here would hide a local
// mention or a reserved tag after the colon or a hyphen.
ANCHOR_TAG
    : 'fig:' | 'tab:' | 'th:' | 'fitm:' | 'robust:' | 'example:'
    | 'footnote:' | 'bib:'
    ;
EAL     : 'eal:'    -> mode(PROJECT) ;
Z3      : 'z3:'     -> mode(PROJECT) ;
FINITE  : 'finite:' -> mode(PROJECT) ;
LEAN    : 'lean:'   -> mode(SYMBOL) ;
ALLOY   : 'alloy:'  -> mode(PROJECT) ;
ABA     : 'aba:'    -> mode(PROJECT) ;
ASPIC   : 'aspic:'  -> mode(PROJECT) ;
DELP    : 'delp:'   -> mode(PROJECT) ;
ADF     : 'adf:'    -> mode(PROJECT) ;
CP      : 'cp:'     -> mode(PROJECT) ;
MCMAS    : 'mcmas:'    -> mode(PROJECT) ;
MUTATION : 'mutation:' -> mode(PROJECT) ;
DEF     : 'def:'    -> mode(PROJECT) ;
USES    : 'uses:'   -> mode(PROJECT) ;
DJL     : 'djl:'    -> mode(PROJECT) ;
EJL     : 'ejl:'    -> mode(PROJECT) ;
KNOWLEDGE : 'knowledge:' -> mode(PROJECT) ;

// A stable qualified name and a mandatory positive revision. Only the
// four versioned alternatives in ETOParser accept a REVISION suffix.
MATH       : 'math:'       -> mode(PROJECT) ;
APPLIES    : 'applies:'    -> mode(PROJECT) ;
ASSUMPTION_TAG : 'assumption:' -> mode(PROJECT) ;
REQUIRES   : 'requires:'   -> mode(PROJECT) ;

// Instructional links and risk references share the final machine group.
PROBLEM     : 'problem:'     -> mode(PROJECT) ;
QUESTION    : 'question:'    -> mode(PROJECT) ;
STAGE       : 'stage:'       -> mode(PROJECT) ;
ANSWERS     : 'answers:'     -> mode(PROJECT) ;
BUILDS      : 'builds:'      -> mode(PROJECT) ;
RAISES      : 'raises:'      -> mode(PROJECT) ;
BIAS        : 'bias:'        -> mode(PROJECT) ;
FAILURE     : 'failure:'     -> mode(PROJECT) ;
INTERACTION : 'interaction:' -> mode(PROJECT) ;
MITIGATION  : 'mitigation:'  -> mode(PROJECT) ;
RESIDUAL    : 'residual:'    -> mode(PROJECT) ;

// Distinguish a catalogue test from a named occurrence and its edges.
FALLACY     : 'fallacy:'     -> mode(PROJECT) ;
RISK        : 'risk:'        -> mode(PROJECT) ;
MITIGATES   : 'mitigates:'   -> mode(PROJECT) ;
REMAINS     : 'remains:'     -> mode(PROJECT) ;
INTERACTS   : 'interacts:'   -> mode(PROJECT) ;
ASSESSMENT  : 'assessment:'  -> mode(PROJECT) ;

// Outside a group, "two uses: one ..." and "an alloy: brass" are prose.
// Inside a group, spaces around a reserved colon must not hide a bad reference.
fragment PROGRESSION options { caseInsensitive=true; }
    : 'problem' | 'question' | 'stage' | 'answers' | 'builds' | 'raises'
    | 'bias' | 'failure' | 'interaction' | 'mitigation' | 'residual'
    | 'fallacy' | 'risk' | 'mitigates' | 'remains' | 'interacts' | 'assessment'
    ;
fragment VERSIONED options { caseInsensitive=true; }
    : 'math' | 'applies' | 'assumption' | 'requires'
    ;
fragment BINDING
    : PROGRESSION | [dD][eE][fF] | [uU][sS][eE][sS]
    | [mM][cC][mM][aA][sS] | [mM][uU][tT][aA][tT][iI][oO][nN]
    | [dD][jJ][lL] | [eE][jJ][lL] | [kK][nN][oO][wW][lL][eE][dD][gG][eE]
    ;
fragment METHOD : 'alloy' | 'aba' | 'aspic' | 'delp' | 'adf' | 'cp' ;
OTHER_CASE : (BINDING | VERSIONED) ':' -> mode(PROJECT) ;
INVALID_BINDING
    : [(,] HORIZONTAL* (BINDING | METHOD) (HORIZONTAL+ ':' | ':' (HORIZONTAL | [\r\n] | EOF))
    // Keep "(assumption: finite inputs)" as prose, but reject a spaced pin.
    | [(,] HORIZONTAL* VERSIONED (HORIZONTAL+ ':' HORIZONTAL* | ':' HORIZONTAL+)
      [A-Za-z] [A-Za-z0-9-]* '.' [A-Za-z_]
    ;
WORD    : LETTER_OR_NUMBER+ ;

LPAREN  : '(' ;
fragment HORIZONTAL : [ \u00A0\u1680\u2000-\u200A\u202F\u205F\u3000] ;
// A reference group requires a literal space immediately before '('.
SPACE   : HORIZONTAL* ' ' ;
OTHER_SPACE : HORIZONTAL+ ;
// All remaining printable characters are literal proposition content.
// Exclude controls and line separators, including tabs and lone CR.
PUNCT   : ~[\u0000-\u0020\u007F-\u00A0\u1680\u2000-\u200A\u2028\u2029\u202F\u205F\u3000] ;

mode PROJECT;
// A catalogue code is a single target. Its kind is checked by the parser.
// Keep the dot and leading zeroes of the published identifier intact.
fragment PAIR : [0-9] [0-9] ;
FALLACY_ID     : 'RA' PAIR [0-9] -> mode(SYMBOL) ;
HUMAN_ID       : 'H' PAIR '.' PAIR -> mode(SYMBOL) ;
FAILURE_ID     : ('F' PAIR '.' PAIR | 'X' PAIR) -> mode(SYMBOL) ;
INTERACTION_ID : 'I' PAIR -> mode(SYMBOL) ;
MITIGATION_ID  : 'M' PAIR -> mode(SYMBOL) ;
TOPIC   : [a-z] [a-z0-9-]* -> mode(SYMBOL) ;
// A space or line end after a prose colon preserves the original boundary.
AFTER_SPACE : SPACE -> type(SPACE), mode(PROSE) ;
AFTER_OTHER : OTHER_SPACE -> type(OTHER_SPACE), mode(PROSE) ;
AFTER_EOL   : EOL -> type(EOL), mode(DEFAULT_MODE) ;

mode SYMBOL;
NAME    : [A-Za-z_] [A-Za-z0-9_]* ;
REVISION : '@' [1-9] [0-9]* ;
DOT     : '.' ;
COMMA   : ', ' -> mode(PROSE) ;
CLOSE   : ').' -> mode(PROSE) ;
