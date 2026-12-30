# Inference Connectors

[![OpenSSF Scorecard](https://api.scorecard.dev/projects/github.com/binary-companion/inference-connectors/badge)](https://scorecard.dev/viewer/?uri=github.com/binary-companion/inference-connectors)
[![OpenSSF Best Practices](https://www.bestpractices.dev/projects/19021/baseline)](https://www.bestpractices.dev/projects/19021)
[![OSPS Baseline](https://github.com/binary-companion/inference-connectors/actions/workflows/osps-baseline.yml/badge.svg?branch=main)](https://github.com/binary-companion/inference-connectors/actions/workflows/osps-baseline.yml)

Portable typed decisions. Versions are the release tags (GitHub source releases; nothing is published to crates.io).

Roadmap and issues are tracked in the [Libraries project](https://github.com/orgs/binary-companion/projects/2).

## Documentation

- [User guide](docs/user-guide.md) — install, configuration, basic use and warnings
- [Architecture](docs/architecture.md) and [threat model](docs/threat-model.md)
- [Security policy](SECURITY.md), [security assessment](docs/security-assessment.md) and [public advisories](docs/security-advisories.md)
- [Contributing](CONTRIBUTING.md), [governance](GOVERNANCE.md) and [support](SUPPORT.md)
- [Dependency management](docs/dependency-management.md), [vulnerability management](docs/vulnerability-management.md) and [VEX](docs/vex.md)
- [Release verification](docs/release-verification.md) and [changelog](CHANGELOG.md)

The library builds on Rust 1.85 or later; the tests need a newer toolchain (see `rust-toolchain.toml`).

Run `cargo run --locked --features fake --example colour` for explicit host registration (`green`).
See `examples/colour.rs`, `tests/support/mod.rs` and `tests/contract.rs` for a new decision, conformance and a suspended callback.
Run `cargo test --locked --features remote --test remote` for all adapters. Append `jev::`, `openai::` or `anthropic::` to select one.

Use `Registry::decide`, not raw provider output. Select exactly one registered ID; there is no routing or fallback.
Use a nonempty name ending in `.v` and positive decimal version digits. Supply at least two unique case-sensitive
`[A-Za-z0-9_.-]+` choice IDs with descriptions. Keep untrusted evidence separate from instructions and out of logs.

An empty `supported` list is unrestricted. `Err` is request rejection; `Failed` is not a vote. Abstention requires opt-in; a named `unsure` choice remains a choice. Provider/model identity is reporting only, not authority or confidence. BoxFuture is not an FFI boundary. The caller drives polling and supplies wakeable sticky cancellation and a monotonic deadline timer. The example uses an immediately ready fake only. Never block in descriptor, construction or poll. Cancellation wins observed ties over timeout, then completion. Dropping the future stops polling; an adapter must cancel external work and discard late callbacks. `SendRegistry` requires `Send + Sync` providers and movable futures. No text generation, platform SDK, network configuration or external runtime dependency is required.

## Remote adapters (`remote` feature)

`features = ["remote"]` adds `remote::RemoteProvider` with three constructors: `jev` (TypeSafe System One `/v1/systemone`, native `choice` question), `openai` (Responses Structured Outputs) and `anthropic` (Messages Structured Outputs). Each is an ordinary `DecisionProvider`: register it and call `Registry::decide`, which keeps validation, identity pinning, no-fallback dispatch and host-observed cancellation. The default build still has no runtime dependencies; `serde_json` is an implementation detail of this feature and appears in no public type.

The host supplies a `remote::Transport` (one request in, status, headers and body out) and a `RemoteConfig` (endpoint and model). The crate ships no HTTP client and handles no credentials: the host transport attaches them and must not forward them to a destination it has not approved. Requests carry protocol headers only. See [docs/host-transport.md](docs/host-transport.md) for host transport guidance on credentials, destination approval, redirects, timeouts, body limits, cancellation and safe logging.

Wire rules: exactly the caller's choice IDs are sent, never an added `unknown` or abstention choice; a reply is accepted only if its selector equals a sent ID exactly (case and whitespace variants are `InvalidOutput`); evidence travels in its own field or content block, never in the instruction text; the decision ID is not sent; one decision per request, with no retry, fallback or model substitution; confidence and probabilities are ignored. Refusals (even beside a valid-looking choice), truncation, malformed or schema-violating output are failures, and non-2xx statuses (auth, rate limit, server error) are `ProviderError`. Adapters never produce `Cancelled`, `TimedOut` or `Abstained`. The reported identity is the configured provider ID and model identifier, even when a provider resolves an alias to a version. See the `remote` module docs for the full table.

## Live smoke tests

`tests/remote_live.rs` sends one made-up question to each real provider, to catch API drift. The tests are ignored
by default, need `curl` and a real key, and cost a little money:

```sh
ANTHROPIC_API_KEY=... cargo test --locked --features remote --test remote_live -- --ignored --exact anthropic
```

Use `openai` with `OPENAI_API_KEY`, or `jev` with `TYPESAFE_API_KEY`. The `Live smoke` workflow runs all three from
`main`, never on pull requests: by hand, or weekly once the repository variable `LIVE_SMOKE` is `true`. It reads the
three keys from the `live-smoke` environment.

## Releases

Do not tag by hand. Every push to `main` that is not docs-only publishes the next `X.Y.Z` tag and GitHub release
(`.github/workflows/release.yml`). Only `README.md` and `docs/**/*.md` count as documentation (legal and licensing
files do not). The bump is a patch unless a pull request merged since the latest tag carries `semver:minor` or
`semver:major`; a breaking change to the public API needs a label.

The tag goes on a release commit (subject `Release X.Y.Z`) that writes the version into `Cargo.toml` and `Cargo.lock`,
so tagged source declares its own version from the first release after `0.2.1`; `main` keeps `0.0.0`. That commit is on
no branch: find the latest release with `scripts/release/release-tags.py`, not `git tag --merged`. A manual `Release`
dispatch on `main` with a `version` recovers a missing release (re-running the push run skips a tagged commit).
A failed run rerun after a later commit was released does nothing. A rerun uses the workflow of its own commit, so do
not rerun a failed run from before that check once a later version is out.
Each release publishes a source archive, a `SHA256SUMS` manifest and a GitHub build-provenance
attestation for both; see [docs/release-verification.md](docs/release-verification.md) for
verification commands and the expected signer identity.

Licensed under [MIT](LICENSE).
