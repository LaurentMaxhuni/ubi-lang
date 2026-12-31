//! Standalone apps without a Rust toolchain. A packaged app is a copy of this
//! CLI followed by the checked Ubi sources, their length and a marker.
use serde::{Deserialize, Serialize};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use ubi_lang::Compiler;

const MARKER: &[u8; 16] = b"UBI-APP-BUNDLE-1";
const FOOTER: u64 = 24;
const MAX_PAYLOAD: u64 = 64 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Kind {
    Desktop,
    Server,
    Cli,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Bundle {
    kind: Kind,
    entry: String,
    title: String,
    /// Names the folder for the app's own data. Unknown for a shared starter name.
    #[serde(default)]
    app: Option<String>,
    sources: Vec<(String, String)>,
}

/// Fonts compiled into the native renderer. Their licenses require these notices
/// in every copy, including packaged apps. Keep in step with ubi-ui-render.
#[cfg(feature = "native-ui")]
const FONT_NOTICES: &[(&str, &str)] = &[
    ("inter", include_str!("../ubi-ui/assets/OFL.txt")),
    (
        "manrope",
        include_str!("../ubi-ui/docs/public/fonts/manrope.LICENSE.txt"),
    ),
    (
        "space-grotesk",
        include_str!("../ubi-ui/docs/public/fonts/space-grotesk.LICENSE.txt"),
    ),
    (
        "dm-sans",
        include_str!("../ubi-ui/docs/public/fonts/dm-sans.LICENSE.txt"),
    ),
    (
        "outfit",
        include_str!("../ubi-ui/docs/public/fonts/outfit.LICENSE.txt"),
    ),
    (
        "sora",
        include_str!("../ubi-ui/docs/public/fonts/sora.LICENSE.txt"),
    ),
    (
        "nunito",
        include_str!("../ubi-ui/docs/public/fonts/nunito.LICENSE.txt"),
    ),
    (
        "plus-jakarta-sans",
        include_str!("../ubi-ui/docs/public/fonts/plus-jakarta-sans.LICENSE.txt"),
    ),
    (
        "figtree",
        include_str!("../ubi-ui/docs/public/fonts/figtree.LICENSE.txt"),
    ),
    (
        "quicksand",
        include_str!("../ubi-ui/docs/public/fonts/quicksand.LICENSE.txt"),
    ),
    (
        "playfair-display",
        include_str!("../ubi-ui/docs/public/fonts/playfair-display.LICENSE.txt"),
    ),
    (
        "lora",
        include_str!("../ubi-ui/docs/public/fonts/lora.LICENSE.txt"),
    ),
    (
        "merriweather",
        include_str!("../ubi-ui/docs/public/fonts/merriweather.LICENSE.txt"),
    ),
    (
        "source-serif-4",
        include_str!("../ubi-ui/docs/public/fonts/source-serif-4.LICENSE.txt"),
    ),
    (
        "ibm-plex-mono",
        include_str!("../ubi-ui/docs/public/fonts/ibm-plex-mono.LICENSE.txt"),
    ),
    (
        "jetbrains-mono",
        include_str!("../ubi-ui/docs/public/fonts/jetbrains-mono.LICENSE.txt"),
    ),
    (
        "space-mono",
        include_str!("../ubi-ui/docs/public/fonts/space-mono.LICENSE.txt"),
    ),
];
#[cfg(not(feature = "native-ui"))]
const FONT_NOTICES: &[(&str, &str)] = &[];

pub(crate) fn licenses() -> String {
    let mut text = format!(
        "Ubi is licensed under MIT or Apache-2.0, at your option.\n\n{}\n{}",
        include_str!("../LICENSE-MIT"),
        include_str!("../LICENSE-APACHE")
    );
    for (name, notice) in FONT_NOTICES {
        text.push_str(&format!("\n==== Bundled font: {name} ====\n\n{notice}\n"));
    }
    text.push('\n');
    text.push_str(include_str!("../THIRD-PARTY-LICENSES.txt"));
    text
}

/// Desktop bundles need the renderer in this binary.
pub(crate) const DESKTOP: bool = cfg!(feature = "native-ui");

pub(crate) fn executable(
    compiler: &Compiler,
    entry: &str,
    kind: Kind,
    app: Option<&str>,
) -> Result<Vec<u8>, String> {
    let sources = compiler
        .source_revisions()
        .into_iter()
        .map(|module| {
            let bytes = compiler
                .source_bytes(&module.id)
                .ok_or("missing Ubi source")?;
            let text = std::str::from_utf8(bytes).map_err(|_| "invalid UTF-8")?;
            Ok((module.id, text.to_owned()))
        })
        .collect::<Result<_, String>>()?;
    let payload = serde_json::to_vec(&Bundle {
        kind,
        entry: entry.into(),
        title: app.unwrap_or("Ubi UI").into(),
        app: app.map(str::to_owned),
        sources,
    })
    .map_err(|e| e.to_string())?;
    let path = std::env::current_exe().map_err(|e| format!("cannot locate Ubi: {e}"))?;
    let mut bytes = std::fs::read(path).map_err(|e| format!("cannot read Ubi: {e}"))?;
    if kind == Kind::Desktop && cfg!(windows) {
        hide_console(&mut bytes);
    }
    bytes.extend(&payload);
    bytes.extend((payload.len() as u64).to_le_bytes());
    bytes.extend(MARKER);
    Ok(bytes)
}

/// Switches the manifest of a copied CLI, so that opening the app shows no console.
/// Changing it here lets the caller write the executable once. Virus scanners check
/// every new version of an executable, so editing the written file costs another scan.
fn hide_console(cli: &mut [u8]) {
    use crate::app_manifest::{APP, CLI};
    // Resources follow the program's own constants, which include this text too.
    if let Some(at) = cli.windows(CLI.len()).rposition(|b| b == CLI.as_bytes()) {
        cli[at..at + APP.len()].copy_from_slice(APP.as_bytes());
    }
}

/// Return the app embedded in this executable, or None for the plain CLI.
pub(crate) fn embedded() -> Result<Option<Bundle>, String> {
    // The CLI must still start if its own file cannot be read.
    let Ok(path) = std::env::current_exe() else {
        return Ok(None);
    };
    read(&path)
}

fn read(path: &Path) -> Result<Option<Bundle>, String> {
    let Ok(mut file) = std::fs::File::open(path) else {
        return Ok(None);
    };
    let mut load = || -> std::io::Result<Option<Vec<u8>>> {
        let size = file.metadata()?.len();
        if size < FOOTER {
            return Ok(None);
        }
        file.seek(SeekFrom::Start(size - FOOTER))?;
        let mut footer = [0; FOOTER as usize];
        file.read_exact(&mut footer)?;
        if footer[8..] != MARKER[..] {
            return Ok(None);
        }
        let length = u64::from_le_bytes(footer[..8].try_into().unwrap());
        if length > MAX_PAYLOAD || length > size - FOOTER {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        file.seek(SeekFrom::Start(size - FOOTER - length))?;
        let mut payload = vec![0; length as usize];
        file.read_exact(&mut payload)?;
        Ok(Some(payload))
    };
    load()
        .map_err(|e| format!("cannot read embedded app: {e}"))?
        .map(|bytes| {
            serde_json::from_slice(&bytes).map_err(|e| format!("invalid embedded app: {e}"))
        })
        .transpose()
}

/// Run the embedded app and return its exit code.
pub(crate) fn run(bundle: Bundle) -> Result<u8, String> {
    if std::env::args_os().skip(1).eq(["--licenses"]) {
        print!("{}", licenses());
        return Ok(0);
    }
    let mut compiler = Compiler::new();
    for (id, text) in &bundle.sources {
        compiler
            .add_source(id, text.as_bytes().to_vec())
            .map_err(|e| format!("{e:?}"))?;
    }
    if bundle.kind == Kind::Cli {
        return Ok(crate::cli::program::run(&compiler, &bundle.entry));
    }
    let args = std::env::args_os()
        .skip(1)
        .map(|arg| {
            arg.into_string()
                .map_err(|_| "arguments must be valid Unicode")
        })
        .collect::<Result<Vec<_>, _>>()?;
    match bundle.kind {
        Kind::Server => serve(&compiler, &bundle.entry, args),
        #[cfg(feature = "native-ui")]
        Kind::Desktop => {
            ubi_lang::ui::launch::run(&bundle.title.clone(), || desktop(&compiler, bundle, args))
        }
        #[cfg(not(feature = "native-ui"))]
        Kind::Desktop => desktop(&compiler, bundle, args),
        Kind::Cli => unreachable!(),
    }
    .map(|()| 0)
}

fn serve(compiler: &Compiler, entry: &str, args: Vec<String>) -> Result<(), String> {
    let mut args = args.into_iter();
    let (mut port, mut db, mut origins, mut shutdown) = (3000, None, Vec::new(), false);
    let mut limits = ubi_lang::serve::Limits::default();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--port" => {
                port = args
                    .next()
                    .and_then(|s| s.parse().ok())
                    .ok_or("invalid port")?
            }
            "--max-body" => {
                limits.max_body = args
                    .next()
                    .and_then(|s| s.parse().ok())
                    .ok_or("invalid byte limit")?
            }
            "--max-steps" => {
                limits.max_steps =
                    ubi_lang::serve::Limits::parse_steps(args.next().as_deref())?
            }
            "--allow-origin" => origins.push(args.next().ok_or("missing origin")?),
            "--db" if db.is_none() => db = Some(args.next().ok_or("missing database")?.into()),
            "--shutdown-stdin" => shutdown = true,
            _ => return Err(format!(
                "unexpected argument {arg}; expected --port, --db, --allow-origin, --max-body, --max-steps or --shutdown-stdin"
            )),
        }
    }
    ubi_lang::serve::start(compiler, entry, port, db, origins, limits, shutdown).map(|_| ())
}

