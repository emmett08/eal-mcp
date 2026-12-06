//! Persistent official-SDK MCP execution with task-bound proposal admission.
mod discovery;
mod handoff;
use crate::contract::{
    Catalogue, CompletionGuard, Generator, HostState, RunOptions, Session, SessionConfig,
    SessionError,
};
use crate::policy::{self, Action, advice};
use anyhow::{Context, Result, anyhow, bail};
use discovery::Discovery;
use eal_mcp_client::{
    client::{self, ClientTarget, McpClient, StdioTarget},
    schema,
};
pub use handoff::failed_discovery_run;
use rmcp::model::{CallToolRequestParams, CallToolResponse, PaginatedRequestParams};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    time::{Duration, Instant},
};

pub struct NativeSession {
    client: McpClient,
    pub tools: Catalogue,
    validators: BTreeMap<String, jsonschema::Validator>,
    timeout: Duration,
    max_result_bytes: usize,
    terminal: bool,
    dispatched: usize,
    pub initialization: Value,
    pub discovery_pages: usize,
}
impl NativeSession {
    /// Number of tool requests dispatched, including any with uncertain outcomes.
    pub fn dispatch_count(&self) -> usize {
        self.dispatched
    }

    pub async fn connect(config: SessionConfig) -> Result<Self> {
        if config.timeout.is_zero() || config.timeout > Duration::from_secs(3600) {
            bail!("timeout must be positive and at most 3600 seconds");
        }
        if !(1..=16 * 1024 * 1024).contains(&config.max_result_bytes) {
            bail!("result byte bound must be between 1 and 16 MiB");
        }
        let executable = config
            .executable
            .canonicalize()
            .context("resolve the native executable")?;
        let workspace = config
            .workspace
            .canonicalize()
            .context("resolve the operator workspace")?;
        if !executable.is_file() || !workspace.is_dir() {
            bail!("executable must be a file and workspace a directory");
        }
        let mut arguments = vec![
            "--workspace".into(),
            workspace
                .to_str()
                .ok_or_else(|| anyhow!("workspace requires UTF-8"))?
                .into(),
            "--transport".into(),
            "stdio".into(),
        ];
        if let Some(registry) = config.registry {
            let path = registry
                .canonicalize()
                .context("resolve the tool registry")?;
            if !path.is_file() {
                bail!("registry must be an existing file");
            }
            arguments.extend([
                "--registry".into(),
                path.to_str()
                    .ok_or_else(|| anyhow!("registry requires UTF-8"))?
                    .into(),
            ]);
        }
        arguments.extend([
            "--exposure".into(),
            if config.known_entries.is_empty() {
                "operator"
            } else {
                "registered"
            }
            .into(),
        ]);
        let mut known = BTreeSet::new();
        for entry in config.known_entries {
            if entry.is_empty() || !known.insert(entry.clone()) {
                bail!("known entries must be distinct nonempty identifiers");
            }
            arguments.extend(["--known-entry".into(), entry]);
        }
        let mut environment: BTreeMap<String, String> = [
            "PATH",
            "HOME",
            "USER",
            "LOGNAME",
            "TMPDIR",
            "TMP",
            "TEMP",
            "LANG",
            "LC_ALL",
            "SYSTEMROOT",
            "WINDIR",
        ]
        .into_iter()
        .filter_map(|key| std::env::var(key).ok().map(|value| (key.to_owned(), value)))
        .collect();
        environment.extend(
            config
                .environment
                .into_iter()
                .filter(|(key, _)| !key.starts_with("EAL_MCP_")),
        );
        let deadline = Instant::now()
            .checked_add(config.timeout)
            .ok_or_else(|| anyhow!("timeout exceeds clock bounds"))?;
        let client = client::connect(
            ClientTarget::Stdio(StdioTarget {
                command: executable,
                arguments,
                environment,
                cwd: Some(workspace),
            }),
            deadline,
        )
        .await
        .map_err(|error| anyhow!(error))?;
        let discovery = tokio::time::timeout_at(
            tokio::time::Instant::from_std(deadline),
            Self::discover(&client),
        )
        .await;
        let (tools, validators, discovery_pages) = match discovery {
            Ok(Ok(value)) => value,
            result => {
                let mut client = client;
                let _ = client.close().await;
                return Err(anyhow!(match result {
                    Ok(Err(error)) => error.to_string(),
                    _ => "MCP discovery exceeded its deadline".into(),
                }));
            }
        };
        let initialization = client
            .peer_info()
            .map(serde_json::to_value)
            .transpose()?
            .unwrap_or(Value::Null);
        Ok(Self {
            client,
            tools,
            validators,
            timeout: config.timeout,
            max_result_bytes: config.max_result_bytes,
            terminal: false,
            dispatched: 0,
            initialization,
            discovery_pages,
        })
    }
    async fn discover(
        client: &McpClient,
    ) -> Result<(Catalogue, BTreeMap<String, jsonschema::Validator>, usize)> {
        let mut tools = Catalogue::new();
        let mut validators = BTreeMap::new();
        let mut cursor = None;
        let mut seen = BTreeSet::new();
        let mut bytes = 0usize;
        let mut pages = 0usize;
        loop {
            if pages >= 32 {
                bail!("unbounded MCP catalogue pagination");
            }
            let mut params = PaginatedRequestParams::default();
            params.cursor = cursor;
            let page = client.list_tools(Some(params)).await?;
            pages += 1;
            bytes = bytes.saturating_add(serde_json::to_vec(&page)?.len());
            if bytes > 4 * 1024 * 1024 || tools.len() + page.tools.len() > 4096 {
                bail!("MCP catalogue exceeds configured bounds");
            }
            for tool in page.tools {
                let name = tool.name.to_string();
                if tools.contains_key(&name) {
                    bail!("duplicate discovered MCP tool");
                }
                let value = serde_json::to_value(tool)?;
                let validator =
                    schema::compile_schema(&value["inputSchema"]).map_err(|e| anyhow!(e))?;
                validators.insert(name.clone(), validator);
                tools.insert(name, value);
            }
            match page.next_cursor {
                Some(next) => {
                    if !seen.insert(next.clone()) {
                        bail!("unbounded MCP catalogue pagination");
                    }
                    cursor = Some(next);
                }
                None => break,
            }
        }
        Ok((tools, validators, pages))
    }
    pub async fn close(&mut self) -> Result<()> {
        self.terminal = true;
        self.client.close().await.map_err(|error| anyhow!(error))
    }
    pub async fn call(
        &mut self,
        name: &str,
        arguments: &Value,
    ) -> std::result::Result<Value, SessionError> {
        <Self as Session>::call(self, name, arguments).await
    }
}

