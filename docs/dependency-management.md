# Dependency management

## Selection

Inference Connectors keeps its dependency surface small. The default build uses
only the Rust standard library. The optional `remote` feature adds one runtime
dependency, `serde_json`, as an implementation detail behind the internal JSON
helpers; it does not appear in the public API. Test-only dependencies (`futures`
and `proptest`) are not part of what consumers build.

Before adding a dependency, the maintainer checks that it is needed, actively
maintained, has a permissive license compatible with MIT, and has no known
critical or high severity vulnerability. Prefer the standard library or a small
well-maintained crate over a large dependency tree.

## Obtaining and locking

- Dependencies are declared in `Cargo.toml`, with the runtime and test
  dependencies pinned to exact versions.
- `Cargo.lock` is committed and records the resolved versions and checksums.
- CI and local verification use `--locked`, so Cargo refuses to change the
  lockfile during a build.
- The Rust toolchain is pinned in `rust-toolchain.toml`; the minimum supported
  version is the `rust-version` field in `Cargo.toml` and is checked by CI.

## Tracking and updates

- Dependabot (when enabled for the repository) proposes Cargo updates through
  pull requests; each update goes through the same CI and security checks.
- The Security workflow runs OSV-Scanner against the repository on pull
  requests, pushes to `main` and a weekly schedule. Findings are handled under
  [`docs/vulnerability-management.md`](vulnerability-management.md).
- License review is part of pull-request review. Dependencies under a
  non-permissive or incompatible license need explicit maintainer approval and
  notice updates before merge.
- The committed `Cargo.lock` is the record of what each release was built from,
  and `Cargo.toml` pins are reviewed before each change.
