//! Native phone preview. Only checked snapshots and registered UI events cross the wire.
include!("mobile/screen.rs");

use axum::{
    body::Bytes,
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::post,
    Router,
};
use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Mutex},
    time::Duration,
};
use ubi_lang::{terminal, Compiler, Runtime};

struct Session {
    entry: String,
    runtime: Runtime,
    screen: Screen,
    revision: u64,
}

impl Session {
    fn start(compiler: &Compiler, entry: &str) -> Result<Self, String> {
        super::check_ui(compiler, entry)?;
        let runtime = compiler.runtime().map_err(|_| "invalid preview")?;
        let model = runtime
            .invoke(entry, "init", &[])
            .map_err(|e| e.to_string())?;
        let mut screen = Screen::default();
        Self::render(&mut screen, &runtime, entry, model)?;
        Ok(Self {
            entry: entry.into(),
            runtime,
            screen,
            revision: 1,
        })
    }

    fn render(
        screen: &mut Screen,
        runtime: &Runtime,
        entry: &str,
        model: Value,
    ) -> Result<(), String> {
        let view = runtime
            .invoke(entry, "view", std::slice::from_ref(&model))
            .map_err(|e| e.to_string())?;
        screen.reply = screen.snapshot(model, view).map_err(|e| e.to_string())?;
        Ok(())
    }

    fn reload(&mut self, compiler: &Compiler) -> Result<(), String> {
        super::check_ui(compiler, &self.entry)?;
        let next = compiler.runtime().map_err(|_| "invalid preview")?;
        let model = self.screen.model.clone();
        Self::render(&mut self.screen, &next, &self.entry, model)?;
        self.runtime = next;
        self.revision += 1;
        Ok(())
    }

    fn exchange(&mut self, request: Value) -> Result<Option<Value>, String> {
        let revision = request["revision"].as_u64().ok_or("Missing revision")?;
        // Never dispatch a stale event against newly rebound controls.
        if revision == self.revision {
            let Some(event) = request.get("event") else {
                return Ok(None);
            };
            let event = self.screen.event(event).map_err(|e| e.to_string())?;
            let next = self
                .runtime
                .invoke(&self.entry, "update", &[self.screen.model.clone(), event])
                .map_err(|e| e.to_string())?;
            Self::render(&mut self.screen, &self.runtime, &self.entry, next)?;
        }
        let snapshot: Value =
            serde_json::from_slice(self.screen.reply.as_bytes()).map_err(|e| e.to_string())?;
        Ok(Some(json!({"revision":self.revision, "screen":snapshot})))
    }
}

fn router(session: Arc<Mutex<Session>>, token: String) -> Router {
    Router::new()
        .route(
            "/screen",
            post(move |headers: HeaderMap, body: Bytes| {
                let session = session.clone();
                let token = token.clone();
                async move {
                    if headers.contains_key("origin")
                        || headers.get("x-ubi-preview").and_then(|h| h.to_str().ok())
                            != Some(&token)
                    {
                        return StatusCode::FORBIDDEN.into_response();
                    }
                    let Ok(request) = serde_json::from_slice(&body) else {
                        return StatusCode::BAD_REQUEST.into_response();
                    };
                    match tokio::task::spawn_blocking(move || {
                        session
                            .lock()
                            .map_err(|_| "preview stopped")?
                            .exchange(request)
                    })
                    .await
                    {
                        Ok(Ok(Some(reply))) => reply.to_string().into_response(),
                        Ok(Ok(None)) => StatusCode::NO_CONTENT.into_response(),
                        Ok(Err(error)) => json!({"error":error}).to_string().into_response(),
                        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
                    }
                }
            }),
        )
        .layer(axum::extract::DefaultBodyLimit::max(LIMIT))
}

