use std::{env, path::PathBuf, process::Command};

#[derive(Clone)]
pub(super) struct Target {
    pub tool: PathBuf,
    pub id: String,
    #[cfg_attr(not(feature = "native-ui"), allow(dead_code))]
    pub sdk: Option<PathBuf>,
}

/// Where the Android SDK is, or where Android Studio would put it.
pub(crate) fn android_sdk_dir() -> Option<PathBuf> {
    let root = |key| {
        env::var_os(key)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    root("ANDROID_HOME")
        .or_else(|| root("ANDROID_SDK_ROOT"))
        .or_else(|| {
            let home = root(if cfg!(windows) { "USERPROFILE" } else { "HOME" });
            if cfg!(windows) {
                root("LOCALAPPDATA")
                    .or_else(|| Some(home?.join("AppData/Local")))
                    .map(|p| p.join("Android/Sdk"))
            } else if cfg!(target_os = "macos") {
                Some(home?.join("Library/Android/sdk"))
            } else {
                Some(home?.join("Android/Sdk"))
            }
        })
}

fn android_sdk() -> Option<PathBuf> {
    android_sdk_dir().filter(|path| path.is_dir())
}

fn output(command: &mut Command, tool: &str) -> Result<String, String> {
    let result = command.output().map_err(|e| format!("{tool}: {e}"))?;
    if !result.status.success() {
        return Err(format!(
            "{tool} failed: {}",
            String::from_utf8_lossy(&result.stderr)
        ));
    }
    String::from_utf8(result.stdout).map_err(|e| format!("{tool}: {e}"))
}

fn android_ids(list: &str) -> Vec<&str> {
    list.lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let id = fields.next()?;
            (fields.next() == Some("device")).then_some(id)
        })
        .collect()
}

fn ios_ids(list: &serde_json::Value) -> Vec<&str> {
    list["devices"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(runtime, _)| runtime.contains(".iOS-"))
        .flat_map(|(_, devices)| devices.as_array().into_iter().flatten())
        .filter(|d| d["state"] == "Booted" && d["isAvailable"] != false)
        .filter_map(|d| d["udid"].as_str())
        .collect()
}

fn select(ids: &[&str], key: &str, requested: Option<&str>, hint: &str) -> Result<String, String> {
    match (ids, requested) {
        ([], _) => Err(format!("No ready target. {hint}")),
        ([id], None) => Ok(id.to_string()),
        (_, Some(id)) if ids.contains(&id) => Ok(id.to_owned()),
        _ => Err(format!("Set {key} to one of: {}", ids.join(", "))),
    }
}

impl Target {
    pub fn discover(platform: &str) -> Result<Self, String> {
        if platform == "android" {
            let sdk = android_sdk();
            let adb = if cfg!(windows) { "adb.exe" } else { "adb" };
            let tool = sdk
                .as_ref()
                .map(|p| p.join("platform-tools").join(adb))
                .filter(|p| p.is_file())
                .unwrap_or_else(|| adb.into());
            let list = output(
                Command::new(&tool).arg("devices"),
                "adb devices (check ANDROID_HOME or PATH)",
            )?;
            let id = select(
                &android_ids(&list),
                "ANDROID_SERIAL",
                env::var("ANDROID_SERIAL").ok().as_deref(),
                "Connect and authorize an Android device or start an emulator.",
            )?;
            Ok(Self { tool, id, sdk })
        } else {
            let list = output(
                Command::new("xcrun").args(["simctl", "list", "devices", "available", "--json"]),
                "xcrun simctl (requires Xcode on macOS)",
            )?;
            let devices = serde_json::from_str(&list)
                .map_err(|e| format!("Invalid simulator inventory: {e}"))?;
            let id = select(
                &ios_ids(&devices),
                "UBI_IOS_UDID",
                env::var("UBI_IOS_UDID").ok().as_deref(),
                "Boot an iOS simulator in Xcode.",
            )?;
            Ok(Self {
                tool: "xcrun".into(),
                id,
                sdk: None,
            })
        }
    }

    pub fn adb(&self) -> Command {
        let mut command = Command::new(&self.tool);
        command.args(["-s", &self.id]);
        command
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_ready_devices_and_explicit_selection() {
        let ids = android_ids(
            "List of devices attached\na\toffline\nb unauthorized\nc device\nd device\n",
        );
        assert_eq!(ids, ["c", "d"]);
        assert!(select(&ids, "ANDROID_SERIAL", None, "")
            .unwrap_err()
            .contains("c, d"));
        assert_eq!(select(&ids, "ANDROID_SERIAL", Some("d"), "").unwrap(), "d");
        assert!(select(&ids[..1], "ANDROID_SERIAL", Some("b"), "").is_err());
        assert!(select(&[], "ANDROID_SERIAL", None, "").is_err());
    }

    #[test]
    fn only_booted_ios_simulators() {
        let list = serde_json::json!({"devices":{
            "com.apple.CoreSimulator.SimRuntime.iOS-18-0":[{"udid":"a","state":"Booted"},{"udid":"b","state":"Shutdown"},{"udid":"c","state":"Booted","isAvailable":false}],
            "com.apple.CoreSimulator.SimRuntime.watchOS-11-0":[{"udid":"d","state":"Booted"}]
        }});
        assert_eq!(
            select(&ios_ids(&list), "UBI_IOS_UDID", None, "").unwrap(),
            "a"
        );
    }
}
