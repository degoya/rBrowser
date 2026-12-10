//! Small helpers of the tests over the fake.

use rmcp::model::CallToolResult;
use serde_json::Value;

use super::FakeBackend;
use crate::backend::Backend;

/// A tool's answer as `(is_error, the JSON of its first text block)`.
#[must_use]
pub fn answer_json(result: &CallToolResult) -> (bool, Value) {
    let wire = serde_json::to_value(result).unwrap_or(Value::Null);
    let is_error = wire["isError"].as_bool().unwrap_or(false);
    let text = wire["content"][0]["text"].as_str().unwrap_or("null");
    (is_error, serde_json::from_str(text).unwrap_or(Value::Null))
}

/// A server over `fake`.
#[must_use]
pub fn server(fake: &std::sync::Arc<FakeBackend>) -> crate::RbMcpServer {
    let backend: std::sync::Arc<dyn Backend> = fake.clone();
    crate::RbMcpServer::new(backend)
}