/// Preserve integer-token requirements beyond JSON Schema's mathematical integer type.
pub fn validate_integer_tokens(arguments: &Value) -> Result<()> {
    fn integer(value: &Value) -> bool {
        value.as_number().is_some_and(|n| {
            let text = n.as_str();
            !text.contains(['.', 'e', 'E'])
        })
    }
    for key in ["limit", "offset", "max_suggestions"] {
        if let Some(value) = arguments.get(key)
            && !integer(value)
        {
            bail!("{key} requires an integer token");
        }
    }
    if let Some(limits) = arguments.get("packet_limits").and_then(Value::as_object) {
        for (key, value) in limits {
            if !integer(value) {
                bail!("packet_limits.{key} requires an integer token");
            }
        }
    }
    Ok(())
}
impl Session for NativeSession {
    fn dispatched_tool_calls(&self) -> Option<usize> {
        Some(self.dispatched)
    }
    fn tools(&self) -> &Catalogue {
        &self.tools
    }
    async fn call(
        &mut self,
        name: &str,
        arguments: &Value,
    ) -> std::result::Result<Value, SessionError> {
        if self.terminal {
            return Err(SessionError::Transport(
                "MCP transport is closed; reopen explicitly".into(),
            ));
        }
        let validator = self.validators.get(name).ok_or_else(|| {
            SessionError::Admission(format!("tool is unavailable in this exposure: {name}"))
        })?;
        schema::validate(arguments, validator).map_err(SessionError::Admission)?;
        validate_integer_tokens(arguments)
            .map_err(|error| SessionError::Admission(error.to_string()))?;
        let arguments = arguments
            .as_object()
            .ok_or_else(|| SessionError::Admission("tool arguments must be an object".into()))?
            .clone();
        self.dispatched += 1;
        let operation = self
            .client
            .call_tool_once(CallToolRequestParams::new(name.to_owned()).with_arguments(arguments));
        let result = tokio::time::timeout(self.timeout, operation).await;
        let value = match result {
            Ok(Ok(CallToolResponse::Complete(result))) => serde_json::to_value(result)
                .map_err(|error| SessionError::Transport(error.to_string()))?,
            other => {
                self.terminal = true;
                let _ = self.client.close().await;
                let message = match other {
                    Ok(Err(error)) => error.to_string(),
                    Ok(Ok(_)) => "unsupported interactive or deferred MCP result".into(),
                    Err(_) => "MCP call exceeded its deadline".into(),
                };
                return Err(SessionError::Transport(message));
            }
        };
        if serde_json::to_vec(&value)
            .map_err(|error| SessionError::Transport(error.to_string()))?
            .len()
            > self.max_result_bytes
        {
            self.terminal = true;
            let _ = self.client.close().await;
            return Err(SessionError::Transport(
                "MCP result exceeds the configured retained-result bound".into(),
            ));
        }
        Ok(value)
    }
}

