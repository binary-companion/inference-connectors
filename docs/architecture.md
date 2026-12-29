# Architecture

Inference Connectors is a single Rust crate with a small synchronous decision
contract and an optional remote adapter module. The core has no runtime
dependencies; the `remote` feature adds `serde_json` as an implementation detail
behind the transport seam, and `fake` adds a conformance provider for tests.

## Components and actors

- **Host application.** Creates requests, chooses providers, supplies the
  `RequestControl` implementation (cancellation and deadline timer), registers
  providers, and calls `Registry::decide`. For remote providers the host also
  implements `Transport` and owns HTTP, TLS, redirects, proxies and credentials.
- **Registry.** Stores explicitly registered providers by provider ID, rejects
  duplicate IDs, checks descriptor identity/support/availability, races the
  provider future against cancellation and deadline signals, and validates the
  provider outcome before returning it.
- **Decision contract.** `DecisionId`, `Choice`, `Choices`, `DecisionRequest`,
  `EvidenceItem`, `ProviderDescriptor`, `DecisionProvider`, `DecisionOutcome`
  and `RequestPolicy` define request validation and result types.
- **Fake provider (`fake` feature).** A deterministic conformance provider used
  by the example and tests. It is not registered by default.
- **Remote adapters (`remote` feature).** `remote::RemoteProvider` translates
  between the decision contract and the Jev, OpenAI Responses and Anthropic
  Messages schemas. Adapters use only the host-supplied `Transport` and
  `RemoteConfig`.
- **Host transport.** One HTTP request in, status/headers/body out. It holds
  credentials and enforces destination policy. The crate never sees credentials.
- **External provider.** Receives the request from the host transport and
  returns a structured selector or an error, refusal or malformed response.

## Flow

1. The host validates its own inputs and calls `Registry::decide(id, request)`.
2. The registry rejects unknown IDs with `Unavailable` (no fallback), checks
   descriptor identity, decision support and availability, and checks
   cancellation/deadline before dispatch.
3. The registry drives the provider future and the host's cancellation/deadline
   futures together. Cancellation wins observed ties; deadline expiry is
   reported as `TimedOut`. In-flight work is dropped on cancellation or timeout.
4. A provider result is accepted only if it carries the dispatched identity and,
   for a choice, an exact member of the request's choices. A value outside the
   choice set is `InvalidOutput`; an abstention is accepted only when the policy
   opts in. Provider-reported timeout/cancellation is downgraded to
   `ProviderError`.
5. Remote adapters encode one provider-specific request. The host transport sends
   it and returns the response. Adapters parse the response strictly; protocol
   errors, refusal, truncation and non-2xx statuses map to documented failures.

## Trust boundaries and design rules

- **Host to crate:** the host controls provider registration, transport and
  credentials. No discovery or implicit routing.
- **Crate to provider:** untrusted evidence stays in a separate field/content
  block and is never placed in instruction text or logs. Decision IDs are not
  sent to providers.
- **Provider output to registry:** all output is untrusted. Only exact allowed
  selectors with the pinned identity are accepted.
- **CI and release:** pull requests run without secrets; release jobs use
  least-privilege permissions, pinned actions and GitHub OIDC for signing.

The crate forbids unsafe code (`#![forbid(unsafe_code)]`) and uses no network,
filesystem, clock or random APIs in its core logic.
