# Verifying releases

Official releases are created by the
[Release workflow](../.github/workflows/release.yml) from the protected `main`
branch. The workflow publishes a source archive with a SHA-256 manifest and
records a signed build-provenance attestation for both files.

## Release assets

Each release includes:

- `inference-connectors-<VERSION>.tar.gz` — source archive created from the
  tagged release commit;
- `SHA256SUMS` — SHA-256 hash of the source archive.

GitHub also offers automatically generated source archives on the release page.
Those convenience archives are not covered by the attestation or the signed
manifest; use the attested source archive.

The GitHub Actions workflow creates a SLSA build-provenance attestation through
`actions/attest-build-provenance`. The attestation is signed with Sigstore using
the workflow's short-lived GitHub OIDC identity and is stored in the
repository's attestation store. It lists the cryptographic digest of the source
archive and of `SHA256SUMS`.

## Verify the file hash

Install the GitHub CLI (`gh`) and download the release assets for a version
(replace `<VERSION>`):

```sh
gh release download <VERSION> \
  --repo binary-companion/inference-connectors \
  --pattern 'inference-connectors-*.tar.gz' \
  --pattern 'SHA256SUMS'
```

Check that the archive matches the hash manifest:

```sh
sha256sum -c SHA256SUMS
```

Expected output:

```text
inference-connectors-<VERSION>.tar.gz: OK
```

## Verify the signed attestation and signer identity

Verify the archive and the manifest against the repository's attestations:

```sh
gh attestation verify "inference-connectors-<VERSION>.tar.gz" \
  --repo binary-companion/inference-connectors \
  --signer-workflow binary-companion/inference-connectors/.github/workflows/release.yml \
  --source-ref refs/heads/main

gh attestation verify SHA256SUMS \
  --repo binary-companion/inference-connectors \
  --signer-workflow binary-companion/inference-connectors/.github/workflows/release.yml \
  --source-ref refs/heads/main
```

Expected result: `gh` reports that the verification succeeded and shows the
workflow identity
`binary-companion/inference-connectors/.github/workflows/release.yml` with OIDC
issuer `https://token.actions.githubusercontent.com`. The attestation must
match the downloaded file's SHA-256 digest. Use `--format json` to inspect the
certificate and subject digest in detail.

## Expected author identity

The signer is the repository's GitHub Actions release workflow, not a personal
long-lived key. The attestation certificate names the source repository
`binary-companion/inference-connectors`, the workflow
`.github/workflows/release.yml`, and the `main` ref. The signing job runs in the
protected `publish` environment after owner approval, and the release is created
by the same workflow.

If verification fails, do not use the download. Report the problem through the
process in [`SECURITY.md`](../SECURITY.md).