/// Explicit operator scope for observational workflows. Native EAL reasoning
/// without a collection remains legal and available when this mode is off.
pub fn evidence_guidance_rule() -> Value {
    json!({"schema":"eal.evidence-guided-catalogue/1", "scope":"observational workflows",
        "schema_required_retained_ids":["collection_id","assessment_id"],
        "additional_operator_prerequisite":{"eal_reason":"collection_id"},
        "retained_id_requirement":"nonempty authoritative host-state string",
        "recomputed":"before every model step", "arguments_rewritten":false,
        "native_schema_changed":false, "task_kind_used":false})
}

/// Apply operator catalogue scope to model calls and host discovery reviews.
pub fn evidence_guided_catalogue(tools: &Catalogue, state: &HostState) -> Catalogue {
    let retained = |key: &str| {
        state
            .get(key)
            .and_then(Value::as_str)
            .is_some_and(|id| !id.is_empty())
    };
    tools
        .iter()
        .filter(|(name, tool)| {
            if name.as_str() == "eal_reason" && !retained("collection_id") {
                return false;
            }
            let required = tool
                .get("inputSchema")
                .and_then(|schema| schema.get("required"))
                .and_then(Value::as_array);
            ["collection_id", "assessment_id"].iter().all(|key| {
                !required
                    .is_some_and(|fields| fields.iter().any(|field| field.as_str() == Some(*key)))
                    || retained(key)
            })
        })
        .map(|(name, tool)| (name.clone(), tool.clone()))
        .collect()
}

