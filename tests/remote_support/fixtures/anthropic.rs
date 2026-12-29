//! Anthropic Messages fixtures: one text content block.
use super::{Proto, Reply, block_texts, schema_choices};
use inference_connectors::remote::*;
use serde_json::{Value, json};
use std::sync::Arc;

pub struct Anthropic;
fn anthropic_reply(stop: &str, text: &str, model: &str) -> Reply {
    Reply::ok(
        json!({
            "id": "msg_1", "type": "message", "role": "assistant", "model": model,
            "content": [{"type": "text", "text": text}],
            "stop_reason": stop, "stop_sequence": null,
            "usage": {"input_tokens": 3, "output_tokens": 1},
        })
        .to_string(),
    )
}
impl Proto for Anthropic {
    const NAME: &'static str = "anthropic";
    const STRICT_SELECTOR: bool = true;
    fn provider(cfg: RemoteConfig, t: Arc<dyn Transport>) -> RemoteProvider {
        RemoteProvider::anthropic(cfg, t)
    }
    fn wrap(fields: &str, resolved: &str) -> Reply {
        anthropic_reply("end_turn", &format!("{{{fields}}}"), resolved)
    }
    fn refusal_with_choice(choice: &str) -> Reply {
        anthropic_reply(
            "refusal",
            &json!({"choice": choice}).to_string(),
            "claude-resolved",
        )
    }
    fn refusal_only() -> Reply {
        anthropic_reply("refusal", "", "claude-resolved")
    }
    fn truncated_but_valid(choice: &str) -> Option<Reply> {
        Some(anthropic_reply(
            "max_tokens",
            &json!({"choice": choice}).to_string(),
            "claude-resolved",
        ))
    }
    fn provider_error_in_ok_body() -> Reply {
        Reply::ok(r#"{"type":"error","error":{"type":"overloaded_error","message":"x"}}"#)
    }
    fn envelope_extras(choice: &str) -> Reply {
        Reply::ok(
            json!({
                "id": "m", "type": "message", "role": "assistant", "model": "claude-resolved",
                "content": [{"type": "text", "text": json!({"choice": choice}).to_string(), "citations": null}],
                "stop_reason": "end_turn", "container": null, "future_field": {"a": 1},
                "usage": {"input_tokens": 1, "output_tokens": 1, "service_tier": "standard"},
            })
            .to_string(),
        )
    }
    fn instruction_texts(body: &Value) -> Vec<String> {
        vec![body["system"].as_str().unwrap().to_string()]
    }
    fn evidence_texts(body: &Value) -> Vec<String> {
        assert_eq!(body["messages"].as_array().unwrap().len(), 1);
        assert_eq!(body["messages"][0]["role"], json!("user"));
        block_texts(&body["messages"][0]["content"])
    }
    fn wire_choice_set(body: &Value) -> Vec<String> {
        let f = &body["output_config"]["format"];
        assert_eq!(f["type"], json!("json_schema"));
        schema_choices(&f["schema"])
    }
}
