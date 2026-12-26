//! Project a matched review for an investigator. A dependency identifies what
//! needs reconsideration. It cannot establish that the conclusion will change.
use crate::policy::GAPS;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

type Node<'a> = (&'static str, &'a str);

fn ids(v: &Value) -> impl Iterator<Item = &str> {
    v.as_array().into_iter().flatten().filter_map(Value::as_str)
}

fn rows(v: &Value) -> impl Iterator<Item = (&str, &Value)> {
    v.as_object()
        .into_iter()
        .flatten()
        .map(|(id, row)| (id.as_str(), row))
}

// Follow declared dependencies once, including challenges to challenges.
// Keep each edge in its original declaration in the output. Enumerating paths
// could repeat the same downstream argument exponentially often.
fn affected(review: &Value) -> BTreeSet<Node<'_>> {
    let mut users = BTreeMap::<Node<'_>, Vec<Node<'_>>>::new();
    for (group, field, input) in [
        ("evidence", "depends_on", "evidence"),
        ("assumptions", "validation", "evidence"),
        ("reasoning", "backing", "evidence"),
        ("arguments", "evidence", "evidence"),
        ("arguments", "binding", "evidence"),
        ("arguments", "premises", "claims"),
        ("arguments", "assumptions", "assumptions"),
        ("arguments", "reasoning", "reasoning"),
        ("objections", "evidence", "evidence"),
        ("objections", "premises", "claims"),
    ] {
        for (id, row) in rows(&review[group]) {
            for parent in ids(&row[field]).chain(row[field].as_str()) {
                users.entry((input, parent)).or_default().push((group, id));
            }
        }
    }
    for (id, row) in rows(&review["arguments"]) {
        if let Some(conclusion) = row["conclusion"].as_str() {
            users
                .entry(("arguments", id))
                .or_default()
                .push(("claims", conclusion));
        }
    }
    for (id, row) in rows(&review["objections"]) {
        let group = match row["target_kind"].as_str() {
            Some("claim") => "claims",
            Some("assumption") => "assumptions",
            Some("reasoning") => "reasoning",
            Some("argument") => "arguments",
            Some("objection") => "objections",
            _ => continue,
        };
        if let Some(target) = row["target"].as_str() {
            users
                .entry(("objections", id))
                .or_default()
                .push((group, target));
        }
    }
    let mut queue = VecDeque::new();
    for key in GAPS {
        let group = if key == "unresolved_methods" {
            "arguments"
        } else {
            "evidence"
        };
        queue.extend(ids(&review[key]).map(|id| (group, id)));
    }
    let mut seen = BTreeSet::new();
    while let Some(node) = queue.pop_front() {
        if seen.insert(node)
            && let Some(next) = users.get(&node)
        {
            queue.extend(next);
        }
    }
    seen
}

fn evidence_check(row: &Value, missing_provenance: bool) -> Option<&'static str> {
    let issues = |code| ids(&row["availability_issues"]).any(|issue| issue == code);
    if missing_provenance && row.get("tool") == Some(&Value::Null) {
        Some(
            "Identify the observed inputs to this calculation. Require those observations and check the derivation separately.",
        )
    } else if row["review_verdict"] == "inconclusive" {
        Some(
            "Read the reviewer's reasons, obtain the missing information and request another review.",
        )
    } else if issues("dependency_unavailable") {
        Some("Resolve the listed inputs first, then evaluate this dependent check again.")
    } else if issues("tool_error") {
        Some(
            "Inspect the acquisition failure and its inputs. Resolve the cause and check whether repeating collection is authorised and safe.",
        )
    } else if issues("stale_observation") {
        Some(
            "Obtain an observation applicable at the assessment time and verify its original measurement time.",
        )
    } else if issues("out_of_scope") {
        Some(
            "Compare the observation's scope with the task context. Obtain an observation that applies to the target.",
        )
    } else if issues("invalid_observation") {
        Some(
            "Check the observation against the declaration and collection record. Correct the mismatch and reassess.",
        )
    } else if issues("missing_observation") {
        Some(
            "Check the collection plan and access to the named source. Obtain the missing observation within the authorised scope.",
        )
    } else if issues("predicate_unresolved") {
        Some(
            "Compare the measured fields and types with the predicate. Resolve the failed comparison and reassess.",
        )
    } else if row["tool"].is_string() && (missing_provenance || row["requirements"] == "unresolved")
    {
        Some(
            "Check the named tool, request and observation against the required scope. Obtain admissible evidence and reassess.",
        )
    } else if row["requirements"] == "unresolved" {
        Some("Check the calculation and its inputs, then reassess.")
    } else {
        None
    }
}

