use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use ubi_lang::{Compiler, DeclarationSummary};

const HOST: &str = concat!(
    include_str!("../std/storage/sqlite.mjs"),
    "\n",
    include_str!("serve.mjs")
);

pub(super) fn start(
    compiler: &Compiler,
    entry: &str,
    output: &Path,
    port: u16,
    database: Option<PathBuf>,
) -> Result<u8, String> {
    let expected = "serve expects export fn handle(req: Request) -> Response from @ubi/server, optionally with a second store: Storage parameter and effects(storage)";
    let inspection = compiler.inspect().map_err(|_| "cannot inspect API")?;
    let handler = inspection
        .modules
        .iter()
        .find(|module| module.id == entry)
        .and_then(|module| module.exports.iter().find(|item| item.name == "handle"))
        .filter(|item| item.type_parameters.is_empty())
        .ok_or(expected)?;
    let DeclarationSummary::Function {
        parameters,
        return_type,
        effects,
        ..
    } = &handler.declaration
    else {
        return Err(expected.into());
    };
    let storage = match parameters.as_slice() {
        [req] if req.ty == "ubi_modules/@ubi/server/lib.ubi::Request" && effects.is_empty() => {
            false
        }
        [req, store]
            if req.ty == "ubi_modules/@ubi/server/lib.ubi::Request"
                && store.ty == "Storage"
                && effects == &["storage"] =>
        {
            true
        }
        _ => return Err(expected.into()),
    };
    if return_type != "ubi_modules/@ubi/server/lib.ubi::Response" {
        return Err(expected.into());
    }
    if !storage && database.is_some() {
        return Err("--db requires a handle function with Storage".into());
    }
    let dir = output.canonicalize().map_err(|e| e.to_string())?;
    let mut node = Command::new("node");
    node.args(["--input-type=module", "--eval", HOST, "--"])
        .arg(dir.join(entry).with_extension("mjs"))
        .arg(port.to_string());
    if storage {
        node.arg(dir.join(".ubi-host.mjs"))
            .arg(database.unwrap_or_else(|| ":memory:".into()));
    }
    let mut child = node
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot start Node.js for serve: {e}"))?;
    // Hold the pipe open during wait. EOF stops the listener if the CLI dies.
    let _lifetime = child.stdin.take();
    let status = child.wait().map_err(|e| e.to_string())?;
    Ok(u8::from(!status.success()))
}
