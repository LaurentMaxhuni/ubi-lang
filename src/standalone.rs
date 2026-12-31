use std::path::{Path, PathBuf};

#[derive(Default, Debug)]
pub(crate) struct Branding {
    pub name: Option<String>,
    pub icon: Option<PathBuf>,
    pub msi: bool,
    pub version: Option<String>,
    pub publisher: Option<String>,
}

pub(crate) fn valid_name(s: &str) -> bool {
    let reserved = [
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
        "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    s.len() <= 60
        && s.starts_with(|c: char| c.is_ascii_alphanumeric())
        && !s.ends_with([' ', '.'])
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || " ._-".contains(c))
        && !reserved.iter().any(|r| {
            s.split('.')
                .next()
                .unwrap()
                .trim_end()
                .eq_ignore_ascii_case(r)
        })
}

impl Branding {
    /// The name that tells this app apart from others: `--app-name`, or the project's own
    /// name. Starters made before 0.5 share a name, so theirs doesn't count.
    pub fn app(&self, root: &Path) -> Result<Option<String>, String> {
        if self.name.is_some() {
            return Ok(self.name.clone());
        }
        Ok(crate::project::name(root)?.filter(|name| {
            valid_name(name) && !matches!(name.as_str(), "ubi-desktop" | "ubi-universal")
        }))
    }

    pub fn validate(&self, standalone: bool) -> Result<(), String> {
        if !standalone && (self.name.is_some() || self.icon.is_some() || self.msi) {
            return Err("app branding and --msi require --standalone".into());
        }
        if !self.msi && (self.version.is_some() || self.publisher.is_some()) {
            return Err("--app-version and --publisher require --msi".into());
        }
        if self.msi && self.name.is_none() {
            return Err("--msi requires --app-name".into());
        }
        for s in self.name.iter().chain(self.publisher.iter()) {
            if !valid_name(s) {
                return Err("invalid app name or publisher: use a portable name of 1-60 ASCII letters, digits, spaces, dots, underscores or hyphens".into());
            }
        }
        if let Some(v) = &self.version {
            let fields = v.split('.').collect::<Vec<_>>();
            if fields.len() != 3
                || fields.iter().zip([255, 255, 65535]).any(|(s, max)| {
                    s.is_empty()
                        || !s.bytes().all(|b| b.is_ascii_digit())
                        || s.parse::<u32>().map_or(true, |n| n > max)
                })
            {
                return Err("--app-version requires major.minor.build within 255.255.65535".into());
            }
        }
        if (self.msi || self.icon.is_some()) && !cfg!(windows) {
            return Err("--msi and --icon require a Windows build host".into());
        }
        Ok(())
    }

    pub fn icon_flag(&self, dir: &Path) -> Result<Option<String>, String> {
        let Some(icon) = &self.icon else {
            return Ok(None);
        };
        let meta = icon
            .metadata()
            .map_err(|e| format!("cannot inspect icon: {e}"))?;
        if !meta.is_file() || meta.len() > 4 * 1024 * 1024 {
            return Err("expected a Windows ICO file up to 4 MiB".into());
        }
        let data = std::fs::read(icon).map_err(|e| format!("cannot read icon: {e}"))?;
        let path = dir.join("app.res");
        std::fs::write(&path, icon_resources(&data)?)
            .map_err(|e| format!("cannot write icon resources: {e}"))?;
        Ok(Some(format!("-Clink-arg={}", path.display())))
    }

