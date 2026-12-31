//! The Windows manifest linked into this CLI and the desktop apps it makes.
//! `build.rs` includes this file too, so it can only use the standard library.

/// Windows 11 24H2 and newer read the console policy. Under `detached`, a
/// double-clicked app starts without a console, and shells still wait for it and
/// show its output. Older versions ignore the setting, and the app closes its
/// console after starting.
const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges>
    <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
  </requestedPrivileges></security></trustInfo>
  <application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings>
    <consoleAllocationPolicy xmlns="http://schemas.microsoft.com/SMI/2024/WindowsSettings">POLICY
  </windowsSettings></application>
</assembly>
"#;

/// The CLI keeps the normal policy. The space makes both the same length, so a
/// packaged copy of the CLI can switch without moving anything in the file.
pub const CLI: &str = "default</consoleAllocationPolicy> ";
pub const APP: &str = "detached</consoleAllocationPolicy>";

/// A linker resource file holding the manifest with the given policy.
pub fn resources(policy: &str) -> Vec<u8> {
    let mut out = Vec::new();
    resource(&mut out, 0, 0, &[]);
    resource(
        &mut out,
        24,
        1,
        MANIFEST.replace("POLICY", policy).as_bytes(),
    );
    out
}

/// Adds one aligned entry to a `.res` stream. The first must be empty, with kind 0.
pub fn resource(out: &mut Vec<u8>, kind: u16, id: u16, bytes: &[u8]) {
    out.extend((bytes.len() as u32).to_le_bytes());
    out.extend(32u32.to_le_bytes());
    for n in [
        0xffff,
        kind,
        0xffff,
        id,
        0,
        0,
        if kind == 0 { 0 } else { 0x1030 },
        0,
        0,
        0,
        0,
        0,
    ] {
        out.extend(n.to_le_bytes());
    }
    out.extend(bytes);
    out.resize(out.len().next_multiple_of(4), 0);
}
