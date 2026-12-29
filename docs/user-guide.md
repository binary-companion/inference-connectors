# User guide

Inference Connectors is a Rust library of portable typed decisions and opt-in
remote provider adapters. It is distributed as tagged GitHub source releases,
not through crates.io.

## Install

Add the repository as a Git dependency and pin a release tag:

```toml
[dependencies]
inference-connectors = { git = "https://github.com/binary-companion/inference-connectors", tag = "0.2.2" }
```

The library builds with Rust 1.85 or later. The default build has no runtime
dependencies. Enable `remote` to use the Jev, OpenAI and Anthropic adapters, or
enable `fake` for the conformance provider used in tests and examples:

```toml
inference-connectors = { git = "https://github.com/binary-companion/inference-connectors", tag = "0.2.2", features = ["remote"] }
```

## Basic use

1. Build a `DecisionId` with `DecisionId::parse`, for example `meeting.action.v1`.
   The namespace must not be empty and the version must be positive decimal
   digits.
2. Build at least two unique `Choice` values and validate them with
   `Choices::new`. Choice IDs use ASCII letters, digits, `_`, `.` and `-`.
3. Supply a deadline, a `RequestControl` for cancellation and timer wakeups, and
   the choices, question and separate evidence items in a `DecisionRequest`.
4. Register a `DecisionProvider` in a `Registry` with `Registry::register`.
   Registration is explicit and duplicate provider IDs are rejected.
5. Call `Registry::decide` with exactly one registered provider ID. The registry
   checks identity, support and availability, races the provider future against
   cancellation and the deadline, and validates the reply before returning it.

The runnable example shows explicit fake-provider registration:

```sh
cargo run --locked --features fake --example colour
```

See [`examples/colour.rs`](../examples/colour.rs) and the tests under `tests/`
for suspended callbacks, cancellation and rejection cases.

## Remote adapters

Enable the `remote` feature and construct `RemoteConfig` with an `https://`
endpoint and model identifier. The endpoint must not contain embedded
credentials or whitespace. The host owns the `Transport`: the crate ships no
HTTP client and never stores, logs or forwards API keys. Use
`Registry::decide` rather than reading provider output directly.

- `remote::RemoteProvider::jev` uses the TypeSafe System One `/v1/systemone`
  choice protocol.
- `remote::RemoteProvider::openai` uses OpenAI Responses Structured Outputs.
- `remote::RemoteProvider::anthropic` uses Anthropic Messages Structured
  Outputs.

The adapter sends only the caller's choice IDs, never adds an abstention choice,
keeps evidence separate from instructions, and accepts only an exact selector.
Refusals, truncation, malformed output and non-2xx responses become failures;
the adapters do not retry, fall back or substitute a model. Confidence and
probabilities are ignored.

## Warnings and dangerous behaviour

- Never put credentials in a remote endpoint, `RemoteConfig`, the question or
  evidence. The host transport must attach credentials and must not forward
  them to destinations it has not approved, including across redirects.
- `Registry::decide` validates and normalises untrusted provider output, but it
  is not a substitute for the host's own authorization or business rules.
- Cancellation and deadlines are cooperative. A provider that blocks inside
  `poll` cannot be preempted.
- The library has no persistence or destructive operations. The host remains
  responsible for protecting credentials, logs and any data it persists.
