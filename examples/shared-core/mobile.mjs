import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../../", import.meta.url));
const platform = process.argv[2];
if (!["android", "ios"].includes(platform)) throw Error("Expected android or ios");
const src = join(root, "examples", "shared-core");
const out = join(root, "target", "shared-core", platform);
const run = (command, args) => execFileSync(command, args, { stdio: "inherit", cwd: root });
const flags = ["--edition=2021", "-O", "-Cpanic=abort", join(out, "bridge.rs")];
if (platform === "android") {
    const ndk = process.env.ANDROID_NDK_HOME;
    if (!ndk) throw Error("Set ANDROID_NDK_HOME to your Android NDK directory");
    const host = { win32: "windows", linux: "linux", darwin: "darwin" }[process.platform];
    const clang = join(ndk, "toolchains", "llvm", "prebuilt", host + "-x86_64",
        "bin", process.platform === "win32" ? "clang.exe" : "clang");
    flags.push("--target=aarch64-linux-android", "--crate-type=cdylib",
        "-Clinker=" + clang, "-Clink-arg=--target=aarch64-linux-android24",
        "-Clink-arg=-Wl,-z,max-page-size=16384", "-o", join(out, "libpriority.so"));
} else {
    flags.push("--target=aarch64-apple-ios", "--crate-type=staticlib", "-o", join(out, "libpriority.a"));
}
mkdirSync(out, { recursive: true });
run(process.env.UBI || "ubi", ["build", "priority.ubi", "--root", src, "--backend", "rust", "--out-dir", out]);
copyFileSync(join(src, "bridge.rs"), join(out, "bridge.rs"));
run("rustc", flags);