pub async fn run_policy<S: Session, G: Generator>(
    session: &mut S,
    task: &Value,
    generator: &mut G,
    options: &RunOptions,
) -> Result<Value> {
    if !(1..=32).contains(&options.max_steps) {
        bail!("max_steps must be between 1 and 32");
    }
    if !(1..=4096).contains(&options.max_new_tokens) {
        bail!("max_new_tokens must be between 1 and 4096");
    }
    let mut state: HostState = match &options.state {
        Some(state) => state.clone(),
        None => task
            .get("state")
            .and_then(Value::as_object)
            .cloned()
            .ok_or_else(|| anyhow!("task requires host state object"))?,
    };
    let review_required = match task.get("requires_discovery_review") {
        None => false,
        Some(flag) => flag
            .as_bool()
            .ok_or_else(|| anyhow!("requires_discovery_review must be boolean"))?,
    };
    let allow_retry = match task.get("allow_discovery_retry") {
        None => false,
        Some(flag) => flag
            .as_bool()
            .ok_or_else(|| anyhow!("allow_discovery_retry must be boolean"))?,
    };
    if allow_retry && !review_required {
        bail!("allow_discovery_retry requires discovery review");
    }
    let mut discovery = review_required
        .then(|| Discovery::new(&state, allow_retry))
        .transpose()?;
    let mut tools = session.tools().clone();
    if let Some(allowed) = task.get("allowed_tools") {
        let allowed = allowed
            .as_array()
            .ok_or_else(|| anyhow!("allowed_tools must list unique discovered tool names"))?;
        let mut selected = Catalogue::new();
        for name in allowed {
            let name = name
                .as_str()
                .ok_or_else(|| anyhow!("allowed_tools must list unique discovered tool names"))?;
            if selected.contains_key(name) {
                bail!("allowed_tools must list unique discovered tool names");
            }
            selected.insert(
                name.to_owned(),
                tools.get(name).cloned().ok_or_else(|| {
                    anyhow!("allowed_tools must list unique discovered tool names")
                })?,
            );
        }
        tools = selected;
    } else {
        // Expose advice by explicit request. Preserve existing prompts and
        // their context budgets when the native catalogue gains this tool.
        tools.remove(advice::TOOL);
    }
    let started = Instant::now();
    let dispatches_before = session.dispatched_tool_calls();
    let mut uncertain_dispatches = 0usize;
    let mut history = Vec::new();
    let mut attempts = Vec::new();
    let mut calls = Vec::new();
    let mut completed_calls = BTreeSet::new();
    let mut stop = "step_limit".to_owned();
    let mut fresh_assessment = None;
    // Ordinary tasks may explicitly start from a retained assessment. Once
    // collection or reasoning is attempted, even an error supersedes that
    // input for advice. Historical lookups may still use the old identifier.
    let mut ordinary_identity = state
        .get("assessment_id")
        .map(|id| json!({"assessment_id":id}));
    let mut model_report = None;
    let mut refused_finish = false;
    let mut last: Option<Value> = None;
    let mut input_tokens = 0usize;
    let mut output_tokens = 0usize;
    for _ in 0..options.max_steps {
        let scoped = options
            .evidence_guided
            .then(|| evidence_guided_catalogue(&tools, &state));
        let visible_tools = scoped.as_ref().unwrap_or(&tools);
        let messages =
            policy::messages_for_variant(task, visible_tools, &state, &history, options.prompt)?;
        let generation = match generator.generate(&messages, options.max_new_tokens) {
            Ok(generation) => generation,
            Err(error) => {
                let mut attempt = json!({"error":error.to_string(),"error_type":"generation"});
                if options.evidence_guided {
                    attempt["visible_tools"] = json!(visible_tools.keys().collect::<Vec<_>>());
                }
                attempts.push(attempt);
                stop = "generation_error".into();
                break;
            }
        };
        input_tokens += generation.input_tokens;
        output_tokens += generation.output_tokens;
        let mut attempt = json!({"text":generation.text,"generation":generation.trace_metadata()});
        if options.evidence_guided {
            attempt["visible_tools"] = json!(visible_tools.keys().collect::<Vec<_>>());
        }
        let action = if review_required {
            policy::decode_discovery_action(&generation.text, visible_tools, &state)
        } else {
            policy::decode_action(&generation.text, visible_tools, &state)
        };
        let proposes_finish = review_required && matches!(&action, Ok(Action::Finish { .. }));
        // An early finish can spend this step on the required read-only review.
        // Keep the original proposal and use the same catalogue, task bindings,
        // duplicate suppression and transport handling as an explicit request.
        let action = match action {
            Ok(Action::Finish { proposal })
                if discovery.as_ref().is_some_and(Discovery::awaiting_review)
                    && visible_tools.contains_key("eal_review_discovery") =>
            {
                attempt["action"] = proposal;
                let request = json!({"tool":"eal_review_discovery","arguments":{
                    "source":{"$state":"source"}, "claim":{"$state":"claim"},
                    "assessment_id":{"$state":"assessment_id"},
                    "required_evidence":{"$state":"required_evidence"}
                }});
                attempt["host_action"] = request.clone();
                policy::decode_discovery_action(&request.to_string(), visible_tools, &state)
            }
            other => other,
        };
        let admission_error = match action {
            Err(error) => Some(error.to_string()),
            Ok(Action::Finish { proposal }) => {
                attempt["action"] = proposal;
                let succeeded = last.as_ref().is_some_and(|last| {
                    last.get("host_error").is_none()
                        && !last["response"]
                            .get("isError")
                            .and_then(Value::as_bool)
                            .unwrap_or(false)
                });
                if !succeeded {
                    Some("finish requires a completed successful tool result".into())
                } else if !review_required
                    && options.completion_guard == CompletionGuard::AssessmentRequested
                    && task.get("requires_assessment").and_then(Value::as_bool) == Some(true)
                    && fresh_assessment.is_none()
                {
                    Some("the requested assessment is incomplete; use the retained collection_id for reasoning".into())
                } else if discovery.as_ref().is_some_and(|d| d.accepted.is_none()) {
                    // Keep the outstanding checks visible across repeated refusals.
                    if let Some(feedback) =
                        discovery.as_ref().and_then(|d| d.review_feedback.as_ref())
                    {
                        history.retain(|item| item != feedback);
                        history.push(feedback.clone());
                    }
                    Some("finish requires eal_review_discovery for the latest assessment with complete computation and covered evidence. Resolve open checks or describe the blocker".into())
                } else {
                    stop = "finished".into();
                    attempts.push(attempt);
                    break;
                }
            }
            Ok(Action::Stop { proposal, reason }) => {
                if review_required {
                    model_report = Some(proposal.clone());
                }
                attempt["action"] = proposal;
                stop = reason;
                attempts.push(attempt);
                break;
            }
            Ok(Action::Call {
                proposal,
                tool,
                arguments,
            }) => {
                let host_review = attempt.get("host_action").is_some();
                if !host_review {
                    attempt["action"] = proposal;
                }
                let mut call_identity = json!({"tool":tool,"arguments":arguments});
                if review_required {
                    Discovery::normalise_call(&tool, &mut call_identity["arguments"]);
                }
                let identity = serde_json::to_string(&if options.canonical_call_identity
                    || review_required
                {
                    canonical_value(&call_identity)
                } else {
                    call_identity
                })?;
                if let Some(error) = discovery
                    .as_ref()
                    .and_then(|d| d.admission_error(&tool, &arguments, &state))
                {
                    Some(error)
                } else if discovery.is_none()
                    && tool == advice::TOOL
                    && ordinary_identity
                        .as_ref()
                        .and_then(|i| i.get("assessment_id"))
                        != arguments.get("assessment_id")
                {
                    Some("Obtain another assessment before requesting revision advice".into())
                } else if completed_calls.contains(&identity)
                    && !discovery
                        .as_ref()
                        .is_some_and(|d| d.permits_repeat(&identity))
                {
                    Some("identical call already completed; use its retained result".into())
                } else {
                    let tick = Instant::now();
                    match session.call(&tool, &arguments).await {
                        Ok(reply) => {
                            let mut call = json!({"tool":tool,"arguments":arguments,"response":reply,"elapsed_seconds":tick.elapsed().as_secs_f64()});
                            if host_review {
                                call["initiated_by"] = json!("host");
                            }
                            let result = policy::result_value(&reply);
                            let mut summary = policy::summary(&reply, &tool);
                            if tool == advice::TOOL && reply["isError"] != true {
                                let current = match &discovery {
                                    Some(d) => d.assessment.as_ref(),
                                    None => ordinary_identity.as_ref(),
                                };
                                if let Some(report) = result.filter(|v| {
                                    summary["is_error"] == false
                                        && current.is_some_and(|identity| {
                                            advice::matches_request(&arguments, v, identity)
                                        })
                                }) {
                                    summary["collection_relation"] =
                                        json!(advice::collection_relation(report, &state));
                                    if let Some(discovery) = &mut discovery {
                                        discovery.advice_call = Some(calls.len());
                                    }
                                } else {
                                    summary = advice::invalid();
                                    call["host_error"] = summary["error"].clone();
                                }
                            }
                            let assesses = matches!(
                                tool.as_str(),
                                "eal_reason" | "eal_execute" | "eal_assess_known"
                            );
                            if discovery::acquires(&tool) || assesses {
                                history.retain(|item| item["tool"] != advice::TOOL);
                                ordinary_identity = None;
                            }
                            if let Some(discovery) = &mut discovery {
                                if discovery::acquires(&tool) || tool == "eal_reason" {
                                    // Earlier replies stay in the trace. A superseded
                                    // finish permission must leave the next prompt.
                                    history.retain(|item| item["tool"] != "eal_review_discovery");
                                }
                                discovery.record(&tool, &identity, result, &mut state);
                                if tool == "eal_review_discovery" {
                                    discovery.record_review(
                                        calls.len(),
                                        &arguments,
                                        result,
                                        &state,
                                        &mut summary,
                                    );
                                }
                                if discovery::acquires(&tool) {
                                    summary["retry_available"] =
                                        json!(discovery.permits_repeat(&identity));
                                }
                            } else if tool != advice::TOOL {
                                let returned_ids = policy::result_ids(result);
                                if returned_ids.contains_key("collection_id")
                                    && discovery::acquires(&tool)
                                {
                                    fresh_assessment = None;
                                }
                                if assesses && let Some(id) = returned_ids.get("assessment_id") {
                                    fresh_assessment = Some(id.clone());
                                    ordinary_identity = result.and_then(|v| {
                                        let assessment = if tool == "eal_execute" {
                                            &v["assessment"]
                                        } else {
                                            v
                                        };
                                        Discovery::assessment_identity(assessment, &state)
                                    });
                                }
                                // Even a lookup can change ordinary task identifiers.
                                // Never retain a comparison against the previous state.
                                if returned_ids.iter().any(|(k, v)| state.get(k) != Some(v)) {
                                    history.retain(|item| item["tool"] != advice::TOOL);
                                }
                                state.extend(returned_ids);
                            }
                            completed_calls.insert(identity);
                            history.push(summary);
                            calls.push(call.clone());
                            last = Some(call);
                            None
                        }
                        Err(SessionError::Admission(error)) => Some(error),
                        Err(SessionError::Transport(error)) => {
                            if let Some(discovery) = &mut discovery {
                                discovery.record(&tool, &identity, None, &mut state);
                            }
                            uncertain_dispatches += 1;
                            if review_required {
                                attempt["uncertain_tool"] = json!(tool);
                            }
                            attempt["error"] = error.into();
                            stop = "transport_error".into();
                            attempts.push(attempt);
                            break;
                        }
                    }
                }
            }
        };
        let refused = proposes_finish && admission_error.is_some();
        if let Some(error) = admission_error {
            attempt["error"] = error.clone().into();
            history.push(json!({"admission_error":error}));
        }
        attempts.push(attempt);
        // A permitted finish already returned above. One refusal gives the
        // model a turn to change its proposal after seeing the explanation.
        if refused && refused_finish {
            stop = "stalled".into();
            break;
        }
        refused_finish = refused;
    }
    let state_ids: HostState = state
        .iter()
        .filter(|(key, _)| key.ends_with("_id"))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let mut report = json!({"schema":"eal.tool-use-run/1","task_id":task.get("id"),"allowed_tools":tools.keys().collect::<Vec<_>>(),
        "stop":stop,"attempts":attempts,"calls":calls,"state_ids":state_ids,
        "last_result":last.as_ref().map(|last| &last["response"]),"elapsed_seconds":started.elapsed().as_secs_f64(),
        "input_tokens":input_tokens,"output_tokens":output_tokens,
        "tool_dispatches":session.dispatched_tool_calls().zip(dispatches_before).map(|(a,b)|a.saturating_sub(b)),"uncertain_tool_call_attempts":uncertain_dispatches,
        "host_variant":{"prompt":options.prompt,"completion_guard":options.completion_guard,"canonical_call_identity":options.canonical_call_identity}});
    if let Some(discovery) = discovery {
        report["host_variant"]["requires_discovery_review"] = json!(true);
        report["host_variant"]["canonical_call_identity"] = json!(true);
        report["host_variant"]["allow_discovery_retry"] = json!(allow_retry);
        if let Some(feedback) = &discovery.review_feedback {
            report["review_summary"] = feedback.clone();
        }
        if stop == "finished" {
            report["accepted_review"] = json!(discovery.accepted);
        } else {
            report["handoff"] = handoff::build(task, &state, &report, &discovery, model_report);
        }
    }
    if options.evidence_guided {
        report["host_variant"]["evidence_guided"] = evidence_guidance_rule();
        report["discovered_catalogue"] = serde_json::to_value(session.tools())?;
    }
    Ok(report)
}

/// Canonicalisation is used for call identity only, never for source or argument transport.
fn canonical_value(value: &Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(key, value)| (key.clone(), canonical_value(value)))
                .collect::<BTreeMap<_, _>>()
                .into_iter()
                .collect(),
        ),
        Value::Array(array) => Value::Array(array.iter().map(canonical_value).collect()),
        _ => value.clone(),
    }
}
