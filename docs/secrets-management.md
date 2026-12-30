# Secrets and credentials policy

This policy covers secrets and credentials used by the `inference-connectors`
project, its CI workflows and maintainers.

## Storage

- No API keys, tokens, passwords, private keys or certificates may be committed
  to the repository, documentation, examples or tests.
- CI secrets are stored only in GitHub Actions encrypted secrets under a
  protected GitHub environment. The issue-tracking workflow reads its GitHub App
  credentials from the `tracking` environment; the release workflow uses the
  short-lived `GITHUB_TOKEN` and Sigstore OIDC rather than a stored signing key.
- The library handles no credentials. Host applications attach credentials in
  their own `Transport` implementation and must not pass them in endpoints,
  prompts, evidence or logs.
- `.gitignore` excludes local build output and common credential files. GitHub
  secret scanning and push protection are enabled for the public repository.

## Access

- Only the repository owner can read or change Actions secrets and environment
  settings. Environment access is restricted to the branches and workflows that
  need it; the `publish` environment requires owner approval.
- Workflows that run on pull requests receive read-only repository permissions
  and no repository secrets. No `pull_request` workflow may reference a secret.
- Maintainers must use multi-factor authentication on GitHub and must not copy
  secrets into local files or share them in issues, chats or logs.

## Rotation and incident response

- Rotate a secret immediately if it is exposed, suspected compromised, or a
  person with access leaves the project. Review stored secrets at least once
  every 12 months and rotate long-lived credentials such as the tracking app key
  at least annually.
- If a secret reaches a commit, remove it from the repository, revoke and rotate
  the credential first, then rewrite history if needed and notify affected
  services. Do not rely on history deletion as the primary response.
- Report suspected credential exposure through the private process in
  [`SECURITY.md`](../SECURITY.md). Record the incident and follow-up actions
  without including the secret value.
