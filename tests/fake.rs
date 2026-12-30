#![cfg(feature = "fake")]
use inference_connectors::*;
mod support;
use support::*;

verdict_tests!(answer);

fn answer(r: &DecisionRequest, out: DecisionOutcome) -> DecisionOutcome {
    let mut reg = SendRegistry::default();
    reg.register(Box::new(fake::FakeProvider {
        descriptor: descriptor("p"),
        output: out,
    }))
    .unwrap();
    futures::executor::block_on(reg.decide("p", r)).unwrap()
}
#[test]
fn fake_preflight() {
    assert_eq!(options(&["a", "a"]).err(), Some(RequestError::Choices));
    let mut r = request();
    assert_eq!(
        r.choices.items()[1].description,
        format!("green: {}", "🟢".repeat(4096))
    );
    assert_eq!(answer(&r, choose("p", "blue")), choose("p", "blue"));
    r.policy.deadline = std::time::Instant::now();
    assert_eq!(
        answer(&r, choose("p", "red")),
        failure(FailureReason::TimedOut, Some("p"))
    );
}
