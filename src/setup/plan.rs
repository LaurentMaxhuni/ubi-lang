//! Turns what is missing and what was chosen into a list of actions. No I/O.

use std::path::{Path, PathBuf};

use super::detect::{home, Found, Machine};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Choices {
    pub android: bool,
    pub rust: bool,
    pub path: bool,
    pub vscode: bool,
    pub starter: Option<PathBuf>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    InstallUbi,
    UpdateUbi,
    AddPath,
    Jdk,
    Gradle,
    AndroidSdk,
    Rust,
    VsCode,
    Starter(PathBuf),
}

impl Action {
    pub fn title(&self) -> &'static str {
        match self {
            Self::InstallUbi | Self::UpdateUbi => "Ubi",
            Self::AddPath => "PATH entry",
            Self::Jdk => "JDK 21",
            Self::Gradle => "Gradle 9.7.1",
            Self::AndroidSdk => "Android SDK",
            Self::Rust => "Rust",
            Self::VsCode => "VS Code extension",
            Self::Starter(_) => "Starter project",
        }
    }

    /// Where it comes from and where it goes.
    pub fn target(&self, dir: &Path) -> String {
        let tools = home().join("tools");
        let from = |source: &str, to: &Path| format!("{source} → {}", to.display());
        match self {
            Self::InstallUbi | Self::UpdateUbi | Self::AddPath => dir.display().to_string(),
            Self::Jdk => from("adoptium.net", &tools.join("jdk")),
            Self::Gradle => from("gradle.org", &tools.join("gradle")),
            Self::AndroidSdk => {
                let sdk = crate::dev::android_sdk_dir().unwrap_or_default();
                from("dl.google.com", &sdk)
            }
            Self::Rust => "rust-lang.org, through rustup".into(),
            Self::VsCode => "from this Ubi release".into(),
            Self::Starter(folder) => folder.display().to_string(),
        }
    }
}

/// Tools that already work are skipped. The order respects dependencies:
/// Gradle and the Android SDK tools both run on the JDK.
pub fn plan(machine: &Machine, choices: &Choices) -> Vec<Action> {
    let missing = |found: &Found| *found == Found::Missing;
    let mut actions = vec![Action::InstallUbi];
    let mut need = |wanted: bool, action: Action| {
        if wanted {
            actions.push(action);
        }
    };
    need(choices.path && !machine.on_path, Action::AddPath);
    need(choices.android && missing(&machine.jdk), Action::Jdk);
    need(choices.android && missing(&machine.gradle), Action::Gradle);
    need(choices.android && missing(&machine.sdk), Action::AndroidSdk);
    need(choices.rust && missing(&machine.rust), Action::Rust);
    need(
        choices.vscode && !missing(&machine.vscode) && machine.vsix_available,
        Action::VsCode,
    );
    if let Some(folder) = &choices.starter {
        actions.push(Action::Starter(folder.clone()));
    }
    actions
}

#[cfg(test)]
mod tests {
    use super::Action::*;
    use super::*;

    fn ready() -> Found {
        Found::Ready("tool".into())
    }

    fn android() -> Choices {
        Choices {
            android: true,
            ..Choices::default()
        }
    }

    #[test]
    fn no_extras_installs_only_ubi() {
        assert_eq!(plan(&Machine::default(), &Choices::default()), [InstallUbi]);
    }

    #[test]
    fn android_on_an_empty_machine_needs_three_tools() {
        assert_eq!(
            plan(&Machine::default(), &android()),
            [InstallUbi, Jdk, Gradle, AndroidSdk]
        );
    }

    #[test]
    fn tools_that_work_are_left_alone() {
        let machine = Machine {
            jdk: ready(),
            rust: ready(),
            ..Machine::default()
        };
        let choices = Choices {
            rust: true,
            ..android()
        };
        assert_eq!(plan(&machine, &choices), [InstallUbi, Gradle, AndroidSdk]);
    }

    #[test]
    fn path_is_added_once() {
        let choices = Choices {
            path: true,
            ..Choices::default()
        };
        let mut machine = Machine::default();
        assert_eq!(plan(&machine, &choices), [InstallUbi, AddPath]);
        machine.on_path = true;
        assert_eq!(plan(&machine, &choices), [InstallUbi]);
    }

    #[test]
    fn extension_needs_both_the_editor_and_a_published_file() {
        let choices = Choices {
            vscode: true,
            ..Choices::default()
        };
        let mut machine = Machine {
            vscode: ready(),
            ..Machine::default()
        };
        assert_eq!(plan(&machine, &choices), [InstallUbi]);
        machine.vsix_available = true;
        assert_eq!(plan(&machine, &choices), [InstallUbi, VsCode]);
        machine.vscode = Found::Missing;
        assert_eq!(plan(&machine, &choices), [InstallUbi]);
    }

    #[test]
    fn everything_runs_in_dependency_order() {
        let choices = Choices {
            android: true,
            rust: true,
            path: true,
            vscode: true,
            starter: Some("demo".into()),
        };
        let machine = Machine {
            vscode: ready(),
            vsix_available: true,
            ..Machine::default()
        };
        assert_eq!(
            plan(&machine, &choices),
            [
                InstallUbi,
                AddPath,
                Jdk,
                Gradle,
                AndroidSdk,
                Rust,
                VsCode,
                Starter("demo".into())
            ]
        );
    }
}
