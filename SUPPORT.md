# Support

Thanks for using Ubi. This page explains where to look first and what to include when you ask for help.

## Start with the documentation

Check the [README](README.md), the language [specification](SPEC.md), and the guides in the `docs` folder. The programs in `examples` are also a useful reference when you are unsure how a feature is meant to be used.

## Asking a question

Search existing issues before opening a new one. If your question is new, open an issue with a clear title and explain what you are trying to build, what you expected to happen, and what happened instead.

## Reporting a bug

A small reproduction helps maintainers confirm the problem quickly. Please include:

- The output of `ubi --version`, or the commit you built from source.
- Your operating system and CPU architecture.
- The smallest `.ubi` file or project that reproduces the problem.
- The exact command you ran, such as `ubi run main.ubi` or `ubi build main.ubi`.
- The full compiler or runtime output, copied as text where possible.

Remove passwords, tokens, and other secrets from logs and example code before posting.

## Feature ideas

Describe the problem you want to solve before proposing new syntax or a new standard library API. A short example of the code you wish you could write makes the idea easier to evaluate.

## Security reports

Do not post security vulnerabilities in a public issue. Follow the reporting route described in the repository security policy so that a fix can be prepared before details are shared.
