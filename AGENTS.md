# DEV FIRST

- Base contributor work on `dev`. Open and merge contributor PRs into `dev`, even if an issue, template or GitHub default points to `main`.
- Before merging, verify the live base branch, head repository, head branch and reviewed commit. If a contributor PR targets `main`, retarget it to `dev`, review the updated diff and wait for CI on the new base.
- Only merge into `main` through an explicitly authorized promotion PR from this repository's `dev` branch. A request to merge a contributor PR does not authorize a promotion. Wait for required checks to pass.
