# Proposing changes to Ubi

An RFC is a request for comments on a design. Use one for new syntax, changed language semantics, breaking public contracts or a new host capability. Fixes that restore documented behavior, examples, and independent libraries can go straight to a normal PR.

1. **Describe the problem.** Start a [discussion](https://github.com/LaurentMaxhuni/ubi-lang/discussions) with a small Ubi program and the outcome you want. Check [existing decisions](../DECISIONS.md). Explain why a package or an existing feature falls short.
2. **Write the proposal.** Copy [TEMPLATE.md](TEMPLATE.md) to `rfcs/short-descriptive-name.md`. Link the discussion. Open a PR titled `RFC: your proposal` with the design on its own.
3. **Review examples.** Include a valid case, a rejected case and behavior on unsupported targets. Record objections, alternatives and revisions in the PR.
4. **Record the decision.** Maintainers can request revisions, defer, decline or accept. An accepted RFC is merged with its status and rationale. For a deferred or declined RFC, summarize the reason on the PR before closing it.
5. **Track delivery separately.** Link an implementation issue and PR. Update the specification, diagnostics, tests and user documentation with the implementation. Acceptance does not promise a release date.

For example, a date formatting helper can start as a library. Changing how the parser interprets date literals needs an RFC.
