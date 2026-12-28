# Support

Thanks for trying Ubi. This guide explains where to ask questions and what to include in a bug report.

## Questions and ideas

Use [GitHub Discussions](https://github.com/LaurentMaxhuni/ubi-lang/discussions) for usage questions, language ideas and general conversation about Ubi. Check the README and the docs directory first, and search existing discussions and issues before starting a new thread.

For a language idea, describe the problem you want to solve first. A short example of the code you wish you could write makes the idea easier to discuss.

## Before opening an issue

1. Run `ubi --version` and check the README for the current release and installation steps.
2. Reduce the problem to the smallest Ubi program that still shows it.
3. Run the same example with `ubi run` or `ubi check`, whichever matches the problem, and note the exact command.
4. Search existing issues for the same error message. For questions and ideas, use [GitHub Discussions](https://github.com/LaurentMaxhuni/ubi-lang/discussions) instead of an issue.

## Reporting a bug

Open a GitHub issue and include:

- Your operating system.
- The output of `ubi --version`, or the commit if you built Ubi from source.
- The exact command you ran.
- A small reproducer program.
- The full error message or unexpected output.
- What you expected to happen instead.

Please remove private code, credentials and personal data from examples before posting them.

## Security reports

Do not open a public issue for a security problem. [Report a vulnerability privately on GitHub](https://github.com/LaurentMaxhuni/ubi-lang/security/advisories/new). See [SECURITY.md](SECURITY.md) for what to include.

## Contributing

If you would like to fix a problem or improve the documentation, see [CONTRIBUTING.md](CONTRIBUTING.md) for the development workflow and checks to run before opening a pull request.
