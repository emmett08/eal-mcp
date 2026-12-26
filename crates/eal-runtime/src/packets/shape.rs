use eal_core::{ExecutionLimits, ObjectionRole, ReasoningMode};
use serde_json::Value;

pub(crate) fn identifier(value: &Value) -> Result<String, String> {
    let valid = value.as_str().filter(|s| {
        !s.is_empty()
            && s.len() <= 128
            && s.split('.').all(|segment| {
                let mut bytes = segment.bytes();
                bytes
                    .next()
                    .is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
                    && bytes.all(|c| c.is_ascii_alphanumeric() || c == b'_')
            })
    });
    valid.map(str::to_owned).ok_or_else(|| {
        "Assessment packet requires bounded EAL identifiers of at most 128 ASCII characters".into()
    })
}
pub(super) fn state(value: Option<&Value>, allowed: &[&str]) -> Result<String, String> {
    value
        .and_then(Value::as_str)
        .filter(|s| allowed.contains(s))
        .map(str::to_owned)
        .ok_or_else(|| "Assessment packet contains an unknown result status".into())
}
pub(crate) fn valid_mode(mode: &Value, method: &Value) -> bool {
    let required = method.as_str().and_then(ReasoningMode::for_method);
    ReasoningMode::ALL
        .iter()
        .any(|m| mode == m.as_str() && required.is_none_or(|expected| *m == expected))
}

pub(crate) fn valid_role(role: &Value, target_kind: &Value) -> bool {
    ObjectionRole::ALL.iter().any(|r| {
        role == r.as_str()
            && target_kind
                .as_str()
                .is_some_and(|kind| r.target_kinds().contains(&kind))
    })
}

pub(crate) fn digest(value: &Value) -> Option<Value> {
    value
        .as_str()
        .filter(|s| {
            s.len() == 64
                && s.bytes()
                    .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        })
        .map(|s| Value::String(s.into()))
}
pub(crate) fn scalar(value: &Value) -> bool {
    value.is_boolean()
        || value.as_number().is_some_and(|n| {
            let text = n.to_string();
            !text.contains(['.', 'e', 'E']) || n.as_f64().is_some_and(f64::is_finite)
        })
}
pub(crate) fn bounded(value: Option<&Value>) -> Option<Value> {
    value
        .and_then(Value::as_str)
        .filter(|s| {
            if *s == "1" {
                return true;
            }
            let mut bytes = s.bytes();
            s.len() <= 128
                && bytes
                    .next()
                    .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
                && bytes.all(|b| b.is_ascii_alphanumeric() || b"_./:-".contains(&b))
        })
        .map(|s| Value::String(s.into()))
}
/// An empty path identifies a whole authored predicate expression.
pub(crate) fn predicate_path(value: Option<&Value>) -> Option<Value> {
    if value.and_then(Value::as_str) == Some("") {
        Some(Value::String(String::new()))
    } else {
        bounded(value)
    }
}
pub(crate) fn record_identifier(value: &Value) -> Option<Value> {
    value
        .as_str()
        .filter(|s| {
            let mut bytes = s.bytes();
            s.len() <= 128
                && bytes.next().is_some_and(|b| b.is_ascii_alphanumeric())
                && bytes.all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        })
        .map(|s| Value::String(s.into()))
}
pub(super) fn ids(value: Option<&Value>, prefixed: bool) -> Result<Vec<String>, String> {
    let Some(values) = value.and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    values
        .iter()
        .filter_map(|v| {
            if prefixed {
                v.as_str()
                    .and_then(|s| s.strip_prefix("objection:"))
                    .map(|s| identifier(&Value::String(s.into())))
            } else {
                Some(identifier(v))
            }
        })
        .collect()
}
pub(crate) fn host_limits() -> ExecutionLimits {
    ExecutionLimits {
        record_bytes: 64 * 1024 * 1024,
        json_depth: 128,
        json_nodes: 64 * 1024 * 1024,
        ..ExecutionLimits::default()
    }
}

/// Stored records have a separate admission ceiling from per-observation assessment budgets.
/// The walker checks ignored payloads as well, before any recursive clone or serializer.
pub(crate) fn preflight(value: &Value) -> Result<(), String> {
    size(value).map(|_| ())
}

fn walk(item: &Value, depth: usize, nodes: &mut usize, bytes: &mut usize) -> Result<(), String> {
    *nodes += 1;
    if depth > 128 || *nodes > 64 * 1024 * 1024 {
        return Err("Packet input JSON resource limit exceeded".into());
    }
    *bytes += match item {
        Value::Null => 4,
        Value::Bool(v) => {
            if *v {
                4
            } else {
                5
            }
        }
        Value::String(s) => string_size(s)?,
        Value::Number(n) => {
            if !scalar(item) {
                return Err("Packet input JSON numbers must be finite".into());
            }
            n.to_string().len()
        }
        Value::Array(items) => {
            for item in items {
                walk(item, depth + 1, nodes, bytes)?;
            }
            2 + items.len().saturating_sub(1)
        }
        Value::Object(items) => {
            for (key, value) in items {
                *bytes += string_size(key)? + 1;
                walk(value, depth + 1, nodes, bytes)?;
            }
            2 + items.len().saturating_sub(1)
        }
    };
    if *bytes > 64 * 1024 * 1024 {
        return Err("Packet input byte limit exceeded".into());
    }
    Ok(())
}
fn string_size(s: &str) -> Result<usize, String> {
    if s.len() > 64 * 1024 * 1024 {
        return Err("Packet input byte limit exceeded".into());
    }
    Ok(2 + s
        .bytes()
        .map(|b| match b {
            b'"' | b'\\' | b'\x08' | b'\x0c' | b'\n' | b'\r' | b'\t' => 2,
            0..=31 => 6,
            _ => 1,
        })
        .sum::<usize>())
}
pub(super) fn size(value: &Value) -> Result<usize, String> {
    let mut bytes = 0;
    walk(value, 0, &mut 0, &mut bytes)?;
    Ok(bytes)
}
