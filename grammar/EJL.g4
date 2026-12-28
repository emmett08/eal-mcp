// Epistemic Justification Language, EJL/1. Standalone UTF-8 background notes.
// The consumer resolves names and checks reference kinds and prerequisite cycles.
grammar EJL;

document : discipline+ EOF ;
discipline : 'discipline' ID '{' (concept | proposition)+ '}' ;

concept
    : 'concept' ID '{' definition prerequisites? example* appliesTo? distinction* '}'
    ;
definition : 'definition' (TEXT | DEF_REF | EAL_REF) ;
prerequisites : 'requires' '[' conceptRef (',' conceptRef)* ']' ;
// A name such as physics.C1 can also name a concept in a requires list.
conceptRef : ID | QUALIFIED | CLAIM_SITE ;

// A distinction belongs to its enclosing concept. A proposition can also
// stand alone in a discipline. Both need grounds and a scope of their own.
distinction : 'distinction' ID '{' 'proposition' assertion '}' ;
proposition : 'proposition' ID '{' 'statement' assertion '}' ;
assertion
    : (TEXT | EAL_REF) prerequisites? justification+ scope rebuttal* appliesTo? reliance*
    ;

// Keep each source and challenge with its reason. A rebuttal targets the
// proposition itself. No challenge is automatically a successful defeat.
justification : 'justification' (TEXT | EAL_REF) example* source? challenge* ;
example : 'example' TEXT ;
source : 'source' '[' key (',' key)* ']' ;
key : ID | BIB_KEY ;
challenge
    : 'defeater' 'underminer' TEXT   # underminer
    | 'defeater' 'undercutter' TEXT  # undercutter
    ;
scope : 'scope' TEXT ;
rebuttal : 'defeater' 'rebuttal' TEXT ;

// Relevance to a claim and grounds for a decision are separate relations.
appliesTo : 'applies_to' '[' claimRef (',' claimRef)* ']' ;
claimRef : CLAIM_SITE | EAL_REF ;
reliance : 'reliance' TEXT '{' 'justification' EAL_REF scope '}' ;

fragment NAME : [a-zA-Z_] [a-zA-Z_0-9]* ;
fragment PROJECT : [a-z] [a-z0-9-]* ;
DEF_REF : 'def:' PROJECT '.' NAME ;
EAL_REF : 'eal:' (PROJECT | NAME) ('.' NAME)+ ;
CLAIM_SITE : PROJECT '.C' [1-9] [0-9]* ;
QUALIFIED : NAME '.' NAME ;
ID : NAME ;
BIB_KEY : NAME [:+-] [a-zA-Z_0-9:+-]+ ;

// Literal line breaks permit paragraphs. Quotes and backslashes need escaping.
TEXT : '"' ('\\' ["\\] | '\r'? '\n' | ~["\\\u0000-\u001F\u007F])+ '"' ;
LINE_COMMENT : '//' ~[\r\n]* -> channel(HIDDEN) ;
BLOCK_COMMENT : '/*' .*? '*/' -> channel(HIDDEN) ;
WS : [ \t\r\n]+ -> channel(HIDDEN) ;
