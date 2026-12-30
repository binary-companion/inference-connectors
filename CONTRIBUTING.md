# Contributing to Inference Connectors

Thanks for helping improve Inference Connectors. Read the [`README.md`](README.md) first:
it explains the decision model, validation rules, remote adapters and release process.

## Build and test

```sh
cargo test --locked
cargo test --locked --all-features
cargo run --locked --features fake --example colour
```

Use `examples/colour.rs`, `tests/support/mod.rs` and `tests/contract.rs` as patterns for
new decisions, conformance tests and suspended callbacks.

## Documentation

Read the [user guide](docs/user-guide.md), [architecture](docs/architecture.md),
[governance](GOVERNANCE.md), [security policy](SECURITY.md) and
[dependency management](docs/dependency-management.md) before changing behaviour or
build inputs.

## Developer Certificate of Origin

Every commit must assert that you are legally authorized to contribute it under the
[Developer Certificate of Origin](https://developercertificate.org/). Add the trailer
with `git commit --signoff` (or `git rebase --signoff` on an existing branch). The
`DCO` pull-request check verifies that each non-merge commit has a `Signed-off-by:`
trailer matching the commit author. Pull requests with unsigned commits cannot merge.

## Pull requests

- Open pull requests against `main`; do not push directly to `main`.
- Keep each pull request focused, and explain the reason for the change.
- Add tests for behaviour changes, including rejection, cancellation and timeout cases
  where relevant.
- Use `semver:minor` or `semver:major` on pull requests that need more than a patch
  release. Do not tag releases by hand.
- All required CI, security (`sca`, `sast`) and `DCO` checks must pass before merge.
- Security problems must follow [`SECURITY.md`](SECURITY.md), not the public issue tracker.

Licensed under the MIT license. See [`LICENSE`](LICENSE).
