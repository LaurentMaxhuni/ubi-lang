# Reporting security issues in Ubi

[Report a vulnerability privately on GitHub](https://github.com/LaurentMaxhuni/ubi-lang/security/advisories/new). Please keep exploit details out of public issues, Discussions and pull requests while maintainers investigate.

## What to include

- The release tag or source commit, operating system, CPU and target. Include `ubi --version` if available.
- The affected command, package, runtime or application host.
- What you expected to be protected, what happened and who could be affected.
- Minimal reproduction steps using synthetic data and a local project you control. Redact tokens, credentials, personal information and unrelated file paths.

If a credential has already been exposed, revoke or rotate it before sending a report. Do not include the credential itself.

## Scope and updates

Reports are welcome for the compiler, CLI, package installation, standard libraries, generated code, runtime, website and official release artifacts. For a community package, contact its maintainers privately. Report any underlying Ubi issue here too.

Ubi is pre-1.0. Include the affected version even if it is old. Fixes target current development and release work. There is no guaranteed backport schedule for older previews.

Use the private report thread to coordinate verification, fixes, disclosure timing and credit. Ordinary bugs without a security impact belong in the [issue tracker](https://github.com/LaurentMaxhuni/ubi-lang/issues/new/choose).
