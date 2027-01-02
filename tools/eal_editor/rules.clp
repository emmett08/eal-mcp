; Facts come from a particular source revision. Number sentences within
; paragraphs and give every use and declaration a manuscript-wide rank.
(deftemplate definitions (slot site (type STRING)) (slot term (type STRING)) (slot rank (type INTEGER)))
(deftemplate uses (slot site (type STRING)) (slot term (type STRING)) (slot rank (type INTEGER)))
(deftemplate signatures (slot predicate (type STRING)) (slot subject (type STRING)) (slot object (type STRING)) (slot result (type STRING)))
(deftemplate predicates (slot site (type STRING)) (slot predicate (type STRING)) (slot subject (type STRING)) (slot object (type STRING)) (slot result (type STRING)))
(deftemplate required (slot predicate (type STRING)) (slot argument (type STRING)))
(deftemplate arguments (slot site (type STRING)) (slot argument (type STRING)))
(deftemplate transitions (slot status (type STRING)) (slot predicate (type STRING)))
(deftemplate origins (slot site (type STRING)) (slot status (type STRING)) (slot predicate (type STRING)))
(deftemplate preservation (slot site (type STRING)) (slot expected (type STRING)) (slot actual (type STRING)))
(deftemplate allowed (slot kind (type STRING)) (slot nonempty (type STRING)))
(deftemplate requires (slot predicate (type STRING)) (slot kind (type STRING)))
(deftemplate quantifiers (slot site (type STRING)) (slot kind (type STRING)) (slot domain (type STRING))
  (slot nonempty (type STRING)) (slot witness (type STRING)) (slot explanation (type STRING)))
(deftemplate examples (slot site (type STRING)) (slot key (type STRING)) (slot kind (type STRING))
  (slot paragraph (type STRING)) (slot index (type INTEGER)))
(deftemplate notes (slot site (type STRING)) (slot key (type STRING)))
(deftemplate repairs (slot site (type STRING)) (slot key (type STRING))
  (slot paragraph (type STRING)) (slot index (type INTEGER)))
(deftemplate pages (slot site (type STRING)) (slot kind (type STRING)) (slot edition (type STRING)) (slot page (type STRING)))
(deftemplate risks (slot site (type STRING)) (slot kind (type STRING)))
(deftemplate mitigations (slot site (type STRING)))

(deftemplate issue (slot site) (slot code) (slot message))
(deffunction report (?site ?code ?message)
  (assert (issue (site ?site) (code ?code) (message ?message))))

(defrule missing-owner
  (uses (term ?t) (site ?s))
  (not (definitions (term ?t)))
  => (report ?s "DEF_MISSING" (str-cat "No definition for " ?t ".")))

(defrule duplicate-owner
  ?x <- (definitions (term ?t) (site ?s))
  ?y <- (definitions (term ?t) (site ?other))
  (test (< (fact-index ?x) (fact-index ?y)))
  => (report ?other "DEF_DUPLICATE" (str-cat "A second declaration of " ?t " conflicts with " ?s ".")))

(defrule forward-reference
  (uses (term ?t) (site ?s) (rank ?pos))
  (definitions (term ?t) (site ?decl) (rank ?later&:(> ?later ?pos)))
  => (report ?s "DEF_FORWARD" (str-cat "Use of " ?t " precedes its definition at " ?decl ".")))

(defrule indeterminate-order
  (uses (term ?t) (site ?s) (rank ?pos))
  (definitions (term ?t) (rank ?pos))
  => (report ?s "DEF_ORDER" (str-cat "The declaration of " ?t " must precede this use.")))

(defrule orphan-origin
  (origins (site ?s) (predicate ?p))
  (not (predicates (site ?s) (predicate ?p)))
  => (report ?s "PRED_ORPHAN" (str-cat "The source refers to a missing predicate " ?p ".")))

(defrule orphan-argument
  (arguments (site ?s) (argument ?a))
  (not (predicates (site ?s)))
  => (report ?s "PRED_ORPHAN" (str-cat "No claim at this site takes the argument " ?a ".")))

(defrule repeated-predicate
  ?x <- (predicates (site ?s))
  ?y <- (predicates (site ?s))
  (test (< (fact-index ?x) (fact-index ?y)))
  => (report ?s "PRED_DUPLICATE" "Use a distinct identifier for every claim."))

