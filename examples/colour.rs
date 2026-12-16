use inference_connectors::*;
use std::{
    future::Future,
    sync::Arc,
    task::{Context, Poll, Waker},
    time::{Duration, Instant},
};

struct ImmediateOnly;

impl RequestControl for ImmediateOnly {
    fn cancelled(&self) -> BoxFuture<'_, ()> {
        Box::pin(std::future::pending())
    }
    fn sleep_until(&self, _: Instant) -> BoxFuture<'_, ()> {
        Box::pin(std::future::pending())
    }
}

pub fn run() -> String {
    let decision = DecisionId::parse("example.pick_a_colour.v1").unwrap();
    let identity = ProviderIdentity {
        provider_id: "demo".into(),
        model_id: "fixed".into(),
    };
    let mut reg = Registry::new();
    reg.register(Box::new(fake::FakeProvider {
        descriptor: ProviderDescriptor {
            identity: identity.clone(),
            execution: ExecutionLocation::OnDevice,
            availability: Availability::Available,
            supported: vec![decision.clone()],
            capabilities: [("structured_choices".into(), true)].into(),
        },
        output: DecisionOutcome::Chosen {
            choice: ChoiceId("green".into()),
            provider: identity,
        },
    }))
    .unwrap();
    let req = DecisionRequest {
        decision,
        question: "Which colour best matches the sample?".into(),
        choices: Choices::new(
            [("red", "ruby"), ("green", "leaf"), ("blue", "sky")]
                .into_iter()
                .map(|(id, d)| Choice {
                    id: ChoiceId(id.into()),
                    description: d.into(),
                })
                .collect(),
        )
        .unwrap(),
        evidence: vec![EvidenceItem("fresh grass".into())],
        policy: RequestPolicy::new(
            Instant::now() + Duration::from_secs(30),
            Arc::new(ImmediateOnly),
        ),
    };
    // One poll is valid only because the fake provider is immediately ready.
    let mut f = Box::pin(reg.decide("demo", &req));
    match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(Ok(DecisionOutcome::Chosen { choice, .. })) => choice.0,
        _ => panic!("expected ready fake choice"),
    }
}

#[cfg(not(test))]
fn main() {
    println!("{}", run());
}
