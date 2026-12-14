import { copyFileSync, readdirSync } from "node:fs";
import { join, sep } from "node:path";

// Next's Windows export nests route segments that the client prefetches
// as a single dotted filename. Keep the original files for direct loads.
const root = "out";
for (const file of readdirSync(root, { recursive: true })) {
  const parts = file.split(sep);
  const start = parts.findIndex(part => part === "__next.docs" || part === "__next.examples");
  if (start < 0 || parts.at(-1) !== "__PAGE__.txt") continue;
  const alias = join(root, ...parts.slice(0, start), parts.slice(start).join("."));
  copyFileSync(join(root, file), alias);
}
