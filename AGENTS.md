# DEV FIRST

- Base contributor work on `dev`. Open and merge contributor PRs into `dev`, even if an issue, template or GitHub default points to `main`.
- Before merging, verify the live base branch, head repository, head branch and reviewed commit. If a contributor PR targets `main`, retarget it to `dev`, review the updated diff and wait for CI on the new base.
- Only merge into `main` through an explicitly authorized promotion PR from this repository's `dev` branch. A request to merge a contributor PR does not authorize a promotion. Wait for required checks to pass.

# Documentation and release checks

Update affected documentation in the same change as every user-visible
language, standard library, CLI, starter or runtime change. Check `SPEC.md`,
`README.md`, `docs/`, starter READMEs, examples and the website sources in
`examples/landing-page/src/`. Update commands, expected output and migration
notes. Label development-only behavior and keep published-version instructions
usable. Run affected examples and tutorials against the matching CLI.

Before every full release, compare changes since the previous full release
with the reference, guides, website and release notes. Test documented setup,
starter and packaging flows with the release candidate in fresh directories.
Treat stale instructions and unverified required flows as release blockers.
Verify the published docs match the release before reporting rollout complete.

# Ubi development journey

For substantial development work, keep `docs/journey.json` current. Mark the
task you start as `active`, update its detail at meaningful checkpoints, and
mark it `done` only after verification. Use `blocked` for checks that still need
a device or another environment and `next` for proposed work. Keep details
brief and safe to display. Each card has a category and a phase (`0.3 preview`,
`Roadmap` for proposals, or `Foundations` for earlier work). Keep existing card
edits when updating progress. Check for user changes before saving, because
the live board writes to this same file. Leave the board untouched for
chat-only turns and read-only tasks.

The project hooks in `.codex/hooks.json` run the local journey dashboard.
Use `node scripts/journey.mjs` to reopen it manually. The page follows Git and
the checklist automatically. Do not store prompts, credentials, or test logs
in the checklist.
