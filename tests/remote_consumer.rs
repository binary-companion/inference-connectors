//! An external consumer that touches only library-owned types: no JSON crate,
//! no HTTP crate, no re-exported third-party item.
#![cfg(feature = "remote")]
use futures::executor::block_on;
use inference_connectors::remote::*;
use inference_connectors::*;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

struct Canned(&'static str);
impl Transport for Canned {
    fn send(
        &self,
        request: TransportRequest,
    ) -> BoxFuture<'_, Result<TransportResponse, TransportError>> {
        assert_eq!(request.url, "https://api.example.test/v1/systemone");
        let body = self.0.as_bytes().to_vec();
        Box::pin(async move {
            Ok(TransportResponse {
                status: 200,
                headers: Vec::new(),
                body,
            })
        })
    }
}

struct Quiet;
impl RequestControl for Quiet {
    fn cancelled(&self) -> BoxFuture<'_, ()> {
        Box::pin(std::future::pending())
    }
    fn sleep_until(&self, _: Instant) -> BoxFuture<'_, ()> {
        Box::pin(std::future::pending())
    }
}

#[test]
fn consumer_uses_library_types_only() {
    let choices = Choices::new(
        ["urgent", "later"]
            .map(|id| Choice {
                id: ChoiceId(id.into()),
                description: format!("{id} work"),
            })
            .to_vec(),
    )
    .unwrap();
    let request = DecisionRequest {
        decision: DecisionId::parse("app.triage.v1").unwrap(),
        question: "How soon must this be done?".into(),
        choices,
        evidence: vec![EvidenceItem("Invoice due tomorrow".into())],
        policy: RequestPolicy::new(Instant::now() + Duration::from_secs(30), Arc::new(Quiet)),
    };
    let config = RemoteConfig::new("https://api.example.test/v1/systemone", "jev-latest").unwrap();
    let transport = Arc::new(Canned(
        r#"{"model":"jev-1.14.0","answers":{"decision":{"type":"choice","choice":"urgent"}}}"#,
    ));
    let mut registry = SendRegistry::default();
    registry
        .register(Box::new(RemoteProvider::jev(config, transport)))
        .unwrap();
    assert_eq!(registry.ids().collect::<Vec<_>>(), ["jev"]);
    assert_eq!(
        block_on(registry.decide("jev", &request)),
        Ok(DecisionOutcome::Chosen {
            choice: ChoiceId("urgent".into()),
            provider: ProviderIdentity {
                provider_id: "jev".into(),
                model_id: "jev-latest".into(),
            },
        })
    );
    assert_eq!(
        RemoteConfig::new("https://u:p@h.example.test/", "m"),
        Err(ConfigError::Endpoint)
    );
}