pub(crate) fn run(root: &Path, entry: &str, platform: &str, port: u16) -> Result<u8, String> {
    let compiler = crate::cli::load_compiler(root, entry)?;
    let session = Arc::new(Mutex::new(Session::start(&compiler, entry)?));
    let mut changes = super::changes(root, entry, &compiler);
    let listener = std::net::TcpListener::bind(("127.0.0.1", port)).map_err(|e| e.to_string())?;
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let target = super::Target::discover(platform)?;
    let (device, _guard) = if platform == "android" {
        let (device, guard) = super::reverse(port, target.clone())?;
        (device, Some(guard))
    } else {
        (port, None)
    };
    let random = || -> Result<String, String> {
        let mut bytes = [0; 16];
        getrandom::fill(&mut bytes).map_err(|e| e.to_string())?;
        Ok(format!("{:032x}", u128::from_le_bytes(bytes)))
    };
    let token = random()?;
    let directory = std::env::temp_dir().join(format!("ubi-preview-{}", random()?));
    let builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    let builder = {
        let mut private = builder;
        std::os::unix::fs::DirBuilderExt::mode(&mut private, 0o700);
        private
    };
    builder.create(&directory).map_err(|e| e.to_string())?;
    let deployed = generate(&directory, platform, device, &token)
        .and_then(|_| deploy(&directory, platform, &target));
    let _ = std::fs::remove_dir_all(&directory);
    deployed?;
    let app = router(session.clone(), token);
    let weak = Arc::downgrade(&session);
    drop(session);
    std::thread::spawn(move || {
        let mut pause = ubi_lang::serve::watch_pause(Duration::ZERO);
        while let Some(session) = weak.upgrade() {
            std::thread::sleep(pause);
            let checked = std::time::Instant::now();
            let update = changes();
            pause = ubi_lang::serve::watch_pause(checked.elapsed());
            if let Some(compiler) = update {
                let Ok(mut live) = session.lock() else { break };
                match live.reload(&compiler) {
                    Ok(()) => terminal::report_done("Native mobile preview reloaded", "Reloaded"),
                    Err(e) => terminal::report_failed(
                        &format!("Keeping previous screen: {e}"),
                        &format!("{e}\n  Keeping the previous screen."),
                    ),
                }
            }
        }
    });
    let ready = format!("Native {platform} preview ready. Press Ctrl+C to stop.");
    terminal::report_done(&ready, &ready);
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?
        .block_on(async {
            let listener =
                tokio::net::TcpListener::from_std(listener).map_err(|e| e.to_string())?;
            axum::serve(listener, app)
                .with_graceful_shutdown(async {
                    let _ = tokio::signal::ctrl_c().await;
                })
                .await
                .map_err(|e| e.to_string())?;
            Ok(0)
        })
}

// The preview shares native controls with packaged apps but supplies its own
// event transport. Never include the linked runtime or persistent state adapter.
fn preview_source(template: &str, transport: &str) -> Result<String, String> {
    let mut source = String::new();
    let mut packaged = false;
    let mut inserted = false;
    for line in template.lines() {
        match line.trim() {
            "// Ubi packaged host begin" => packaged = true,
            "// Ubi packaged host begin (replace in preview)" if !inserted => {
                source.push_str(transport);
                source.push('\n');
                inserted = true;
                packaged = true;
            }
            "// Ubi packaged host end" => packaged = false,
            _ if !packaged => {
                source.push_str(line);
                source.push('\n');
            }
            _ => {}
        }
    }
    if packaged || !inserted {
        return Err("Invalid mobile host template".into());
    }
    Ok(source)
}

