#![cfg(unix)]

use eal_core::{
    ExecutionLimits,
    methods::{MethodRegistry, default_registry},
};
use eal_runtime::{
    catalogue::RegisterOptions,
    knowledge::EALKnowledgeBase,
    packets::{AssessmentPacketBuilder, PacketLimits},
    process::Supervisor,
    registered_assessment::RegisteredAssessmentOptions,
    scheduler::CollectionScheduler,
    service::{ReasoningService, ServiceConfig},
};
use serde_json::{Value, json};
use std::{path::PathBuf, sync::Arc, time::Duration};

const OBSERVED_AT: &str = "2040-01-01T00:00:00Z";
const ASSESSED_AT: &str = "2040-01-01T00:00:01Z";
const SOURCE: &str = r#"language "EAL/4"
environment lab {
 require site == "bench"
}
tool reader {
 version "1"
}
evidence reading {
 tool reader
 kind test
 environment lab
 max_age 5
 require ok == true
}
evidence private_reading {
 tool reader
 kind test
 environment lab
 max_age 5
 require ok == true
}
reasoning measured {
 method "structured/1"
 rationale "The identified observation supports the bounded proposition."
}
claim premise {
 statement "The identified reading satisfies the declared predicate."
 environment lab
}
claim works {
 statement "The declared check passed at this bench."
 environment lab
}
claim private_claim {
 statement "PRIVATE_SIBLING_STATEMENT"
 environment lab
}
argument observation = [evidence reading] via measured => premise
argument result = [premises premise] via measured => works
argument private_argument = [evidence private_reading] via measured => private_claim
"#;

struct Workspace(PathBuf);

