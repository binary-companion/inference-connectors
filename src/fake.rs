use crate::{BoxFuture, DecisionOutcome, DecisionProvider, DecisionRequest, ProviderDescriptor};

pub struct FakeProvider {
    pub descriptor: ProviderDescriptor,
    pub output: DecisionOutcome,
}
impl DecisionProvider for FakeProvider {
    fn descriptor(&self) -> ProviderDescriptor {
        self.descriptor.clone()
    }
    fn decide<'a>(&'a self, _: &'a DecisionRequest) -> BoxFuture<'a, DecisionOutcome> {
        Box::pin(std::future::ready(self.output.clone()))
    }
}
