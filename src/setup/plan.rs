//! Turns what is missing and what was chosen into a list of actions. No I/O.

use std::path::PathBuf;

use super::detect::{Found, Machine};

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
    AddPath,
    Jdk,
    Gradle,
    AndroidSdk,
    Rust,
    VsCode,
    Starter(PathBuf),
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
