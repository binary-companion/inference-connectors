//! Test doubles for registry contract tests.
use crate::support::{choose, descriptor};
use futures::channel::oneshot;
use futures::task::ArcWake;
use inference_connectors::*;
use std::{
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering::SeqCst},
    },
    task::Poll,
    time::Duration,
};

/// Thread-confined provider: holds an `Rc`, so it is not `Send`. It copies
/// owned state out synchronously, so the returned future holds no `Rc`.
pub struct Local(pub Rc<String>);

impl DecisionProvider for Local {
    fn descriptor(&self) -> ProviderDescriptor {
        descriptor("local")
    }
    fn decide<'a>(&'a self, r: &'a DecisionRequest) -> BoxFuture<'a, DecisionOutcome> {
        let id = self.0.as_str().to_owned();
        Box::pin(async move { choose(&id, &r.choices.items()[0].id.0) })
    }
}

pub struct Probe(
    pub ProviderDescriptor,
    pub DecisionOutcome,
    pub Arc<AtomicUsize>,
);
pub fn probe(id: &str, out: DecisionOutcome) -> Probe {
    Probe(descriptor(id), out, Arc::new(AtomicUsize::new(0)))
}
impl DecisionProvider for Probe {
    fn descriptor(&self) -> ProviderDescriptor {
        self.0.clone()
    }
    fn decide<'a>(&'a self, _: &'a DecisionRequest) -> BoxFuture<'a, DecisionOutcome> {
        self.2.fetch_add(1, SeqCst);
        Box::pin(std::future::ready(self.1.clone()))
    }
}

pub struct WakeCount(pub AtomicUsize);
impl ArcWake for WakeCount {
    fn wake_by_ref(s: &Arc<Self>) {
        s.0.fetch_add(1, SeqCst);
    }
}

pub struct Host(
    pub Mutex<Option<oneshot::Receiver<DecisionOutcome>>>,
    pub Arc<AtomicUsize>,
);
struct Guard(Arc<AtomicUsize>);
impl Drop for Guard {
    fn drop(&mut self) {
        self.0.fetch_add(1, SeqCst);
    }
}
impl DecisionProvider for Host {
    fn descriptor(&self) -> ProviderDescriptor {
        descriptor("host")
    }
    fn decide<'a>(&'a self, _: &'a DecisionRequest) -> BoxFuture<'a, DecisionOutcome> {
        let rx = self.0.lock().unwrap().take().unwrap();
        let guard = Guard(self.1.clone());
        Box::pin(async move {
            let _guard = guard;
            rx.await.unwrap()
        })
    }
}

/// A provider that fires the host's cancel signal inside its own poll and then
/// returns a perfectly valid `Chosen`. Without the post-work recheck in
/// `Registry::decide`, that `Chosen` would be returned despite the request
/// having been cancelled during the poll.
pub struct CancelsWhilePolling {
    pub sender: Mutex<Option<oneshot::Sender<()>>>,
}
impl DecisionProvider for CancelsWhilePolling {
    fn descriptor(&self) -> ProviderDescriptor {
        descriptor("p")
    }
    fn decide<'a>(&'a self, _: &'a DecisionRequest) -> BoxFuture<'a, DecisionOutcome> {
        Box::pin(std::future::poll_fn(move |_| {
            if let Some(s) = self.sender.lock().unwrap().take() {
                let _ = s.send(());
            }
            Poll::Ready(choose("p", "red"))
        }))
    }
}

/// A provider that blocks past the deadline inside its own poll and then
/// returns a valid `Chosen`. The post-work recheck must convert that into
/// `TimedOut` rather than returning the late choice.
pub struct BlocksPastDeadline {
    pub sleep: Duration,
}
impl DecisionProvider for BlocksPastDeadline {
    fn descriptor(&self) -> ProviderDescriptor {
        descriptor("p")
    }
    fn decide<'a>(&'a self, _: &'a DecisionRequest) -> BoxFuture<'a, DecisionOutcome> {
        let sleep = self.sleep;
        Box::pin(async move {
            std::thread::sleep(sleep);
            choose("p", "red")
        })
    }
}