// Copy only identifiers, statuses and links from the review contract. Leave
// observations, collector output and free-form explanations in the source trace.
fn project(group: &str, row: &Value, affected: bool, missing_provenance: bool) -> Value {
    let fields: &[&str] = match group {
        "evidence" => &[
            "tool",
            "requirements",
            "availability_issues",
            "depends_on",
            "review_verdict",
            "check_fields",
            "other_predicate_count",
        ],
        "assumptions" => &["status", "time_status", "validation"],
        "reasoning" => &["method", "mode", "backing"],
        "arguments" => &[
            "status",
            "method_status",
            "method_issue",
            "binding_holds",
            "verification_status",
            "binding",
            "evidence",
            "premises",
            "assumptions",
            "reasoning",
            "conclusion",
        ],
        "objections" => &[
            "status",
            "role",
            "target_kind",
            "target",
            "evidence",
            "premises",
        ],
        "claims" => return json!(row.as_str()),
        _ => unreachable!(),
    };
    let mut result = json!({"affected":affected});
    for &field in fields {
        if let Some(value) = row.get(field)
            && (value.is_null()
                || value.is_string()
                || value.is_boolean()
                || (field == "other_predicate_count" && value.is_u64())
                || value
                    .as_array()
                    .is_some_and(|items| items.iter().all(Value::is_string)))
        {
            result[field] = value.clone();
        }
    }
    if group == "evidence" {
        result["kind"] = json!(match row.get("tool") {
            Some(Value::String(_)) => "observation",
            Some(Value::Null) => "derivation",
            _ => "unknown",
        });
        if let Some(run_id) = row["provenance"]["run_id"].as_str() {
            result["run_id"] = json!(run_id);
        }
        if let Some(check) = evidence_check(row, missing_provenance) {
            result["suggested_check"] = json!(check);
        }
    } else if group == "arguments" && row["method_issue"].is_string() {
        result["suggested_check"] = json!(
            "Inspect this method's inputs, binding and verification in the retained assessment. Resolve the reported issue and reassess."
        );
    }
    result
}

// Reserve space for every group. Never truncate an identifier or present an
// incomplete declaration as complete. Count omissions even for very long IDs.
fn list<'a>(out: &mut Value, key: &str, names: impl Iterator<Item = &'a str>) {
    let mut remaining = 1024usize;
    let mut kept = Vec::new();
    let mut omitted = 0;
    for id in names {
        if let Some(left) = remaining.checked_sub(json!(id).to_string().len() + 1) {
            remaining = left;
            kept.push(id);
        } else {
            omitted += 1;
        }
    }
    out[key] = json!(kept);
    out["omitted"][key] = json!(omitted);
}

