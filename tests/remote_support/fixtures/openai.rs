//! OpenAI Responses fixtures: reasoning item plus one message.
use super::{Proto, Reply, block_texts, schema_choices};
use inference_connectors::remote::*;
use serde_json::{Value, json};
use std::sync::Arc;

pub struct OpenAi;
fn openai_reply(status: &str, extra: Value, parts: Value, model: &str) -> Reply {
    let mut v = json!({
        "id": "resp_1", "object": "response", "status": status, "model": model,
        "output": [
            {"type": "reasoning", "id": "rs_1", "summary": []},
            {"type": "message", "role": "assistant", "content": parts},
        ],
        "usage": {"input_tokens": 3, "output_tokens": 1},
    });
    for (k, x) in extra.as_object().unwrap() {
        v[k] = x.clone();
    }
    Reply::ok(v.to_string())
}
impl Proto for OpenAi {
    const NAME: &'static str = "openai";
    const STRICT_SELECTOR: bool = true;
    fn provider(cfg: RemoteConfig, t: Arc<dyn Transport>) -> RemoteProvider {
        RemoteProvider::openai(cfg, t)
    }
    fn wrap(fields: &str, resolved: &str) -> Reply {
        let text = format!("{{{fields}}}");
        openai_reply(
            "completed",
            json!({}),
            json!([{"type": "output_text", "text": text, "annotations": []}]),
            resolved,
        )
    }
    fn refusal_with_choice(choice: &str) -> Reply {
        openai_reply(
            "completed",
            json!({}),
            json!([
                {"type": "output_text", "text": json!({"choice": choice}).to_string()},
                {"type": "refusal", "refusal": "I can't help with that."},
            ]),
            "gpt-resolved",
        )
    }
    fn refusal_only() -> Reply {
        openai_reply(
            "completed",
            json!({}),
            json!([{"type": "refusal", "refusal": "I can't help with that."}]),
            "gpt-resolved",
        )
    }
    fn truncated_but_valid(choice: &str) -> Option<Reply> {
        Some(openai_reply(
            "incomplete",
            json!({"incomplete_details": {"reason": "max_output_tokens"}}),
            json!([{"type": "output_text", "text": json!({"choice": choice}).to_string()}]),
            "gpt-resolved",
        ))
    }
    fn provider_error_in_ok_body() -> Reply {
        Reply::ok(
            r#"{"id":"r","status":"failed","error":{"code":"server_error","message":"x"},"output":[]}"#,
        )
    }
    fn envelope_extras(choice: &str) -> Reply {
        openai_reply(
            "completed",
            json!({"metadata": {"k": "v"}, "service_tier": "default", "future_field": [1]}),
            json!([{"type": "output_text", "text": json!({"choice": choice}).to_string(), "logprobs": []}]),
            "gpt-resolved",
        )
    }
    fn instruction_texts(body: &Value) -> Vec<String> {
        vec![body["instructions"].as_str().unwrap().to_string()]
    }
    fn evidence_texts(body: &Value) -> Vec<String> {
        block_texts(&body["input"][0]["content"])
    }
    fn wire_choice_set(body: &Value) -> Vec<String> {
        let f = &body["text"]["format"];
        assert_eq!(f["strict"], json!(true));
        schema_choices(&f["schema"])
    }
}
