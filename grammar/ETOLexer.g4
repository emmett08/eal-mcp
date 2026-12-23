// FitM Extended Toulmin Outlines, UTF-8. No target-specific actions.
// Keep all input on the default channel, including indentation and newlines.
lexer grammar ETOLexer;

fragment POSITIVE : [₁-₉] [₀-₉]* ;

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
MENTION : ('UC' | 'UM' | [ACDWGBQR]) [₀-₉] LETTER_OR_NUMBER* ;
// The manuscript key stays in prose. Consuming it here would hide a local
// mention or a reserved tag after the colon or a hyphen.
ANCHOR_TAG : 'fig:' | 'tab:' | 'th:' | 'fitm:' | 'robust:' | 'example:' ;
EAL     : 'eal:'    -> mode(PROJECT) ;
Z3      : 'z3:'     -> mode(PROJECT) ;
FINITE  : 'finite:' -> mode(PROJECT) ;
LEAN    : 'lean:'   -> mode(SYMBOL) ;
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
TOPIC   : [a-z] [a-z0-9-]* -> mode(SYMBOL) ;

mode SYMBOL;
NAME    : [A-Za-z_] [A-Za-z0-9_]* ;
DOT     : '.' ;
COMMA   : ', ' -> mode(PROSE) ;
CLOSE   : ').' -> mode(PROSE) ;