fn generate(dir: &Path, platform: &str, port: u16, token: &str) -> Result<(), String> {
    use std::collections::BTreeMap;
    let configure = |source: String| {
        source
            .replace("__URL__", &format!("http://127.0.0.1:{port}/screen"))
            .replace("__SESSION__", token)
    };
    // Keep platform layout and interaction code identical to the packaged app.
    let files = if platform == "android" {
        let java = preview_source(
            include_str!("mobile/android/UiActivity.java"),
            include_str!("mobile/android/Preview.java"),
        )?;
        let manifest = include_str!("mobile/android/AndroidManifest.xml").replace(
            "<application android:label=\"Ubi\"",
            "<uses-permission android:name=\"android.permission.INTERNET\"/>\n    <application android:usesCleartextTraffic=\"true\" android:label=\"Ubi Preview\"",
        );
        BTreeMap::from([
            ("src/main/AndroidManifest.xml".into(), manifest),
            (
                "src/main/java/dev/ubi/app/MainActivity.java".into(),
                configure(java),
            ),
            (
                "settings.gradle".into(),
                include_str!("mobile/android/settings.gradle").into(),
            ),
            (
                "build.gradle".into(),
                r#"plugins { id 'com.android.application' version '9.4.1' }
android {
    namespace 'dev.ubi.app'
    compileSdk 36
    defaultConfig {
        applicationId 'dev.ubi.preview'
        minSdk 24
        targetSdk 36
    }
}
"#
                .into(),
            ),
        ])
    } else {
        let swift = preview_source(
            include_str!("mobile/ios/UbiUI.swift"),
            include_str!("mobile/ios/Preview.swift"),
        )?;
        let project = include_str!("mobile/ios/project.pbxproj")
            .replace("files = (A0000000000000000000000A,);", "files = ();");
        let config = include_str!("mobile/ios/App.xcconfig")
            .replace("iphoneos", "iphonesimulator")
            .replace("dev.ubi.app", "dev.ubi.preview")
            .replace("SWIFT_OBJC_BRIDGING_HEADER = $(SRCROOT)/ubi.h", "")
            .replace(
                "CFBundleDisplayName = Ubi",
                "CFBundleDisplayName = Ubi Preview",
            );
        BTreeMap::from([
            ("UbiApp.swift".into(), configure(swift)),
            ("UbiApp.xcodeproj/project.pbxproj".into(), project),
            ("App.xcconfig".into(), config),
        ])
    };
    crate::cli::write_artifacts(dir, &files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "needs the Android tools from ubi setup"]
    fn setup_tools_build_the_android_preview() {
        let dir = std::env::temp_dir().join(format!("ubi-apk-{}", std::process::id()));
        generate(&dir, "android", 1, "token").unwrap();
        let status = gradle(crate::setup::managed_gradle(), crate::setup::managed_jdk())
            .current_dir(&dir)
            .args(["assembleDebug", "--no-daemon"])
            .status()
            .unwrap();
        let built = dir
            .join("build/outputs/apk/debug/UbiApp-debug.apk")
            .is_file();
        std::fs::remove_dir_all(dir).unwrap();
        assert!(status.success() && built);
    }

    #[test]
    fn deploys_with_setup_tools_when_they_exist() {
        let plain = gradle(None, None);
        let name = if cfg!(windows) {
            "gradle.bat"
        } else {
            "gradle"
        };
        assert_eq!(plain.get_program(), name);
        assert_eq!(plain.get_envs().count(), 0);
        let managed = gradle(Some("/ubi/gradle".into()), Some("/ubi/jdk".into()));
        assert_eq!(managed.get_program(), "/ubi/gradle");
        let home = managed.get_envs().next().unwrap();
        assert_eq!(home, ("JAVA_HOME".as_ref(), Some("/ubi/jdk".as_ref())));
    }

    #[test]
    fn native_session_preserves_state_and_rejects_stale_events() {
        let entry = "examples/counter.ubi";
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("ubi-ui")
            .canonicalize()
            .unwrap();
        let compiler = crate::cli::load_compiler(&root, entry).unwrap();
        let mut live = Session::start(&compiler, entry).unwrap();
        let tap = json!({"revision":1, "event":{"key":"counter","tag":"Activate"}});
        assert!(live.exchange(json!({"revision":1})).unwrap().is_none());
        assert_eq!(
            live.exchange(tap.clone()).unwrap().unwrap()["screen"]["nodes"]["counter"]["text"],
            "Count: 1"
        );
        let mut invalid = Compiler::new();
        invalid
            .add_source(entry, "export fn main() int = 0")
            .unwrap();
        assert!(live.reload(&invalid).is_err());
        assert_eq!(live.revision, 1);
        live.reload(&compiler).unwrap();
        assert_eq!(live.exchange(tap).unwrap().unwrap()["revision"], 2);
        assert_eq!(live.screen.model, 1);
        assert!(live
            .exchange(json!({"revision":2,"event":{"key":"forged","tag":"Activate"}}))
            .is_err());
    }

    #[test]
    fn client_projects_use_native_controls_and_exclude_release_bridges() {
        for platform in ["android", "ios"] {
            let root = std::env::temp_dir().join(format!(
                "ubi-preview-test-{}-{platform}",
                std::process::id()
            ));
            std::fs::create_dir(&root).unwrap();
            generate(&root, platform, 1357, "session-key").unwrap();
            let source = std::fs::read_to_string(root.join(if platform == "ios" {
                "UbiApp.swift"
            } else {
                "src/main/java/dev/ubi/app/MainActivity.java"
            }))
            .unwrap();
            assert!(source.contains("http://127.0.0.1:1357/screen"));
            assert!(source.contains("session-key"));
            assert!(source.contains(if platform == "ios" {
                "NodeView("
            } else {
                "new Button("
            }));
            assert!(!source.contains("ubi_ui_send") && !source.contains("System.loadLibrary"));
            std::fs::remove_dir_all(root).unwrap();
        }
    }
}