#[cfg(feature = "native-ui")]
fn desktop(compiler: &Compiler, bundle: Bundle, args: Vec<String>) -> Result<(), String> {
    use ubi_lang::ui::{launch, platform, NativeApplication};
    let mut args = args.into_iter();
    let (mut origins, mut db, mut smoke, mut check) = (Vec::new(), None, false, false);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--allow-origin" => origins.push(args.next().ok_or("missing origin")?),
            "--db" if db.is_none() => {
                db = Some(std::path::PathBuf::from(
                    args.next().ok_or("missing database")?,
                ))
            }
            "--smoke" => smoke = true,
            "--check" => check = true,
            _ => {
                return Err(format!(
                    "unexpected argument {arg}; expected --allow-origin, --db, --check or --smoke"
                ))
            }
        }
    }
    let runtime = compiler.runtime().map_err(|e| format!("{e:?}"))?;
    let db = launch::database(&runtime, &bundle.entry, bundle.app.as_deref(), db)
        .map_err(|e| e.to_string())?;
    let app =
        NativeApplication::with_services(runtime, bundle.entry, None, db.as_deref(), &origins)
            .map_err(|e| e.to_string())?;
    if check {
        return Ok(());
    }
    platform::run(
        app,
        platform::Options {
            title: bundle.title,
            smoke,
            ..Default::default()
        },
    )
    .map_err(|e| e.to_string())
}

