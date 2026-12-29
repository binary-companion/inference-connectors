//! Protocol-specific synthetic replies and request inspection.
mod anthropic;
mod jev;
mod openai;

pub use anthropic::Anthropic;
pub use jev::Jev;
pub use openai::OpenAi;

use super::recording::Reply;
use inference_connectors::remote::*;
use serde_json::{Value, json};
use std::sync::Arc;

/// A protocol's synthetic fixtures. `fields` is the raw inner JSON of the
/// selector (for example `"choice":"red"`); the fixture wraps it in the
/// protocol's reply envelope.
pub trait Proto {
    const NAME: &'static str;
    /// Whether unknown fields next to the selector are a schema violation.
    const STRICT_SELECTOR: bool;
    fn provider(cfg: RemoteConfig, t: Arc<dyn Transport>) -> RemoteProvider;
    fn wrap(fields: &str, resolved_model: &str) -> Reply;
    /// A reply carrying a refusal marker and an otherwise valid `choice`.
    fn refusal_with_choice(choice: &str) -> Reply;
    fn refusal_only() -> Reply;
    /// A truncated or content-filtered stop whose payload still parses to
    /// `choice`. `None` where the protocol has no such marker.
    fn truncated_but_valid(choice: &str) -> Option<Reply>;
    fn provider_error_in_ok_body() -> Reply;
    fn envelope_extras(choice: &str) -> Reply;
    fn instruction_texts(body: &Value) -> Vec<String>;
    fn evidence_texts(body: &Value) -> Vec<String>;
    fn wire_choice_set(body: &Value) -> Vec<String>;
}

pub fn valid<P: Proto>(choice: &str) -> Reply {
    P::wrap(&format!(r#""choice":{}"#, json!(choice)), "resolved-1")
}

pub(super) fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_string())
        .collect()
}

pub(super) fn schema_choices(schema: &Value) -> Vec<String> {
    assert_eq!(schema["additionalProperties"], json!(false));
    assert_eq!(schema["required"], json!(["choice"]));
    strings(&schema["properties"]["choice"]["enum"])
}

pub(super) fn block_texts(content: &Value) -> Vec<String> {
    content
        .as_array()
        .unwrap()
        .iter()
        .map(|part| part["text"].as_str().unwrap().to_owned())
        .collect()
}
