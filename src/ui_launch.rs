//! What a packaged desktop app does when it is opened without arguments.
use super::Error;
use std::path::PathBuf;

/// The database for this launch: the one from `--db`, or the app's own file in the
/// user's data folder. Apps that use no storage and apps without a name get none.
pub fn database(
    runtime: &crate::Runtime,
    entry: &str,
    app: Option<&str>,
    chosen: Option<PathBuf>,
) -> Result<Option<PathBuf>, Error> {
    if chosen.is_some() || !runtime.ui_uses_storage(entry) {
        return Ok(chosen);
    }
    let Some(app) = app else {
        return Err(Error(
            "this app saves data but has no name of its own. Start it with --db <file>, or package it with --app-name".into(),
        ));
    };
    let folder = data_folder(|name| std::env::var_os(name).map(PathBuf::from))
        .ok_or("Cannot find your data folder. Start the app with --db <file>")?
        .join("ubi-apps")
        .join(app);
    std::fs::create_dir_all(&folder)
        .map_err(|e| Error(format!("cannot create {}: {e}", folder.display())))?;
    Ok(Some(folder.join("data.sqlite")))
}

fn data_folder(variable: impl Fn(&str) -> Option<PathBuf>) -> Option<PathBuf> {
    let absolute = |name| variable(name).filter(|path| path.is_absolute());
    if cfg!(windows) {
        absolute("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        absolute("HOME").map(|home| home.join("Library/Application Support"))
    } else {
        absolute("XDG_DATA_HOME").or_else(|| absolute("HOME").map(|home| home.join(".local/share")))
    }
}

/// Run an app and show a failure where the user can see it. A double-clicked app has
/// no console on Windows 11 24H2 and newer, because of its manifest. Older versions
/// open one, so close it. Either way, report errors in a message box instead.
pub fn run<E: std::fmt::Display>(
    title: &str,
    start: impl FnOnce() -> Result<(), E>,
) -> Result<(), E> {
    let alone = close_own_console();
    let result = start();
    if let (true, Err(error)) = (alone, &result) {
        show_error(title, &error.to_string());
    }
    result
}

#[cfg(windows)]
fn close_own_console() -> bool {
    use std::io::IsTerminal;
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::Console::{FreeConsole, GetConsoleProcessList};
    if std::env::args_os().len() > 1 {
        return false;
    }
    // Without a console, only a parent that passed on its output has a handle here.
    if std::io::stderr().as_raw_handle().is_null() {
        return true;
    }
    if !std::io::stderr().is_terminal() {
        return false;
    }
    let mut processes = [0; 2];
    // SAFETY: the buffer holds the two entries its length promises.
    let count = unsafe { GetConsoleProcessList(processes.as_mut_ptr(), 2) };
    // A shell that started the app is attached to the same console.
    // SAFETY: FreeConsole has no preconditions.
    count == 1 && unsafe { FreeConsole() } != 0
}

#[cfg(windows)]
fn show_error(title: &str, message: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR};
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<_>>();
    let (title, message) = (wide(title), wide(message));
    // SAFETY: both strings are terminated and outlive this blocking call.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            message.as_ptr(),
            title.as_ptr(),
            MB_ICONERROR,
        );
    }
}

#[cfg(not(windows))]
fn close_own_console() -> bool {
    false
}

#[cfg(not(windows))]
fn show_error(_: &str, _: &str) {}

#[test]
fn data_folders_must_be_absolute() {
    let home = std::env::temp_dir();
    let folder = data_folder(|_| Some(home.clone())).unwrap();
    assert!(folder.starts_with(&home));
    assert_eq!(data_folder(|_| Some("relative".into())), None);
    assert_eq!(data_folder(|_| None), None);
}

#[test]
fn only_apps_that_save_get_a_default_database() {
    let runtime = |init: &str| {
        let mut compiler = crate::Compiler::new();
        let source = format!(
            "{init}\nexport fn update(model: int, event: int) -> int {{ model }}\nexport fn view(model: int) -> int {{ model }}\n"
        );
        compiler
            .add_source("main.ubi", source.into_bytes())
            .unwrap();
        compiler.runtime().unwrap()
    };
    let plain = runtime("export fn init() -> int { 0 }");
    assert_eq!(database(&plain, "main.ubi", None, None).unwrap(), None);
    // The UI never calls these, so they need no database.
    for helper in [
        "async fn onStart(store: Storage, model: int) -> int { model }",
        "export fn onStart(store: Storage, model: int) -> int { model }",
        "export fn onComplete(store: Storage, model: int) -> int { model }",
    ] {
        let unused = runtime(&format!("export fn init() -> int {{ 0 }}\n{helper}"));
        assert_eq!(database(&unused, "main.ubi", None, None).unwrap(), None);
    }
    let loads = runtime(
        "export fn init() -> int { 0 }\nexport async fn onStart(store: Storage, model: int) -> int { model }",
    );
    assert!(database(&loads, "main.ubi", None, None).is_err());
    let saves = runtime("export fn init(store: Storage) -> int { 0 }");
    let chosen = Some(PathBuf::from("mine.sqlite"));
    assert_eq!(
        database(&saves, "main.ubi", None, chosen.clone()).unwrap(),
        chosen
    );
    let unnamed = database(&saves, "main.ubi", None, None).unwrap_err();
    assert!(unnamed.to_string().contains("--app-name"));
}
