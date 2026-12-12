import { randomUUID } from "node:crypto";
import { constants } from "node:fs";
import { lstat, open, rename, unlink } from "node:fs/promises";
import { dirname, isAbsolute, join } from "node:path";

const limit = 4 * 1024 * 1024;
const ok = value => JSON.stringify({tag:"Ok", values:[value]});
const failed = JSON.stringify({tag:"Err", values:[{tag:"Failure", values:["File operation failed"]}]});

// The host selects files in trusted directories. Keys never become paths.
export function createFileStorage(factory, paths, {readOnly = false} = {}) {
  if (typeof readOnly !== "boolean") throw new TypeError("Expected a boolean readOnly setting");
  const allowed = new Map(Object.entries(paths));
  for (const path of allowed.values()) {
    if (!isAbsolute(path)) throw new TypeError("File storage needs absolute paths");
  }

  async function lookup(key) {
    const path = allowed.get(key);
    if (!path) throw new Error("Unknown file key");
    const info = await lstat(path).catch(error => {
      if (error.code !== "ENOENT") throw error;
    });
    if (info && !info.isFile()) throw new Error("Expected a regular file");
    return {path, info};
  }

  return factory({
    async get(key) {
      try {
        const {path, info} = await lookup(key);
        if (!info) return ok({tag:"None"});
        if (info.size > limit) return failed;
        const file = await open(path, constants.O_RDONLY | constants.O_NOFOLLOW | constants.O_NONBLOCK);
        try {
          const current = await file.stat();
          if (!current.isFile() || current.dev !== info.dev || current.ino !== info.ino) return failed;
          const bytes = Buffer.alloc(info.size + 1);
          let offset = 0;
          while (offset < bytes.length) {
            const {bytesRead} = await file.read(bytes, offset, bytes.length - offset);
            if (!bytesRead) break;
            offset += bytesRead;
          }
          if (offset !== info.size) return failed;
          const value = new TextDecoder("utf-8", {fatal:true, ignoreBOM:true}).decode(bytes.subarray(0, offset));
          return ok({tag:"Some", value});
        } finally {
          await file.close();
        }
      } catch { return failed; }
    },
    async set(key, value) {
      if (readOnly || Buffer.byteLength(value) > limit) return failed;
      try {
        const {path, info} = await lookup(key);
        const tmp = join(dirname(path), ".ubi-" + randomUUID());
        const file = await open(tmp, "wx", info ? info.mode & 0o600 : 0o600);
        try {
          try {
            await file.writeFile(value, "utf8");
            await file.sync();
          } finally {
            await file.close();
          }
          await rename(tmp, path);
        } catch (error) {
          await unlink(tmp).catch(() => {});
          throw error;
        }
        return ok(null);
      } catch { return failed; }
    },
    async remove() { return failed; },
  });
}
