use std::collections::BTreeMap;

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Profile {
    id: String,
    #[serde(default)]
    routes: BTreeMap<String, String>,
    #[serde(default)]
    actions: BTreeMap<String, String>,
}

fn token(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c))
}

fn endpoint(value: &str) -> bool {
    let Some(rest) = value.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split('/').next().unwrap_or_default();
    host.contains('.')
        && host
            .split('.')
            .all(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-'))
        && value.len() <= 2048
        && rest
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_./?=&%~".contains(&c))
}

impl Profile {
    pub(super) fn read(path: &str) -> Result<Self, String> {
        let data = std::fs::read(path).map_err(|e| format!("Cannot read mobile profile: {e}"))?;
        let p: Self =
            serde_json::from_slice(&data).map_err(|e| format!("Invalid mobile profile: {e}"))?;
        if !token(&p.id)
            || !p.id.contains('.')
            || !p.id.split('.').all(|part| {
                part.starts_with(|c: char| c.is_ascii_lowercase())
                    && part
                        .bytes()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
            })
            || !p.routes.iter().all(|(k, v)| token(k) && token(v))
            || !p.actions.iter().all(|(k, v)| {
                token(k)
                    && (matches!(
                        v.as_str(),
                        "camera" | "location" | "notify" | "backup" | "restore" | "restoreAuto"
                    ) || endpoint(v))
            })
        {
            return Err("Invalid mobile app id, route, action or HTTPS endpoint".into());
        }
        Ok(p)
    }

    pub(super) fn scheduled(&self) -> bool {
        self.actions.values().any(|a| a == "restoreAuto")
    }

    pub(super) fn configure(&self, path: &str, mut text: String) -> String {
        let has = |name: &str| self.actions.values().any(|a| a == name);
        match path {
            "build.gradle" => text.replace(
                "applicationId 'dev.ubi.app'",
                &format!("applicationId '{}'", self.id),
            ),
            "src/main/AndroidManifest.xml" => {
                if self.scheduled() {
                    text = text.replace("</application>", r#"<service android:name="dev.ubi.app.MainActivity$SnapshotJob" android:exported="true" android:permission="android.permission.BIND_JOB_SERVICE"/>
    </application>"#);
                }
                let mut permissions = String::new();
                for (needed, permission) in [
                    (has("location"), "ACCESS_COARSE_LOCATION"),
                    (has("notify"), "POST_NOTIFICATIONS"),
                    (self.actions.values().any(|v| endpoint(v)), "INTERNET"),
                ] {
                    if needed {
                        permissions.push_str(&format!("<uses-permission android:name=\"android.permission.{permission}\"/>\n    "));
                    }
                }
                text = text
                    .replace(
                        "<application ",
                        &format!("{permissions}<application android:allowBackup=\"false\" "),
                    )
                    .replace("<activity ", "<activity android:launchMode=\"singleTop\" ");
                if !self.routes.is_empty() {
                    text = text.replace(
                        "</activity>",
                        &format!(
                            r#"<intent-filter>
                <action android:name="android.intent.action.VIEW"/>
                <category android:name="android.intent.category.DEFAULT"/>
                <category android:name="android.intent.category.BROWSABLE"/>
                <data android:scheme="{}" android:host="open"/>
            </intent-filter>
        </activity>"#,
                            self.id
                        ),
                    );
                }
                text
            }
            "App.xcconfig" => {
                text = text.replace("dev.ubi.app", &self.id);
                text.push_str("\nINFOPLIST_FILE = Info.plist\n");
                if has("camera") {
                    text.push_str("INFOPLIST_KEY_NSCameraUsageDescription = Take a photo when you tap the camera button.\n");
                }
                if has("location") {
                    text.push_str("INFOPLIST_KEY_NSLocationWhenInUseUsageDescription = Check your location when requested.\n");
                }
                text
            }
            "UbiApp.swift" | "src/main/java/dev/ubi/app/MainActivity.java" => {
                let swift = path.ends_with(".swift");
                if self.scheduled() {
                    text = if swift {
                        text.replace(
                            "@main",
                            &format!("{}\n@main", include_str!("ios/SnapshotJob.swift")),
                        )
                        .replace(
                            "struct UbiApp: App {",
                            "struct UbiApp: App {\n    init() { SnapshotJob.register() }",
                        )
                    } else {
                        text.replace(
                            "// UBI_SERVICES",
                            &format!(
                                "{}\n    // UBI_SERVICES",
                                include_str!("android/SnapshotJob.java")
                            ),
                        )
                        .replace(
                            "super.onCreate(state);",
                            "super.onCreate(state);\n        SnapshotJob.schedule(this);",
                        )
                    };
                }
                let cases = |items: &BTreeMap<String, String>| {
                    items
                        .iter()
                        .map(|(k, v)| {
                            if swift {
                                format!("case \"{k}\": return \"{v}\"\n")
                            } else {
                                format!("case \"{k}\": return \"{v}\";\n")
                            }
                        })
                        .collect::<String>()
                };
                let services = if swift {
                    include_str!("ios/Services.swift")
                } else {
                    include_str!("android/Services.java")
                };
                text.replace("// UBI_SERVICES",services)
                    .replace("import SwiftUI","import SwiftUI\nimport CoreLocation\nimport UserNotifications")
                    .replace("// UBI_CAMERA_SHEET", ".sheet(isPresented: $screen.cameraVisible, onDismiss: { screen.cancelCamera() }) { Screen.CameraCapture(screen: screen) }")
                    .replace("// UBI_AFTER_EVENT", if swift { "if tag == \"Activate\", error == nil { startAction(key) }" } else { "if (\"Activate\".equals(tag)) scroll.post(() -> startAction(key));" })
                    .replace("// UBI_OPEN_URL", ".onOpenURL { screen.openRoute($0) }")
                    .replace("// UBI_ACTIONS",&cases(&self.actions)).replace("// UBI_ROUTES",&cases(&self.routes))
                    .replace("__UBI_SCHEME__",&self.id)
            }
            _ => text,
        }
    }

    pub(super) fn plist(&self) -> String {
        let background = if self.scheduled() {
            format!("<key>UIBackgroundModes</key><array><string>fetch</string></array><key>BGTaskSchedulerPermittedIdentifiers</key><array><string>{}.snapshot</string></array>", self.id)
        } else {
            String::new()
        };
        let urls = if self.routes.is_empty() {
            String::new()
        } else {
            format!("<key>CFBundleURLTypes</key><array><dict><key>CFBundleURLSchemes</key><array><string>{}</string></array></dict></array>",self.id)
        };
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>{urls}{background}</dict></plist>"#
        )
    }
}
