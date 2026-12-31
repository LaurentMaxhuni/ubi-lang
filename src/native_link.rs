//! Links a program's object file with a small runtime, without starting rustc.
//!
//! The runtime is a static library that holds all it needs from Rust. Compiling it takes
//! longer than everything else together, so it is compiled once and kept.
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const RUNTIME: &str = concat!(
    "#![allow(dead_code)]\n",
    include_str!("native_runtime.rs.in"),
    include_str!("numeric.rs")
);
const LIBRARY: &str = if cfg!(target_env = "msvc") {
    "runtime.lib"
} else {
    "libruntime.a"
};

/// Links `object`, then passes the program to `keep` before removing it.
pub(crate) fn link(
    object: &[u8],
    cache: &Path,
    name: &str,
    keep: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("cannot use {}: {e}", cache.display());
    if !cache.is_absolute() {
        return Err("the build cache needs an absolute folder. Set UBI_HOME".into());
    }
    fs::create_dir_all(cache).map_err(fail)?;
    let lock = File::create(cache.join("lock")).map_err(fail)?;
    lock.lock().map_err(fail)?;
    let runtime = runtime(cache)?;
    let libraries = fs::read_to_string(runtime.join("libraries")).map_err(fail)?;
    // Building takes turns, so one folder is enough.
    let stage = cache.join("program");
    fs::create_dir_all(&stage).map_err(fail)?;
    let (input, program) = (stage.join("program.o"), stage.join(name));
    fs::write(&input, object).map_err(fail)?;

    let mut linker = linker()?;
    linker.arg(&input).arg(runtime.join(LIBRARY));
    linker.args(libraries.split_whitespace());
    if cfg!(target_env = "msvc") {
        let mut out = std::ffi::OsString::from("/OUT:");
        out.push(&program);
        linker.args(["/NOLOGO", "/SUBSYSTEM:CONSOLE", "/OPT:REF,NOICF"]);
        linker.arg(out);
    } else {
        if cfg!(target_os = "linux") {
            // Cranelift's objects do not say that they need no executable stack.
            linker.args(["-Wl,-z,noexecstack", "-Wl,--gc-sections"]);
        }
        linker.arg("-o").arg(&program);
    }
    run(&mut linker, "the linker")?;
    let kept = keep(&program);
    let _ = fs::remove_dir_all(&stage);
    kept
}

/// The folder with the compiled runtime. The caller holds the lock.
fn runtime(cache: &Path) -> Result<PathBuf, String> {
    let fail = |e: std::io::Error| format!("cannot use {}: {e}", cache.display());
    let ready = cache.join(format!(
        "{}-{}-{}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::ARCH,
        std::env::consts::OS
    ));
    let source = |folder: &Path| folder.join("runtime.rs");
    if fs::read(source(&ready)).is_ok_and(|text| text == RUNTIME.as_bytes()) {
        return Ok(ready);
    }
    // Renaming a finished folder means a stopped build leaves nothing half done.
    let stage = cache.join("stage");
    let _ = fs::remove_dir_all(&stage);
    fs::create_dir(&stage).map_err(fail)?;
    fs::write(source(&stage), RUNTIME).map_err(fail)?;
    let output = run(
        Command::new("rustc").current_dir(&stage).args([
            "--edition=2021",
            "-O",
            "--crate-type=staticlib",
            "--print=native-static-libs",
            "runtime.rs",
            "-o",
            LIBRARY,
        ]),
        "rustc",
    )?;
    let notes = String::from_utf8_lossy(&output.stderr);
    let libraries = notes
        .lines()
        .find_map(|line| line.split_once("native-static-libs: "))
        .ok_or("rustc did not list the system libraries")?
        .1;
    fs::write(stage.join("libraries"), libraries).map_err(fail)?;
    if ready.exists() {
        fs::remove_dir_all(&ready).map_err(fail)?;
    }
    fs::rename(&stage, &ready).map_err(fail)?;
    Ok(ready)
}

#[cfg(target_env = "msvc")]
fn linker() -> Result<Command, String> {
    // Git for Windows has another `link` on PATH, so ask for Microsoft's.
    find_msvc_tools::find(std::env::consts::ARCH, "link.exe")
        .ok_or_else(|| "Microsoft's linker was not found".into())
}

#[cfg(not(target_env = "msvc"))]
fn linker() -> Result<Command, String> {
    Ok(Command::new("cc"))
}

fn run(command: &mut Command, name: &str) -> Result<Output, String> {
    let output = command
        .output()
        .map_err(|e| format!("cannot launch {name}: {e}"))?;
    if output.status.success() {
        return Ok(output);
    }
    Err(format!(
        "{name} failed: {}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    ))
}
