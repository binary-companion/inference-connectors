# Governance

## Roles and responsibilities

| Role | Person / group | Responsibilities |
|---|---|---|
| Maintainer and project owner | Scott O'Bryan, Binary Companion LLC (`@darkarena1`) | Final decisions on scope, architecture, releases, security response, repository settings and access grants; reviews and merges pull requests; maintains documentation and CI. |
| Contributors | Anyone submitting a pull request or issue | Follow `CONTRIBUTING.md`, sign off every commit under the DCO, add tests for behaviour changes and disclose security issues privately. |
| Security reporters | Users and researchers | Report vulnerabilities through the private process in `SECURITY.md`; coordinate disclosure with the maintainer. |
| Users | Consumers of releases | Report defects through GitHub Issues and follow the support policy in `SUPPORT.md`. |

The maintainer is the only person with administrative access to the repository
today. The project intends to add reviewers if another maintainer joins.

## Decisions and changes

Changes go through pull requests against the protected primary branch. Required
status checks must pass, and the maintainer reviews changes before merge.
Breaking public API changes need the `semver:major` label. Releases are cut by
the repository's release workflow, not by hand-tagging.

## Collaborator and permission review policy

Access follows least privilege:

- New collaborators receive read-only access by default. No write, maintain or
  admin permission is granted without explicit maintainer approval.
- Before any escalated permission is granted, the maintainer reviews the
  person's identity, contribution history and need for access. The review and
  decision are recorded in the access request or repository administration
  record.
- Write or maintain access is limited to people who need to merge changes or
  manage issues; admin access is limited to the project owner.
- Secrets, signing identities and release-environment access are restricted to
  maintainers who need them for the release or tracking workflows.
- The maintainer reviews collaborator access and repository permissions at
  least once every 12 months, and immediately when a contributor changes role
  or leaves the project. Access that is no longer needed is removed promptly.

Security issues are handled under `SECURITY.md`; do not discuss them in public
issues before coordinated disclosure.

## Non-author approval

This project has a single maintainer, so non-author approval cannot currently be met: the maintainer bypasses
the one-approval ruleset rule to merge their own work. When a second maintainer joins, that bypass will be
removed and non-author approval will be enforced for every change to the primary branch.