    pub fn installer(&self, dir: &Path, artifact: &Path) -> Result<Option<Vec<u8>>, String> {
        if !self.msi {
            return Ok(None);
        }
        let staged = dir.join("payload.exe");
        std::fs::copy(artifact, &staged).map_err(|e| format!("cannot stage executable: {e}"))?;
        let mut cmd = std::process::Command::new(
            PathBuf::from(std::env::var_os("SystemRoot").ok_or("missing SystemRoot")?)
                .join(r"System32\WindowsPowerShell\v1.0\powershell.exe"),
        );
        cmd.current_dir(dir)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                include_str!("windows-package.ps1"),
            ])
            .env("UBI_APP_NAME", self.name.as_deref().unwrap_or("ubi-app"))
            .env(
                "UBI_APP_VERSION",
                self.version.as_deref().unwrap_or("1.0.0"),
            )
            .env(
                "UBI_APP_PUBLISHER",
                self.publisher.as_deref().unwrap_or("Ubi"),
            );
        let output = cmd
            .output()
            .map_err(|e| format!("cannot launch Windows packaging: {e}"))?;
        if !output.status.success() {
            return Err(format!(
                "Windows packaging failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }

        std::fs::read(dir.join("app.msi"))
            .map(Some)
            .map_err(|e| format!("cannot read installer: {e}"))
    }
}

/// Windows 11 24H2 and newer read this. A double-clicked app then starts without
/// a console, and shells still wait for it and show its output. Older versions
/// ignore the setting, and the app closes its console after starting.
#[cfg(windows)]
const APP_MANIFEST: &[u8] = br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges>
    <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
  </requestedPrivileges></security></trustInfo>
  <application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings>
    <consoleAllocationPolicy xmlns="http://schemas.microsoft.com/SMI/2024/WindowsSettings">detached</consoleAllocationPolicy>
  </windowsSettings></application>
</assembly>
"#;

/// Mark a desktop executable so that opening it does not show a console.
#[cfg(windows)]
pub(crate) fn hide_console(executable: &Path) -> Result<(), String> {
    use std::{ffi::c_void, os::windows::ffi::OsStrExt};
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn BeginUpdateResourceW(file: *const u16, delete_existing: i32) -> *mut c_void;
        fn UpdateResourceW(
            update: *mut c_void,
            kind: *const u16,
            name: *const u16,
            language: u16,
            data: *const c_void,
            size: u32,
        ) -> i32;
        fn EndUpdateResourceW(update: *mut c_void, discard: i32) -> i32;
    }
    const RT_MANIFEST: usize = 24;
    const PROCESS_MANIFEST: usize = 1;
    const ENGLISH: u16 = 0x409;
    let path: Vec<u16> = executable.as_os_str().encode_wide().chain([0]).collect();
    let error = || {
        let error = std::io::Error::last_os_error();
        Err(format!("cannot add the app manifest: {error}"))
    };
    // SAFETY: the path is terminated and the manifest is static. Resource ids are
    // passed as pointers by design. The handle is closed exactly once.
    unsafe {
        let update = BeginUpdateResourceW(path.as_ptr(), 0);
        if update.is_null() {
            return error();
        }
        let added = UpdateResourceW(
            update,
            RT_MANIFEST as *const u16,
            PROCESS_MANIFEST as *const u16,
            ENGLISH,
            APP_MANIFEST.as_ptr().cast(),
            APP_MANIFEST.len() as u32,
        ) != 0;
        if !added {
            let failed = error();
            EndUpdateResourceW(update, 1);
            return failed;
        }
        if EndUpdateResourceW(update, 0) == 0 {
            return error();
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub(crate) fn hide_console(_: &Path) -> Result<(), String> {
    Ok(())
}

// The Windows linker takes a .res stream of aligned RT_ICON images and an
// RT_GROUP_ICON directory with resource IDs in place of the ICO file offsets.
fn icon_resources(data: &[u8]) -> Result<Vec<u8>, String> {
    fn entry(out: &mut Vec<u8>, kind: u16, id: u16, bytes: &[u8]) {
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
    if data.len() < 6 || data[..4] != [0, 0, 1, 0] {
        return Err("invalid ICO header".into());
    }
    let count = u16::from_le_bytes([data[4], data[5]]) as usize;
    let end = 6 + 16 * count;
    if !(1..=256).contains(&count) || end > data.len() {
        return Err("invalid ICO directory".into());
    }
    let mut group = data[..6].to_vec();
    let mut out = Vec::new();
    entry(&mut out, 0, 0, &[]);
    for (i, item) in data[6..end].as_chunks::<16>().0.iter().enumerate() {
        let size = u32::from_le_bytes(item[8..12].try_into().unwrap()) as usize;
        let offset = u32::from_le_bytes(item[12..16].try_into().unwrap()) as usize;
        let bytes = data
            .get(offset..offset.saturating_add(size))
            .ok_or("ICO image outside file")?;
        if offset < end
            || size < 8
            || out.len() + size > 5 * 1024 * 1024
            || !(bytes.starts_with(b"\x89PNG\r\n\x1a\n")
                || (size >= 40 && bytes[..4] == [40, 0, 0, 0]))
        {
            return Err("invalid ICO image".into());
        }
        let id = (i + 1) as u16;
        entry(&mut out, 3, id, bytes);
        group.extend(&item[..12]);
        group.extend(id.to_le_bytes());
    }
    entry(&mut out, 14, 1, &group);
    Ok(out)
}
