// Pedagogical Progression Language, PPL/1. No target-specific actions.
// Keywords in operand position are ordinary identifiers.
grammar PPL;

document
    : 'PPL/1' 'plan' name 'contract' STRING '{' unitBlock+ shortcut* '}' EOF
    ;
// A second entry point composes version 1 chapters without changing them.
manuscript : 'PPL/1' 'manuscript' name 'contract' STRING '{'
             inquiry? chapter+ supply* profile+ itinerary+ '}' EOF ;
// Files come only from the host contract. The declaration pins the inquiry bytes.
inquiry    : 'inquiry' STRING ';' ;
chapter    : 'chapter' name ';' ;
supply     : 'supply' name '.' name 'from' name '.' name ';' ;
profile    : 'profile' name 'knows' '[' (name (',' name)*)? ']' ';' ;
itinerary  : 'route' name 'for' name style ';' ;
style      : 'theory-first' | 'example-first' | 'remediation' ;

unitBlock : 'unit' name '{' step+ '}' ;
shortcut  : 'shortcut' name 'to' name ';' ;
step      : (ROLE | SHARED) name STRING attribute* ';' ;

attribute
    : LIST_FIELD '[' (name (',' name)*)? ']'              # namesAttribute
    | 'sources' '[' (STRING (',' STRING)*)? ']'            # sourcesAttribute
    | 'anchors' '[' (ANCHOR (',' ANCHOR)*)? ']'            # anchorsAttribute
    | (ID_FIELD | SHARED) name                            # refAttribute
    | TEXT_FIELD STRING                                   # textAttribute
    | MAP_FIELD '{' (binding (',' binding)*)? '}'          # bindingsAttribute
    ;
binding : name ':' STRING ;
name
    : ID | ROLE | SHARED | LIST_FIELD | ID_FIELD | TEXT_FIELD | MAP_FIELD
    | 'manuscript' | 'inquiry' | 'chapter' | 'supply' | 'from' | 'profile' | 'knows' | 'route' | 'for' | style
    | 'plan' | 'contract' | 'unit' | 'shortcut' | 'to' | 'sources' | 'anchors'
    ;

// These two words name both an event role and a reference field.
SHARED : 'question' | 'challenge' ;
ROLE
    : 'problem' | 'recall' | 'background' | 'define' | 'assume' | 'evidence'
    | 'state' | 'prove' | 'derive' | 'demonstrate' | 'procedure' | 'apply'
    | 'mitigate' | 'revise' | 'compare' | 'answer' | 'limit' | 'exercise'
    | 'handoff' | 'receive' | 'transfer' | 'conclude'
    ;
LIST_FIELD : 'needs' | 'components' | 'history' | 'withdraw' ;
ID_FIELD   : 'term' | 'finding' | 'topic' | 'partner' | 'worked' ;
TEXT_FIELD
    : 'scope' | 'result' | 'mechanism' | 'rival' | 'discriminator' | 'actors'
    | 'control' | 'justification' | 'cost' | 'residual' | 'boundary' | 'impact'
    | 'reopening' | 'criterion' | 'task' | 'context' | 'solution' | 'fatal'
    | 'status' | 'inputs' | 'obtain' | 'operation' | 'warrant' | 'output'
    | 'stop' | 'remedy'
    ;
MAP_FIELD : 'premises' | 'rubric' ;

// Match the ETO machine references, including catalogue code families.
// Target ownership, direction, catalogue membership and scope are separate checks.
fragment PROJECT : [a-z] [a-z0-9-]* '.' [A-Za-z_] [A-Za-z0-9_]* ;
fragment PAIR : [0-9] [0-9] ;
ANCHOR
    : ('problem:' | 'question:' | 'stage:' | 'answers:' | 'builds:' | 'raises:'
      | 'bias:' | 'failure:' | 'interaction:' | 'mitigation:' | 'residual:'
      | 'risk:' | 'mitigates:' | 'remains:' | 'interacts:' | 'assessment:') PROJECT
    | 'fallacy:RA' PAIR [0-9]
    | 'bias:H' PAIR '.' PAIR
    | 'failure:' ('F' PAIR '.' PAIR | 'X' PAIR)
    | 'interaction:I' PAIR
    | 'mitigation:M' PAIR
    ;

ID : [A-Za-z] [A-Za-z0-9_-]* ;
fragment HEX : [a-fA-F0-9] ;
STRING : '"' ('\\' (["\\/bfnrt] | 'u' HEX HEX HEX HEX) | ~["\\\u0000-\u001F])* '"' ;
LINE_COMMENT : '//' ~[\r\n]* -> channel(HIDDEN) ;
WS : [ \t\r\n]+ -> channel(HIDDEN) ;
