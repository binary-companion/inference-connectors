use crate::{
    Availability, DecisionOutcome, DecisionProvider, DecisionRequest, FailureReason, ProviderIdentity,
    RequestError,
};
use std::time::Instant;

/// Returned when a provider ID is already registered. The earlier entry is
/// kept; registration never replaces or shadows it.
#[derive(Debug, PartialEq, Eq)]
pub struct DuplicateProvider;

/// Explicit host-owned provider registry. Entry order is for inspection only
/// and is never a selection or trust order.
pub struct Registry<P: DecisionProvider + ?Sized = dyn DecisionProvider> {
    entries: Vec<(String, Box<P>)>,
}

/// Registry specialization whose providers are `Send + Sync`.
pub type SendRegistry = Registry<dyn DecisionProvider + Send + Sync>;

impl Registry {
    pub fn new() -> Self {
        Self::default()
    }
}

impl<P: DecisionProvider + ?Sized> Default for Registry<P> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
        }
    }
}

impl<P: DecisionProvider + ?Sized> Registry<P> {
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|(id, _)| id.as_str())
    }

    pub fn register(&mut self, p: Box<P>) -> Result<(), DuplicateProvider> {
        let id = p.descriptor().identity.provider_id;
        if self.ids().any(|s| s == id) {
            return Err(DuplicateProvider);
        }
        self.entries.push((id, p));
        Ok(())
    }
}

fn failed(reason: FailureReason, provider: Option<ProviderIdentity>) -> DecisionOutcome {
    DecisionOutcome::Failed { reason, provider }
}

impl<P: DecisionProvider + ?Sized> Registry<P> {
    /// Dispatches only to the provider named by `id`. There is no fallback: an
    /// unknown ID is `Unavailable` with no provider. Preflight (identity,
    /// supported decisions, availability) runs before the provider is invoked.
    ///
    /// A request already cancelled or past its deadline never reaches the
    /// provider (cancellation wins ties). In flight, the provider future is
    /// raced against cancellation and the deadline; dropping the returned
    /// future drops the provider future. Enforcement is cooperative: a provider
    /// that blocks inside `poll` cannot be preempted. Answers are validated by
    /// `checked`.
    pub async fn decide(
        &self,
        id: &str,
        r: &DecisionRequest,
    ) -> Result<DecisionOutcome, RequestError> {
        let Some((_, p)) = self.entries.iter().find(|(k, _)| k == id) else {
            return Ok(failed(FailureReason::Unavailable, None));
        };
        let d = p.descriptor();
        if d.identity.provider_id != id {
            return Ok(failed(FailureReason::InvalidOutput, None));
        }
        if !d.supported.is_empty() && !d.supported.contains(&r.decision) {
            return Err(RequestError::Unsupported);
        }
        if matches!(d.availability, Availability::Unavailable { .. }) {
            return Ok(failed(FailureReason::Unavailable, Some(d.identity)));
        }
        let mut cancel = r.policy.control.cancelled();
        let mut timer = r.policy.control.sleep_until(r.policy.deadline);
        let mut stop = |cx: &mut std::task::Context<'_>| {
            if cancel.as_mut().poll(cx).is_ready() {
                Some(FailureReason::Cancelled)
            } else if Instant::now() >= r.policy.deadline || timer.as_mut().poll(cx).is_ready() {
                Some(FailureReason::TimedOut)
            } else {
                None
            }
        };
        if let Some(reason) = std::future::poll_fn(|cx| std::task::Poll::Ready(stop(cx))).await {
            return Ok(failed(reason, Some(d.identity)));
        }
        let mut work = p.decide(r);
        // Race the provider against both signals. `stop` is checked first on
        // every poll (cancellation wins ties) and again after the provider
        // completes, so a result that raced a signal is discarded. The poll_fn
        // returns Ready exactly once, so no future is polled after completion.
        let result = std::future::poll_fn(|cx| {
            use std::task::Poll;
            if let Some(reason) = stop(cx) {
                return Poll::Ready(Err(reason));
            }
            match work.as_mut().poll(cx) {
                Poll::Pending => Poll::Pending,
                Poll::Ready(out) => Poll::Ready(match stop(cx) {
                    Some(reason) => Err(reason),
                    None => Ok(out),
                }),
            }
        })
        .await;
        Ok(match result {
            Ok(out) => checked(r, d.identity, out),
            Err(reason) => failed(reason, Some(d.identity)),
        })
    }
}

/// Accepts a provider answer only if it names the dispatched identity and, for
/// a choice, an exact member of the request's choices. Anything else is
/// `InvalidOutput`. A failure always carries the dispatched identity.
fn checked(r: &DecisionRequest, id: ProviderIdentity, out: DecisionOutcome) -> DecisionOutcome {
    match &out {
        DecisionOutcome::Chosen { choice, provider }
            if *provider == id && r.choices.items().iter().any(|c| c.id == *choice) =>
        {
            out
        }
        DecisionOutcome::Abstained { provider } if *provider == id && r.policy.allow_abstention => {
            out
        }
        DecisionOutcome::Failed { reason, provider }
            if provider.as_ref().is_none_or(|p| *p == id) =>
        {
            let reason = match reason {
                FailureReason::TimedOut | FailureReason::Cancelled => FailureReason::ProviderError,
                other => other.clone(),
            };
            failed(reason, Some(id))
        }
        _ => failed(FailureReason::InvalidOutput, Some(id)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BoxFuture, Capabilities, ExecutionLocation, ProviderDescriptor};

    struct Fixed(&'static str);
    impl DecisionProvider for Fixed {
        fn descriptor(&self) -> ProviderDescriptor {
            ProviderDescriptor {
                identity: ProviderIdentity {
                    provider_id: "b".into(),
                    model_id: self.0.into(),
                },
                execution: ExecutionLocation::OnDevice,
                capabilities: Capabilities::new(),
                availability: Availability::Available,
                supported: vec![],
            }
        }
        fn decide<'a>(&'a self, _: &'a DecisionRequest) -> BoxFuture<'a, DecisionOutcome> {
            unreachable!("registration tests never dispatch")
        }
    }

    #[test]
    fn duplicate_keeps_original_entry() {
        let mut reg = Registry::new();
        reg.register(Box::new(Fixed("original"))).unwrap();
        assert_eq!(
            reg.register(Box::new(Fixed("second"))),
            Err(DuplicateProvider)
        );
        assert_eq!(reg.entries.len(), 1);
        assert_eq!(reg.entries[0].1.descriptor().identity.model_id, "original");
    }
}
