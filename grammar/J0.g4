// Explicit, finite models for one EJL/1 assertion. No interpretation of prose.
grammar J0;

document
    : 'evaluate' owner ('revision' TEXT)? 'statement' origin 'as' ID
      reason+ decision* atom+ assignment+ query* scenario+ EOF
    ;
owner : OWNER ;
origin : EAL_REF | 'local' ;
reason : 'justification' origin 'by' term ;
decision : 'reliance' EAL_REF 'as' ID 'by' term ;
atom : 'atom' ID TEXT ;
assignment : 'evidence' ID ':' formula ;
query : 'check' ID formula ;
scenario : 'case' ID '{' 'use' names 'true' names 'false' names '}' ;
names : '[' (ID (',' ID)*)? ']' ;

// Both binary operations on terms and implication are fully parenthesised.
term
    : ID                          # variable
    | '(' term '*' term ')'      # application
    | '(' term '+' term ')'      # sum
    ;
formula
    : ID                             # letter
    | '!' formula                    # negation
    | '(' formula '->' formula ')'   # implication
    | term ':' formula               # justification
    ;

fragment NAME : [a-zA-Z_] [a-zA-Z_0-9]* ;
EAL_REF : 'eal:' ([a-z] [a-z0-9-]* | NAME) ('.' NAME)+ ;
OWNER : NAME '.' NAME ('.' NAME)? ;
ID : NAME ;
TEXT : '"' ~["\u0000-\u001F\u007F]+ '"' ;
COMMENT : '//' ~[\r\n]* -> channel(HIDDEN) ;
WS : [ \t\r\n]+ -> channel(HIDDEN) ;