(defrule unknown-predicate
  (predicates (site ?s) (predicate ?p))
  (not (signatures (predicate ?p)))
  => (report ?s "PRED_UNKNOWN" (str-cat "No predicate signature for " ?p ".")))

(defrule wrong-subject
  (predicates (site ?s) (predicate ?p) (subject ?actual))
  (signatures (predicate ?p) (subject ?expected&~?actual))
  => (report ?s "PRED_SUBJECT" (str-cat "The subject of " ?p " must have type " ?expected ". Found " ?actual ".")))

(defrule wrong-object
  (predicates (site ?s) (predicate ?p) (object ?actual))
  (signatures (predicate ?p) (object ?expected&~?actual))
  => (report ?s "PRED_OBJECT" (str-cat ?p " requires object type " ?expected ". Found " ?actual ".")))

(defrule missing-argument
  (predicates (site ?s) (predicate ?p))
  (required (predicate ?p) (argument ?a))
  (not (arguments (site ?s) (argument ?a)))
  => (report ?s "PRED_ARGUMENT" (str-cat "Missing argument " ?a " of " ?p ".")))

(defrule wrong-result
  (predicates (site ?s) (predicate ?p) (result ?actual))
  (signatures (predicate ?p) (result ?expected&~"same"&~?actual))
  => (report ?s "STATUS_RESULT" (str-cat ?p " produces " ?expected ". Found " ?actual ".")))

(defrule missing-origin
  (predicates (site ?s) (predicate ?p))
  (or (signatures (predicate ?p) (result "same"))
      (and (signatures (predicate ?p) (result ~"same")) (exists (transitions))))
  (not (origins (site ?s) (predicate ?p)))
  => (report ?s "STATUS_ORIGIN" (str-cat "Identify the source status for " ?p ".")))

(defrule wrong-origin
  (predicates (site ?s) (predicate ?p) (result ?actual))
  (signatures (predicate ?p) (result "same"))
  (origins (site ?s) (predicate ?p) (status ?expected&~?actual))
  => (report ?s "STATUS_CHANGED" (str-cat ?p " changes " ?expected " to " ?actual ".")))

(defrule forbidden-transition
  (origins (site ?s) (status ?e) (predicate ?p))
  (not (transitions (status ?e) (predicate ?p)))
  => (report ?s "STATUS_TRANSITION" (str-cat ?e " does not license " ?p ".")))

(defrule status-drift
  (preservation (site ?s) (expected ?x) (actual ?y&~?x))
  => (report ?s "STATUS_CHANGED" (str-cat "The revision changes " ?x " to " ?y ".")))

(defrule missing-quantifier
  (predicates (site ?s) (predicate ?p))
  (requires (predicate ?p) (kind ?k))
  (not (quantifiers (site ?s) (kind ?k)))
  => (report ?s "QUANT_MISSING" (str-cat ?p " requires " ?k ".")))

(defrule incomplete-quantifier
  (quantifiers (site ?s) (kind ?k) (domain ?d) (nonempty ?n) (witness ?w) (explanation ?e))
  (test (or (eq ?d "") (eq ?n "") (eq ?w "") (eq ?e "")))
  => (report ?s "QUANT_INCOMPLETE" (str-cat "Supply the domain, its existence condition, the justification and the purpose of " ?k ".")))

(defrule invalid-domain-condition
  (quantifiers (site ?s) (kind ?k) (nonempty ?n))
  (exists (allowed))
  (not (allowed (kind ?k) (nonempty ?n)))
  => (report ?s "QUANT_DOMAIN" (str-cat "No register entry permits " ?k " with domain condition " ?n ".")))

(defrule unproved-existence
  (quantifiers (site ?s) (kind ?k) (nonempty "required"))
  (not (predicates (site ?s) (result "assumption")))
  => (report ?s "QUANT_EXISTENCE" (str-cat "The existence obligation for " ?k " remains open.")))

; A joint existence and universality argument refers to one domain.
; A universal statement alone can legitimately concern an empty domain.
(defrule domain-disagreement
  (predicates (site ?s) (predicate ?p))
  (requires (predicate ?p) (kind "exists"))
  (requires (predicate ?p) (kind "forall"))
  (quantifiers (site ?s) (kind "exists") (domain ?d))
  (quantifiers (site ?s) (kind "forall") (domain ?other&~?d))
  => (report ?s "QUANT_SCOPE" (str-cat "Existence concerns " ?d " and universality concerns " ?other ".")))

