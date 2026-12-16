# Inference Connectors

Portable typed decisions, 0.1.0 source target. A source version does not establish release availability.

Roadmap and issues are tracked in the [Libraries project](https://github.com/orgs/binary-companion/projects/2).

Run `cargo run --locked --features fake --example colour` for explicit host registration (`green`).
See `examples/colour.rs`, `tests/support/mod.rs` and `tests/contract.rs` for a new decision, conformance and a suspended callback.

Use `Registry::decide`, not raw provider output. Select exactly one registered ID; there is no routing or fallback.
Use a nonempty name ending in `.v` and positive decimal version digits. Supply at least two unique case-sensitive
`[A-Za-z0-9_.-]+` choice IDs with descriptions. Keep untrusted evidence separate from instructions and out of logs.

An empty `supported` list is unrestricted. `Err` is request rejection; `Failed` is not a vote. Abstention requires opt-in; a named `unsure` choice remains a choice. Provider/model identity is reporting only, not authority or confidence. BoxFuture is not an FFI boundary. The caller drives polling and supplies wakeable sticky cancellation and a monotonic deadline timer. The example uses an immediately ready fake only. Never block in descriptor, construction or poll. Cancellation wins observed ties over timeout, then completion. Dropping the future stops polling; an adapter must cancel external work and discard late callbacks. `SendRegistry` requires `Send + Sync` providers and movable futures. No text generation, platform SDK, network configuration or external runtime dependency is required.

Licensed under [MIT](LICENSE).
