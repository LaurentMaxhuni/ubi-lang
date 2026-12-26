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