pub(super) fn findings(review: &Value) -> Value {
    let affected = affected(review);
    let missing: BTreeSet<_> = ids(&review["missing_provenance"]).collect();
    let mut out = json!({
        "evidence_coverage":review["evidence_coverage"].as_str(),
        "scope":"Affected means reachable from a gap through the declared dependencies. Status describes the retained assessment. Check omitted alternatives independently.",
        "full_review":"run.calls[].response.structuredContent",
        "omitted":{}
    });
    for key in GAPS {
        list(&mut out, key, ids(&review[key]));
    }
    if ids(&review["undeclared_evidence"]).next().is_some() {
        out["undeclared_check"] = json!(
            "Declare the missing observations or document why the independent requirements should change."
        );
    }
    if ids(&review["disconnected_evidence"]).next().is_some() {
        out["disconnected_check"] = json!(
            "Check how the listed observations bear on this claim. Revise its dependencies or justify changing the scope."
        );
    }
    list(
        &mut out,
        "affected_claims",
        affected
            .iter()
            .filter_map(|&(group, id)| (group == "claims").then_some(id)),
    );
    for group in [
        "evidence",
        "assumptions",
        "reasoning",
        "arguments",
        "objections",
        "claims",
    ] {
        let mut remaining = 8192usize;
        let mut omitted = 0;
        out[group] = json!({});
        // A single unavailable observation can block many calculations.
        // Retain its collection details ahead of dependent rows.
        for priority in [0, 1, 2] {
            for (id, row) in rows(&review[group]) {
                let affected = affected.contains(&(group, id));
                let rank = if !affected {
                    2
                } else if group == "evidence" && row["tool"].is_string() {
                    0
                } else {
                    1
                };
                if rank != priority {
                    continue;
                }
                let entry = project(group, row, affected, missing.contains(id));
                let cost = json!(id).to_string().len() + entry.to_string().len() + 2;
                if let Some(left) = remaining.checked_sub(cost) {
                    remaining = left;
                    out[group][id] = entry;
                } else {
                    omitted += 1;
                }
            }
        }
        out["omitted"][group] = json!(omitted);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_parent_reaches_the_rival_and_the_downstream_decision() {
        let review = json!({
            "evidence_coverage":"open",
            "unresolved_evidence":["missing", "derived"], "missing_provenance":["missing"],
            "evidence":{
                "missing":{"tool":"reader","requirements":"unresolved","availability_issues":["tool_error"],
                           "check_fields":["event.outcome"],"other_predicate_count":1,"value":"private"},
                "derived":{"tool":null,"depends_on":["missing"],"requirements":"unresolved","availability_issues":["dependency_unavailable"]},
                "negative":{"tool":"counter","requirements":"not_met"}
            },
            "assumptions":{"applicable":{"validation":"derived"}},
            "reasoning":{"infer":{"mode":"abductive","backing":["missing"]}},
            "arguments":{
                "rival":{"assumptions":["applicable"],"conclusion":"bypass"},
                "cause":{"reasoning":"infer","conclusion":"diagnosis"},
                "patch":{"premises":["diagnosis"],"conclusion":"repair"}
            },
            "objections":{
                "alternative":{"role":"undercutter","premises":["bypass"],"status":"inactive","target_kind":"argument","target":"cause"},
                "defence":{"evidence":["derived"],"target_kind":"objection","target":"alternative"}
            },
            "claims":{"diagnosis":"supported","bypass":"unsupported","repair":"unsupported"}
        });
        let result = findings(&review);
        assert_eq!(result["evidence_coverage"], "open");
        assert_eq!(
            result["evidence"]["missing"]["check_fields"],
            json!(["event.outcome"])
        );
        assert_eq!(result["evidence"]["missing"]["other_predicate_count"], 1);
        assert_eq!(
            result["affected_claims"],
            json!(["bypass", "diagnosis", "repair"])
        );
        assert_eq!(result["claims"]["diagnosis"], "supported");
        assert_eq!(result["reasoning"]["infer"]["mode"], "abductive");
        assert_eq!(result["objections"]["alternative"]["role"], "undercutter");
        assert!(result["objections"]["defence"].get("role").is_none());
        assert_eq!(result["objections"]["alternative"]["affected"], true);
        assert_eq!(result["objections"]["alternative"]["status"], "inactive");
        assert_eq!(result["assumptions"]["applicable"]["affected"], true);
        assert_eq!(result["reasoning"]["infer"]["affected"], true);
        assert_eq!(result["evidence"]["missing"]["kind"], "observation");
        assert_eq!(result["evidence"]["derived"]["kind"], "derivation");
        assert_eq!(
            result["evidence"]["derived"]["depends_on"],
            json!(["missing"])
        );
        assert_eq!(result["evidence"]["negative"]["requirements"], "not_met");
        assert!(
            result["evidence"]["negative"]
                .get("suggested_check")
                .is_none()
        );
        assert!(!result.to_string().contains("private"));
    }

    #[test]
    fn checks_distinguish_inconclusive_reviews_from_missing_original_observations() {
        let report = json!({
            "undeclared_evidence":["upstream"], "disconnected_evidence":["other"],
            "inconclusive_reviews":["review"], "missing_provenance":["estimate"],
            "evidence":{
                "failed":{"tool":"reader","availability_issues":["invalid_observation","tool_error"]},
                "review":{"tool":"reviewer","review_verdict":"inconclusive","requirements":"not_met"},
                "estimate":{"tool":null,"requirements":"met","depends_on":["sample"]},
                "sample":{"tool":"reader","requirements":"met","provenance":{"value":"private"}}
            }
        });
        let result = findings(&report);
        assert!(result["undeclared_check"].is_string());
        assert!(result["disconnected_check"].is_string());
        let check = |id: &str| result["evidence"][id]["suggested_check"].as_str().unwrap();
        assert!(check("failed").contains("acquisition failure"));
        assert!(check("review").contains("another review"));
        assert!(check("estimate").contains("observed inputs"));
        assert!(!result.to_string().contains("private"));
    }

    #[test]
    fn method_issues_and_challenges_propagate_even_around_a_cycle() {
        let report = json!({
            "unresolved_methods":["broken"],
            "arguments":{"broken":{"method_issue":"unusable_method","conclusion":"rival"},
                         "other":{"conclusion":"candidate"}},
            "objections":{"challenge":{"premises":["rival"],"target_kind":"argument","target":"other"},
                          "reply":{"premises":["candidate"],"target_kind":"objection","target":"challenge"}},
            "claims":{"candidate":"supported","rival":"unsupported"}
        });
        let result = findings(&report);
        assert_eq!(result["affected_claims"], json!(["candidate", "rival"]));
        assert!(result["arguments"]["broken"]["suggested_check"].is_string());
        assert_eq!(result["objections"]["reply"]["affected"], true);
    }

    #[test]
    fn large_inputs_keep_omission_counts_and_prioritise_the_open_route() {
        let long = "α".repeat(40000);
        let mut report = json!({
            "undeclared_evidence":[long], "unresolved_evidence":["z"],
            "evidence":{"z":{"requirements":"unresolved","tool":"reader"}}
        });
        for i in 0..500 {
            report["evidence"][format!("a{i}")] =
                json!({"tool":null,"depends_on":["z"],"requirements":"unresolved"});
        }
        let result = findings(&report);
        assert!(result.to_string().len() < 65536);
        assert_eq!(result["omitted"]["undeclared_evidence"], 1);
        assert_eq!(result["undeclared_evidence"], json!([]));
        assert_eq!(result["evidence"]["z"]["affected"], true);
        assert_eq!(
            result["omitted"]["evidence"],
            501 - result["evidence"].as_object().unwrap().len()
        );
    }
}