#[cfg(not(feature = "native-ui"))]
fn desktop(_: &Compiler, _: Bundle, _: Vec<String>) -> Result<(), String> {
    Err("this app needs a Ubi build with native UI".into())
}

#[test]
fn hiding_the_console_changes_only_the_last_manifest() {
    use crate::app_manifest::{resources, APP, CLI};
    assert_eq!(APP.len(), CLI.len());
    let mut cli = [CLI.as_bytes(), &resources(CLI), b"code"].concat();
    hide_console(&mut cli);
    assert_eq!(cli, [CLI.as_bytes(), &resources(APP), b"code"].concat());
}

#[test]
fn reads_only_complete_bundles() {
    let path = std::env::temp_dir().join(format!("ubi-bundle-{}", std::process::id()));
    let load = |bytes: &[u8]| {
        std::fs::write(&path, bytes).unwrap();
        read(&path)
    };
    assert!(load(b"plain").unwrap().is_none());
    assert!(load(&[0; 64]).unwrap().is_none());
    let mut bytes = b"exe".to_vec();
    let payload = br#"{"kind":"Server","entry":"main.ubi","title":"","sources":[]}"#;
    bytes.extend(payload);
    bytes.extend((payload.len() as u64).to_le_bytes());
    bytes.extend(MARKER);
    assert_eq!(load(&bytes).unwrap().unwrap().entry, "main.ubi");
    let end = bytes.len() - 24;
    bytes[end..end + 8].copy_from_slice(&u64::MAX.to_le_bytes());
    assert!(load(&bytes).is_err());
    std::fs::remove_file(path).unwrap();
}
