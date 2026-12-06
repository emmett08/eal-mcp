//! Shared encoding limits for retained records and operator reports.
use eal_core::ExecutionLimits;
use serde_json::Value;

/// Bound the wire representation before allocating the canonical encoding.
/// The canonical encoder checks depth and node count. Its numeric formatting
/// can differ from the wire representation, so check its byte count too.
pub(crate) fn bounded_json_bytes(
    payload: &Value,
    limits: &ExecutionLimits,
    error: &'static str,
) -> Result<Vec<u8>, String> {
    struct Counter {
        error: &'static str,
        remaining: usize,
    }
    impl std::io::Write for Counter {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            if bytes.len() > self.remaining {
                return Err(std::io::Error::other(self.error));
            }
            self.remaining -= bytes.len();
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    serde_json::to_writer(
        Counter {
            remaining: limits.record_bytes,
            error,
        },
        payload,
    )
    .map_err(|e| e.to_string())?;
    let compact = eal_core::canonical::canonical_json_bytes(payload, limits)?;
    if compact.len() > limits.record_bytes {
        return Err(error.into());
    }
    Ok(compact)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn both_encodings_must_fit_and_the_canonical_traversal_must_finish() {
        let value = json!(1e-7);
        let mut limits = ExecutionLimits::default();
        let bytes = bounded_json_bytes(&value, &limits, "too large").unwrap();
        assert!(value.to_string().len() < bytes.len());
        limits.record_bytes = value.to_string().len();
        assert_eq!(
            bounded_json_bytes(&value, &limits, "too large").unwrap_err(),
            "too large"
        );
        limits.record_bytes = bytes.len();
        assert_eq!(
            bounded_json_bytes(&value, &limits, "too large").unwrap(),
            bytes
        );
        limits.record_bytes = 100;
        limits.json_nodes = 1;
        assert!(bounded_json_bytes(&json!([true]), &limits, "too large").is_err());
    }
}