(defrule vacuous-joint-claim
  (predicates (site ?s) (predicate ?p))
  (requires (predicate ?p) (kind "exists"))
  (requires (predicate ?p) (kind "forall"))
  (quantifiers (site ?s) (kind "exists"|"forall") (nonempty "empty"|"unrestricted"))
  => (report ?s "QUANT_VACUOUS" "A universal bound on an empty domain cannot establish this joint claim."))

(defrule unexplained-distinction
  (predicates (site ?s) (predicate ?p))
  (requires (predicate ?p) (kind "exists"))
  (requires (predicate ?p) (kind "forall"))
  (quantifiers (site ?s) (kind "exists") (explanation ?why))
  (quantifiers (site ?s) (kind "forall") (explanation ?why))
  => (report ?s "QUANT_PURPOSE" "Explain separately why one case must exist and why every case must satisfy the bound."))

; One example identifies one diagnosed occurrence. All repair sentences
; must occupy a single uninterrupted interval immediately after it.
(defrule missing-note
  (examples (site ?s) (key ?k))
  (not (notes (site ?s) (key ?k)))
  => (report ?s "NOTE_MISSING" (str-cat "The example needs its own diagnostic footnote " ?k ".")))

(defrule extra-note
  (notes (site ?s) (key ?k))
  (not (examples (site ?s) (key ?k)))
  => (report ?s "NOTE_ORPHAN" (str-cat "No diagnosed occurrence at this site owns " ?k ".")))

(defrule duplicate-note
  ?x <- (notes (site ?s) (key ?k))
  ?y <- (notes (site ?other) (key ?k))
  (test (< (fact-index ?x) (fact-index ?y)))
  => (report ?other "NOTE_DUPLICATE" (str-cat "Footnote " ?k " already occurs at " ?s ".")))

(defrule duplicate-example
  ?x <- (examples (site ?s) (key ?k))
  ?y <- (examples (site ?other) (key ?k))
  (test (< (fact-index ?x) (fact-index ?y)))
  => (report ?other "NOTE_REUSED" (str-cat "Another example at " ?s " uses " ?k ".")))

(defrule missing-repair
  (examples (site ?s) (key ?k))
  (not (repairs (site ?s) (key ?k)))
  => (report ?s "REPAIR_MISSING" (str-cat "No correction follows the defect diagnosed in " ?k ".")))

(defrule orphan-repair
  (repairs (site ?s) (key ?k))
  (not (examples (site ?s) (key ?k)))
  => (report ?s "REPAIR_ORPHAN" (str-cat "The correction for " ?k " has no source example.")))

(defrule repair-position
  (examples (site ?s) (key ?k) (paragraph ?p) (index ?i))
  (repairs (site ?s) (key ?k) (paragraph ?q) (index ?j))
  (test (or (neq ?p ?q) (<= ?j ?i)))
  => (report ?s "REPAIR_POSITION" (str-cat "Correct " ?k " after the example in the same paragraph.")))

(defrule repair-gap
  (examples (site ?s) (key ?k) (paragraph ?p) (index ?i))
  (repairs (site ?s) (key ?k) (paragraph ?p) (index ?j&:(> ?j (+ ?i 1))))
  (not (repairs (site ?s) (key ?k) (paragraph ?p) (index ?h&:(= ?h (- ?j 1)))))
  => (report ?s "REPAIR_GAP" (str-cat "An intervening sentence interrupts the correction for " ?k ".")))

(defrule repeated-repair
  ?x <- (repairs (site ?s) (paragraph ?p) (index ?i) (key ?k))
  ?y <- (repairs (site ?s) (paragraph ?p) (index ?i) (key ?k))
  (test (< (fact-index ?x) (fact-index ?y)))
  => (report ?s "REPAIR_DUPLICATE" (str-cat "Duplicate correction index " ?i " for " ?k ".")))

(defrule repeated-pattern
  ?x <- (pages (site ?s) (kind ?k) (edition ?e) (page ?p))
  ?y <- (pages (site ?other) (kind ?k) (edition ?e) (page ?p))
  (test (< (fact-index ?x) (fact-index ?y)))
  => (report ?other "PAGE_REPEAT" (str-cat ?k " already occurs at " ?s " on " ?e " page " ?p ".")))

(defrule unmitigated-risk
  (risks (site ?s) (kind ?k))
  (not (mitigations (site ?s)))
  => (report ?s "RISK_UNMITIGATED" (str-cat "No mitigation addresses " ?k " at this inference.")))