/// Gradle and the JDK from `ubi setup` when they exist, otherwise PATH.
fn gradle(managed: Option<PathBuf>, jdk: Option<PathBuf>) -> Command {
    let name = if cfg!(windows) {
        "gradle.bat"
    } else {
        "gradle"
    };
    let mut command = Command::new(managed.unwrap_or_else(|| name.into()));
    if let Some(jdk) = jdk {
        command.env("JAVA_HOME", jdk);
    }
    command
}

fn deploy(dir: &Path, platform: &str, target: &super::Target) -> Result<(), String> {
    let run = |tool: &str, args: &[&str]| -> Result<(), String> {
        let mut command = if tool == "adb" {
            target.adb()
        } else if tool == "gradle" {
            gradle(crate::setup::managed_gradle(), crate::setup::managed_jdk())
        } else {
            Command::new(tool)
        };
        if tool == "gradle" {
            if let Some(sdk) = &target.sdk {
                command.env("ANDROID_HOME", sdk);
            }
        }
        let status = command
            .current_dir(dir)
            .args(args)
            .status()
            .map_err(|e| format!("{tool}: {e}"))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("{tool} failed: {status}"))
        }
    };
    if platform == "android" {
        run("gradle", &["assembleDebug"])?;
        run(
            "adb",
            &[
                "install",
                "-r",
                "-t",
                "build/outputs/apk/debug/UbiApp-debug.apk",
            ],
        )?;
        run(
            "adb",
            &[
                "shell",
                "am",
                "start",
                "-W",
                "-n",
                "dev.ubi.preview/dev.ubi.app.MainActivity",
            ],
        )
    } else {
        run(
            "xcodebuild",
            &[
                "-project",
                "UbiApp.xcodeproj",
                "-target",
                "UbiApp",
                "-sdk",
                "iphonesimulator",
                "-configuration",
                "Debug",
                "CODE_SIGNING_ALLOWED=NO",
                "CONFIGURATION_BUILD_DIR=$(SRCROOT)/preview",
                "build",
            ],
        )?;
        run(
            "xcrun",
            &["simctl", "install", &target.id, "preview/UbiApp.app"],
        )?;
        run(
            "xcrun",
            &[
                "simctl",
                "launch",
                "--terminate-running-process",
                &target.id,
                "dev.ubi.preview",
            ],
        )
    }
}