impl Workspace {
    fn new(source: &str) -> Self {
        let path = std::env::temp_dir().join(format!("eal-packet-read-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&path).unwrap();
        let workspace = Self(path);
        workspace.write("case.eal", source);
        workspace.write(
            "tools.toml",
            "[tools.reader]\nkind='json_file'\nversion='1'\npath='observation.json'\n",
        );
        workspace.write(
            "observation.json",
            &json!({
                "observed_at": OBSERVED_AT,
                "context": {"site": "bench"},
                "request": {"tool": "reader", "tool_version": "1", "input": {}, "context": {"site": "bench"}},
                "value": {"ok": true, "raw_secret": "PRIVATE_COLLECTOR_PAYLOAD"}
            })
            .to_string(),
        );
        workspace
    }

    fn write(&self, path: &str, contents: &str) {
        std::fs::write(self.0.join(path), contents).unwrap();
    }

    fn open(&self, methods: MethodRegistry) -> EALKnowledgeBase {
        let service = Arc::new(
            ReasoningService::new(ServiceConfig {
                workspace: self.0.clone(),
                registry_path: Some(self.0.join("tools.toml")),
                database_path: None,
                method_registry: methods,
                method_executor: None,
                scheduler: CollectionScheduler::default(),
                supervisor: Supervisor::new(companion::path()),
                limits: ExecutionLimits::default(),
                lease_timeout: Duration::from_secs(1),
            })
            .unwrap(),
        );
        EALKnowledgeBase::new(service).unwrap()
    }

    fn knowledge(&self, methods: MethodRegistry) -> EALKnowledgeBase {
        let knowledge = self.open(methods);
        knowledge
            .register(
                "case.eal",
                RegisterOptions {
                    entry_id: Some("demo"),
                    context: Some(&json!({"site": "bench"})),
                    claims: Some(&["works".into()]),
                    label: None,
                },
            )
            .unwrap();
        knowledge
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn assess(knowledge: &EALKnowledgeBase) -> Value {
    knowledge
        .assess(
            "demo",
            "works",
            RegisteredAssessmentOptions {
                now: Some(ASSESSED_AT),
                ..Default::default()
            },
        )
        .unwrap()
}

fn id(assessment: &Value) -> &str {
    assessment["assessment_id"].as_str().unwrap()
}

#[test]
fn default_retrieval_preserves_the_packet_and_qualifications_without_private_siblings() {
    let workspace = Workspace::new(SOURCE);
    let knowledge = workspace.knowledge(default_registry().clone());
    let assessment = assess(&knowledge);
    let retrieved = knowledge
        .host
        .retrieve_packet("demo", id(&assessment), "works", PacketLimits::default())
        .unwrap();

    assert_eq!(retrieved["schema"], "EAL/registered-packet/1");
    assert_eq!(retrieved["entry_id"], "demo");
    assert_eq!(retrieved["claim"], "works");
    assert_eq!(retrieved["packet"], assessment["packet"]);
    for key in [
        "assessment_id",
        "assessed_at",
        "status",
        "source_digest",
        "context_fingerprint",
    ] {
        assert_eq!(retrieved[key], assessment[key], "{key}");
    }
    assert_eq!(
        retrieved["method_registry_fingerprint"],
        assessment["packet"]["method_registry_fingerprint"]
    );
    assert_eq!(retrieved["status"], "supported");
    assert_eq!(
        retrieved["packet"]["premise_claims"]["premise"]["status"],
        "supported"
    );
    assert_eq!(
        retrieved["packet"]["claims"]["works"]["prose_verified"],
        false
    );
    assert_eq!(
        retrieved["packet"]["evidence"]["reading"]["observed_at"],
        OBSERVED_AT
    );
    assert_eq!(
        retrieved["packet"]["evidence"]["reading"]["age_seconds"].as_f64(),
        Some(1.0)
    );
    for secret in [
        "PRIVATE_COLLECTOR_PAYLOAD",
        "PRIVATE_SIBLING_STATEMENT",
        "private_claim",
        "private_argument",
        "private_reading",
    ] {
        assert!(!retrieved.to_string().contains(secret), "{secret}");
    }
    assert!(
        knowledge
            .host
            .retrieve_packet("demo", id(&assessment), "premise", PacketLimits::default())
            .is_err()
    );
    assert!(
        knowledge
            .host
            .retrieve_packet(
                "demo",
                id(&assessment),
                "private_claim",
                PacketLimits::default()
            )
            .is_err()
    );
}

#[test]
fn retrieval_requires_a_registered_source_revision_and_the_fixed_context() {
    let workspace = Workspace::new(SOURCE);
    let knowledge = workspace.knowledge(default_registry().clone());
    let assessment = assess(&knowledge);
    assert!(
        knowledge
            .host
            .retrieve_packet("absent", id(&assessment), "works", PacketLimits::default())
            .is_err()
    );
    let unrelated_source =
        SOURCE.replace("The declared check passed", "An unregistered check passed");
    let unrelated = knowledge
        .service
        .reason(
            &unrelated_source,
            &json!({"site": "bench"}),
            None,
            Some(ASSESSED_AT),
        )
        .unwrap();
    assert_ne!(unrelated["source_digest"], assessment["source_digest"]);
    assert!(
        knowledge
            .host
            .retrieve_packet("demo", id(&unrelated), "works", PacketLimits::default())
            .is_err()
    );
    let other_context = knowledge
        .assess(
            "demo",
            "works",
            RegisteredAssessmentOptions {
                context: Some(&json!({"site": "field"})),
                now: Some(ASSESSED_AT),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(other_context["source_digest"], assessment["source_digest"]);
    assert_ne!(
        other_context["context_fingerprint"],
        assessment["context_fingerprint"]
    );
    assert!(
        knowledge
            .host
            .retrieve_packet("demo", id(&other_context), "works", PacketLimits::default())
            .is_err()
    );
}

#[test]
fn a_different_current_method_registry_cannot_reinterpret_an_old_assessment() {
    let workspace = Workspace::new(SOURCE);
    let original = workspace.knowledge(default_registry().clone());
    let assessment = assess(&original);
    // Both registries can evaluate this source, but their contracts have different identities.
    let methods =
        MethodRegistry::new([default_registry().get("structured/1").unwrap().clone()]).unwrap();
    let changed = workspace.knowledge(methods);
    assert_ne!(
        changed.service.method_registry().fingerprint(),
        assessment["packet"]["method_registry_fingerprint"]
    );
    assert!(
        changed
            .host
            .retrieve_packet("demo", id(&assessment), "works", PacketLimits::default())
            .is_err()
    );
    // Retaining a newer catalogue revision must not hide the exact older registered revision.
    assert_eq!(
        original
            .host
            .retrieve_packet("demo", id(&assessment), "works", PacketLimits::default())
            .unwrap()["packet"],
        assessment["packet"]
    );
}

#[test]
fn the_stored_result_survives_when_its_method_is_unavailable_for_projection() {
    let workspace = Workspace::new(SOURCE);
    let original = workspace.knowledge(default_registry().clone());
    let assessment = assess(&original);
    drop(original);

    // Reopen the same store without registering the source again. The
    // assessment still exists, but the host lacks its output contract.
    let missing = workspace.open(MethodRegistry::default());
    assert!(
        missing
            .service
            .method_registry()
            .get("structured/1")
            .is_none()
    );
    assert_eq!(
        missing.explain(id(&assessment), None).unwrap()["assessment_id"],
        id(&assessment)
    );
    let error = missing
        .host
        .retrieve_packet("demo", id(&assessment), "works", PacketLimits::default())
        .unwrap_err();
    assert!(error.contains("method registry differs"), "{error}");
    drop(missing);

    let restored = workspace.open(default_registry().clone());
    let retrieved = restored
        .host
        .retrieve_packet("demo", id(&assessment), "works", PacketLimits::default())
        .unwrap();
    assert_eq!(retrieved["packet"], assessment["packet"]);
    assert_eq!(retrieved["assessed_at"], assessment["assessed_at"]);
}

#[test]
fn historical_retrieval_survives_invalid_source_edits_without_acquisition_or_new_records() {
    let workspace = Workspace::new(SOURCE);
    let knowledge = workspace.knowledge(default_registry().clone());
    let original = assess(&knowledge);
    workspace.write(
        "case.eal",
        &SOURCE.replace("The declared check passed", "The revised check passed"),
    );
    let revised = assess(&knowledge);
    assert_ne!(original["source_digest"], revised["source_digest"]);
    workspace.write("case.eal", "This is no longer valid EAL.");
    std::fs::remove_file(workspace.0.join("observation.json")).unwrap();
    let before = knowledge.service.store().list(None, 100).unwrap().len();
    let revisions = knowledge.catalogue.revisions("demo", 100).unwrap();

    let retrieved = knowledge
        .host
        .retrieve_packet("demo", id(&original), "works", PacketLimits::default())
        .unwrap();

    assert_eq!(retrieved["packet"], original["packet"]);
    assert_eq!(retrieved["assessed_at"], ASSESSED_AT);
    assert_eq!(
        retrieved["packet"]["evidence"]["reading"]["observed_at"],
        OBSERVED_AT
    );
    assert_eq!(
        knowledge.service.store().list(None, 100).unwrap().len(),
        before
    );
    assert_eq!(
        knowledge.catalogue.revisions("demo", 100).unwrap(),
        revisions
    );
}

#[test]
fn blocked_derivations_never_acquire_an_unassessed_childs_identity_or_timestamp() {
    let source = SOURCE.replace(
        "argument observation = [evidence reading]",
        r#"evidence derived {
 kind calculation
 environment lab
 max_age 5
 input {"parent":null}
 bind "/parent" from reading "/ok"
 derive object("result", parent)
 require result
}
argument observation = [evidence reading, derived]"#,
    );
    for missing in [false, true] {
        let workspace = Workspace::new(&source);
        if missing {
            std::fs::remove_file(workspace.0.join("observation.json")).unwrap();
        }
        let knowledge = workspace.knowledge(default_registry().clone());
        let assessment = knowledge
            .assess(
                "demo",
                "works",
                RegisteredAssessmentOptions {
                    now: Some("2040-01-01T00:00:07Z"),
                    ..Default::default()
                },
            )
            .unwrap();
        let packet = &assessment["packet"];
        let child = &packet["evidence"]["derived"];
        assert_eq!(child["status"], "unavailable");
        assert_eq!(
            child["availability_issues"],
            json!(["dependency_unavailable"])
        );
        assert_eq!(child["age_status"], "unknown");
        assert!(child["observation_id"].is_null());
        for field in ["attempted_at", "observed_at", "age_seconds"] {
            assert!(child.get(field).is_none(), "{field}");
        }
        let parent = &packet["evidence"]["reading"];
        if missing {
            assert!(parent["attempted_at"].is_string());
        } else {
            assert_eq!(parent["age_status"], "stale");
            assert_eq!(parent["observed_at"], OBSERVED_AT);
        }
        assert_eq!(
            knowledge
                .host
                .retrieve_packet("demo", id(&assessment), "works", PacketLimits::default())
                .unwrap()["packet"],
            *packet
        );

        // The same collection cannot provide time for a different referenced record.
        let store = knowledge.service.store();
        let mut stored = store.get(id(&assessment), Some("assessment")).unwrap();
        stored["assessment_id"] = json!(id(&assessment));
        let cid = stored["collection_id"].as_str().unwrap();
        let mut collection = store.get(cid, Some("collection")).unwrap();
        collection["collection_id"] = json!(cid);
        assert!(collection["records"]["derived"]["run_id"].is_string());
        let builder = AssessmentPacketBuilder::default();
        let claims = vec!["works".to_owned()];
        stored["evidence"]["reading"]["run_id"] = json!("another-receipt");
        assert!(
            builder
                .build(&stored, Some(&claims), Some(&collection))
                .unwrap_err()
                .contains("Observation ID differs")
        );
        // A matching opaque identifier may be redacted from the packet while
        // its linked timestamp remains usable.
        collection["records"]["reading"]["run_id"] = json!("archive/gauge:17");
        stored["evidence"]["reading"]["run_id"] = json!("archive/gauge:17");
        let opaque = builder
            .build(&stored, Some(&claims), Some(&collection))
            .unwrap();
        assert!(opaque["evidence"]["reading"]["observation_id"].is_null());
        assert_eq!(
            opaque["evidence"]["reading"]["age_status"],
            parent["age_status"]
        );
        for (status, reference) in [
            ("available", None),
            (
                "unavailable",
                Some(collection["records"]["derived"]["run_id"].clone()),
            ),
        ] {
            stored["evidence"]["derived"]["status"] = json!(status);
            if let Some(reference) = reference {
                stored["evidence"]["derived"]["run_id"] = reference;
            }
            assert!(
                builder
                    .build(&stored, Some(&claims), Some(&collection))
                    .is_err()
            );
        }
    }
}

#[test]
fn larger_budgets_recover_statement_and_dependencies_from_the_same_assessment() {
    let statement = format!("The declared check passed. {}", "é".repeat(1900));
    let source = SOURCE.replace("The declared check passed at this bench.", &statement);
    let workspace = Workspace::new(&source);
    let knowledge = workspace.knowledge(default_registry().clone());
    let assessment = assess(&knowledge);
    assert_eq!(
        assessment["packet"]["claims"]["works"]["statement_truncated"],
        true
    );
    assert_eq!(assessment["packet"]["summary_complete"], false);
    let detailed_limits = PacketLimits {
        max_bytes: 64 * 1024,
        max_statement_bytes: 4096,
        ..Default::default()
    };
    let small = knowledge
        .host
        .retrieve_packet(
            "demo",
            id(&assessment),
            "works",
            PacketLimits {
                max_bytes: 4096,
                ..detailed_limits.clone()
            },
        )
        .unwrap();
    assert_eq!(small["packet"]["omitted"]["details"], "packet_byte_limit");
    assert_eq!(small["packet"]["summary_complete"], false);
    assert!(serde_json::to_vec(&small["packet"]).unwrap().len() <= 4096);

    let expanded = knowledge
        .host
        .retrieve_packet("demo", id(&assessment), "works", detailed_limits)
        .unwrap();
    assert_eq!(
        expanded["packet"]["claims"]["works"]["statement"],
        statement
    );
    assert_eq!(expanded["packet"]["summary_complete"], true);
    assert_eq!(
        expanded["packet"]["claims"]["works"]["prose_verified"],
        false
    );
    assert!(expanded["packet"]["arguments"].get("observation").is_some());
    assert!(expanded["packet"]["arguments"].get("result").is_some());
    assert_eq!(expanded["assessment_id"], small["assessment_id"]);
    assert_eq!(expanded["status"], small["status"]);
    assert!(serde_json::to_vec(&expanded["packet"]).unwrap().len() <= 64 * 1024);
}

#[test]
fn invalid_assessment_packet_limits_are_rejected_before_acquisition() {
    let workspace = Workspace::new(SOURCE);
    let knowledge = workspace.knowledge(default_registry().clone());
    let limits = PacketLimits {
        max_bytes: 4095,
        ..Default::default()
    };
    assert!(
        knowledge
            .assess(
                "demo",
                "works",
                RegisteredAssessmentOptions {
                    packet_limits: Some(&limits),
                    now: Some(ASSESSED_AT),
                    ..Default::default()
                },
            )
            .is_err()
    );
    assert!(
        knowledge
            .service
            .store()
            .list(None, 100)
            .unwrap()
            .is_empty()
    );
}

#[path = "common/companion.rs"]
mod companion;

const INDUCTIVE_SOURCE: &str = r#"language "EAL/4"
environment lab {
 require site == "bench"
}
tool reader {
 version "1"
}
evidence sample {
 tool reader
 kind sample
 environment lab
 max_age 60
 require trials == 100
}
reasoning check {
 method "inductive/1"
 rationale "A lower limit above the declared threshold supports the finding."
 TESTS
}
claim works {
 statement "The measured sample passes every registered comparison."
 environment lab
 proposition {
  subject "sample"
  quantity "probability"
  unit "1"
  scope "bench"
  valid_from "2039-01-01T00:00:00Z"
  valid_until "2041-01-01T00:00:00Z"
  query {"confidence":0.95}
  result lower >= 0
 }
}
argument route = [evidence sample] via check => works binding sample
"#;

fn inductive_workspace(source: &str) -> Workspace {
    let workspace = Workspace::new(source);
    let mut observation: Value =
        serde_json::from_slice(&std::fs::read(workspace.0.join("observation.json")).unwrap())
            .unwrap();
    observation["value"] = json!({"successes":2,"trials":100});
    workspace.write("observation.json", &observation.to_string());
    workspace
}

#[test]
fn registered_typed_result_counts_an_unrepresentable_condition_without_disclosing_it() {
    use eal_runtime::model_context::ModelContextBuilder;
    for (condition, compound) in [
        ("lower >= 0", false),
        ("lower >= 0 and lower < 0.93217", true),
    ] {
        let source = INDUCTIVE_SOURCE
            .replace("TESTS", "")
            .replace("result lower >= 0", &format!("result {condition}"));
        let workspace = inductive_workspace(&source);
        let knowledge = workspace.knowledge(default_registry().clone());
        let assessment = assess(&knowledge);
        let retrieved = knowledge
            .host
            .retrieve_packet("demo", id(&assessment), "works", PacketLimits::default())
            .unwrap();
        let context = ModelContextBuilder::new().build(&retrieved).unwrap();
        for view in [&assessment["packet"], &retrieved["packet"], &context] {
            let claim = &view["claims"]["works"];
            assert_eq!(view["complete"], true);
            assert_eq!(claim["status"], "supported");
            assert_eq!(view["summary_complete"], !compound);
            if compound {
                assert_eq!(view["omitted"], json!({"typed_results":1}));
                assert!(claim.get("typed_result").is_none());
                assert!(!view.to_string().contains("0.93217"));
            } else {
                assert_eq!(view["omitted"], json!({}));
                assert_eq!(
                    claim["typed_result"],
                    json!({"path":"lower","operator":">=","expected":0,"unit":"1"})
                );
            }
        }
    }
}

#[test]
fn registered_method_tests_preserve_decidability_and_missing_tail_in_model_context() {
    use eal_runtime::model_context::ModelContextBuilder;
    for (count, last, outcome) in [
        (1, "lower >= 0", "met"),
        (1, "lower / (lower - lower) > 0.8", "unresolved"),
        (15, "lower > 0.8", "not_met"),
        (16, "lower > 0.8", "not_met"),
        (17, "lower > 0.8", "not_met"),
    ] {
        let mut tests = (1..count)
            .map(|n| format!("require lower < {n}\n "))
            .collect::<String>();
        tests.push_str(&format!("require {last}"));
        let workspace = inductive_workspace(&INDUCTIVE_SOURCE.replace("TESTS", &tests));
        let knowledge = workspace.knowledge(default_registry().clone());
        let assessment = assess(&knowledge);
        let retrieved = knowledge
            .host
            .retrieve_packet("demo", id(&assessment), "works", PacketLimits::default())
            .unwrap();
        let context = ModelContextBuilder::new().build(&retrieved).unwrap();
        assert_eq!(
            assessment["status"],
            if outcome == "met" {
                "supported"
            } else {
                "unsupported"
            }
        );
        let mut expected = vec!["met"; count - 1];
        expected.push(outcome);
        for view in [&assessment["packet"], &retrieved["packet"], &context] {
            assert_eq!(view["complete"], true);
            assert_eq!(view["summary_complete"], count <= 16);
            let method = &view["arguments"]["route"]["method_result"];
            assert_eq!(method["require_results"], json!(&expected[..count.min(16)]));
            assert!(method.get("require_holds").is_none());
            if count > 16 {
                assert_eq!(method["require_omitted"], 1);
                assert_eq!(view["omitted"]["method_requirements"], 1);
            } else {
                assert_eq!(view["omitted"], json!({}));
            }
        }
    }
}

#[test]
fn selecting_the_result_retains_the_challenge_to_a_premise_without_any_route() {
    use eal_runtime::model_context::ModelContextBuilder;
    let source = SOURCE.replace(
        "argument observation = [evidence reading] via measured => premise",
        "objection challenge = [evidence reading] -x> claim premise\n\
         argument independent = [evidence reading] via measured => works",
    );
    let workspace = Workspace::new(&source);
    let knowledge = workspace.knowledge(default_registry().clone());
    let assessed = assess(&knowledge);
    let direct = knowledge
        .service
        .packet(id(&assessed), Some("premise"))
        .unwrap();
    let retrieved = knowledge
        .host
        .retrieve_packet("demo", id(&assessed), "works", PacketLimits::default())
        .unwrap();
    let context = ModelContextBuilder::new().build(&retrieved).unwrap();
    assert_eq!(direct["objections"]["challenge"]["status"], "active");
    for view in [&assessed["packet"], &retrieved["packet"], &context] {
        assert_eq!(view["assessment_id"], direct["assessment_id"]);
        assert_eq!(view["claims"]["works"]["status"], "supported");
        assert_eq!(view["premise_claims"]["premise"]["status"], "unsupported");
        assert_eq!(view["objections"], direct["objections"]);
        assert_eq!(view["objections"]["challenge"]["target"], "premise");
        assert_eq!(view["summary_complete"], true);
        assert_eq!(view["omitted"], json!({}));
        assert!(!view.to_string().contains("private_reading"));
    }
}
