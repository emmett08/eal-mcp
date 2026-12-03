//! Fit already projected evidence to the compact JSON wire budget.
use super::shape::size;
use serde_json::{Map, Value, json};

pub(super) fn fit(mut packet: Value, max_bytes: usize) -> Result<Value, String> {
    if size(&packet)? <= max_bytes {
        return Ok(packet);
    }
    let object = packet.as_object_mut().expect("projected packet");
    let sections = [
        "objections",
        "assumptions",
        "premise_claims",
        "arguments",
        "evidence",
    ]
    .map(|key| (key, object.remove(key).expect("projected section")));
    let claims = object.remove("claims").expect("projected claims");
    let claims = claims.as_object().expect("projected claim map");

    // Reserve the identity, qualifications and navigation for every selected claim.
    let mut selected = Map::new();
    for (id, claim) in claims {
        let mut entry =
            json!({"status": claim["status"], "statement": null, "prose_verified": false});
        if let Some(complete) = claim.get("assessment_complete") {
            entry["assessment_complete"] = complete.clone();
        }
        selected.insert(id.clone(), entry);
    }
    packet["claims"] = Value::Object(selected);
    packet["summary_complete"] = json!(false);
    packet["omitted"]["details"] = json!("packet_byte_limit");
    let Some(mut remaining) = max_bytes.checked_sub(size(&packet)?) else {
        // The original navigation response can still fit at the boundary. No
        // evidence entries may follow if their omission counters are discarded.
        packet["omitted"] = json!({"details": "packet_byte_limit"});
        return if size(&packet)? <= max_bytes {
            Ok(packet)
        } else {
            Err("Requested claims exceed the packet byte limit; request fewer claims".into())
        };
    };

    let selected = packet["claims"]
        .as_object_mut()
        .expect("projected claim map");
    for (id, claim) in claims {
        let mut qualified = selected[id].clone();
        for key in ["active_objections", "undecided_objections"] {
            if claim[key].as_array().is_some_and(|ids| !ids.is_empty()) {
                qualified[key] = claim[key].clone();
            }
        }
        let mut meaning = qualified.clone();
        for key in [
            "statement",
            "prose_verified",
            "statement_truncated",
            "typed_result",
        ] {
            if let Some(value) = claim.get(key) {
                meaning[key] = value.clone();
            }
        }
        if !restore(selected, id, &meaning, &mut remaining)? {
            restore(selected, id, &qualified, &mut remaining)?;
        }
    }
    for (key, section) in sections {
        // Restore whole dependency sections so a retained list of challenges
        // or premises cannot lose a row silently at the byte boundary.
        if !restore(
            packet.as_object_mut().unwrap(),
            key,
            &section,
            &mut remaining,
        )? {
            let count = section.as_object().expect("projected section").len();
            if count > 0 {
                let omitted = packet["omitted"]
                    .as_object_mut()
                    .expect("projected omissions");
                let previous = omitted.get(key).and_then(Value::as_u64).unwrap_or(0);
                if !restore(
                    omitted,
                    key,
                    &json!(previous + count as u64),
                    &mut remaining,
                )? && let Some(stale) = omitted.remove(key)
                {
                    // The old count covers only projection limits. Once the
                    // whole section is dropped it no longer describes the loss.
                    remaining += member_size(key, &stale)?;
                }
            }
        }
    }
    let selected = packet["claims"].as_object_mut().unwrap();
    for (id, claim) in claims {
        restore(selected, id, claim, &mut remaining)?;
    }
    Ok(packet)
}

/// All supplied maps are nonempty, and
/// projection keys are ASCII identifiers without JSON escape characters.
fn member_size(key: &str, value: &Value) -> Result<usize, String> {
    Ok(key.len() + 4 + size(value)?) // comma, quotes and colon
}

fn restore(
    map: &mut Map<String, Value>,
    key: &str,
    value: &Value,
    remaining: &mut usize,
) -> Result<bool, String> {
    let mut allowance = *remaining;
    let needed = member_size(key, value)?;
    if let Some(old) = map.get(key) {
        allowance += member_size(key, old)?;
    }
    if let Some(left) = allowance.checked_sub(needed) {
        map.insert(key.into(), value.clone());
        *remaining = left;
        return Ok(true);
    }
    Ok(false)
}
