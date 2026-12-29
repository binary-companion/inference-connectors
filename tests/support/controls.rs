use crate::support::request;
use futures::{FutureExt, channel::oneshot, future::Shared};
use inference_connectors::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering::SeqCst},
};
use std::time::Instant;
type Signal = Shared<oneshot::Receiver<()>>;
struct Signals {
    cancel: Signal,
    timer: Signal,
    expected: Instant,
}
impl RequestControl for Signals {
    fn cancelled(&self) -> BoxFuture<'_, ()> {
        let rx = self.cancel.clone();
        Box::pin(async move { rx.await.unwrap() })
    }
    fn sleep_until(&self, d: Instant) -> BoxFuture<'_, ()> {
        assert_eq!(d, self.expected);
        let rx = self.timer.clone();
        Box::pin(async move { rx.await.unwrap() })
    }
}
pub fn controlled() -> (DecisionRequest, oneshot::Sender<()>, oneshot::Sender<()>) {
    let mut r = request();
    let (cancel, c) = oneshot::channel();
    let (timer, t) = oneshot::channel();
    r.policy.control = Arc::new(Signals {
        cancel: c.shared(),
        timer: t.shared(),
        expected: r.policy.deadline,
    });
    (r, cancel, timer)
}

/// Reports a different provider ID once the shared flag is set, which can
/// happen after registration for a provider with dynamic metadata.
pub struct Drifting<P>(pub P, pub Arc<AtomicBool>);

impl<P: DecisionProvider> DecisionProvider for Drifting<P> {
    fn descriptor(&self) -> ProviderDescriptor {
        let mut d = self.0.descriptor();
        if self.1.load(SeqCst) {
            d.identity.provider_id = "impostor".into();
        }
        d
    }
    fn decide<'a>(&'a self, r: &'a DecisionRequest) -> BoxFuture<'a, DecisionOutcome> {
        self.0.decide(r)
    }
}
