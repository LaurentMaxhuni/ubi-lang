//! What people see in a terminal. Pipes keep the plain text in `cli.rs`.

use std::path::Path;

use ubi_lang::terminal::Style;

const COMMANDS: &[(&str, &[(&str, &str)])] = &[
    (
        "Start",
        &[
            ("new <dir>", "Create a project"),
            ("dev", "Run it and reload on save"),
            ("run <file>", "Run main once"),
            ("test", "Run exported test_ functions"),
        ],
    ),
    (
        "Check and ship",
        &[
            ("check", "Find errors without building"),
            ("fmt", "Format source files"),
            ("build", "Compile to JavaScript or Rust"),
            (
                "package",
                "Make a web, desktop, mobile, CLI or server build",
            ),
            ("serve", "Run an API"),
        ],
    ),
    (
        "Packages",
        &[
            ("add <name>", "Add a package"),
            ("install", "Restore locked packages"),
            ("search", "Find packages"),
            ("generate", "Write code from a record"),
        ],
    ),
    (
        "Tools",
        &[
            #[cfg(feature = "native-ui")]
            ("setup", "Install Ubi and platform tools"),
            ("doctor", "Show which tools are on PATH"),
            ("repl", "Try expressions"),
            ("skill", "Teach your AI agent Ubi"),
            ("mcp", "Give AI agents Ubi tools"),
        ],
    ),
];

const ALSO: &str = "init, script, ui, inspect, edit, doc, lsp, list, remove, update,\n  outdated, info, tree, verify, publish, --version";

pub(super) fn help(style: Style) -> String {
    let mut text = style.banner("One language for every app", &[], "");
    text.push_str(&format!("\n  {} ubi <command>\n", style.dim("Usage")));
    for (group, commands) in COMMANDS {
        text.push_str(&format!("\n  {}\n", style.bold(group)));
        for (command, about) in *commands {
            text.push_str(&format!(
                "    {}  {about}\n",
                style.accent(&format!("{command:11}"))
            ));
        }
    }
    text.push_str(&format!("\n  {}\n", style.bold("Also")));
    for line in ALSO.lines() {
        text.push_str(&format!("    {}\n", style.dim(line.trim())));
    }
    text.push_str("\n  ubi <command> --help shows its options.\n");
    text
}

/// `steps` are commands, then an optional sentence that starts with a capital.
pub(super) fn created(style: Style, folder: &str, template: &str, steps: &str) -> String {
    let title = format!("Created {}", style.bold(folder));
    let mut text = style.banner(&title, &[("Template", template)], "");
    text.push_str(&format!("\n  {}\n", style.dim("Next")));
    let enter = (folder != ".").then(|| {
        if folder.contains(' ') {
            format!("cd \"{folder}\"")
        } else {
            format!("cd {folder}")
        }
    });
    for step in enter
        .as_deref()
        .into_iter()
        .chain(["ubi test"])
        .chain(steps.lines())
    {
        let step = step.trim();
        if step.starts_with("See ") {
            text.push_str(&format!("\n  {}\n", style.dim(step)));
        } else {
            text.push_str(&format!("    {}\n", style.accent(step)));
        }
    }
    text
}

pub(super) fn doctor<'a>(style: Style, tools: impl IntoIterator<Item = (&'a str, bool)>) -> String {
    let mut text = style.banner(&format!("Tools on {}", std::env::consts::OS), &[], "");
    text.push('\n');
    for (tool, found) in tools {
        text.push_str(&if found {
            format!("  {} {tool}\n", style.good("✓"))
        } else {
            format!(
                "  {} {}\n",
                style.dim("–"),
                style.dim(&format!("{tool:10} not found"))
            )
        });
    }
    text.push_str(&format!(
        "\n  {}\n",
        style.dim("You only need the tools for the platforms you build.")
    ));
    text
}

pub(super) fn test_line(style: Style, name: &str, error: Option<&str>) -> String {
    match error {
        None => format!("  {} {name}", style.good("✓")),
        Some(reason) => format!("  {} {name}\n    {}", style.bad("✗"), style.dim(reason)),
    }
}

pub(super) fn test_summary(style: Style, passed: usize, failed: usize, time: &str) -> String {
    let mut text = format!("\n  {}", style.good(&format!("{passed} passed")));
    if failed > 0 {
        text.push_str(&format!(", {}", style.bad(&format!("{failed} failed"))));
    }
    text.push_str(&format!(" {}", style.dim(&format!("in {time}"))));
    text
}

/// A path as the user would type it from here.
pub(super) fn shown(path: &Path, from: &Path) -> String {
    let plain = |path: &Path| {
        let text = path.to_string_lossy().into_owned();
        text.strip_prefix(r"\\?\").unwrap_or(&text).to_owned()
    };
    let (path, from) = (plain(path), plain(from));
    match Path::new(&path).strip_prefix(&from) {
        Ok(inside) if inside.as_os_str().is_empty() => ".".into(),
        Ok(inside) => inside.to_string_lossy().replace('\\', "/"),
        Err(_) => path,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn created_lists_every_step_and_quotes_spaces() {
        let text = created(Style::Mono, "my app", "api", "ubi serve\nSee README.md.");
        assert!(
            text.contains("    cd \"my app\"\n    ubi test\n    ubi serve\n\n  See README.md.\n")
        );
        assert!(!created(Style::Mono, ".", "api", "ubi serve").contains("cd "));
    }

    #[test]
    fn paths_are_shown_from_here() {
        let here = Path::new("work");
        assert_eq!(shown(here, here), ".");
        assert_eq!(shown(&here.join("out").join("web"), here), "out/web");
        assert_eq!(shown(Path::new("other"), here), "other");
    }

    #[test]
    fn failed_tests_keep_their_reason() {
        assert_eq!(
            test_line(Style::Mono, "test_a", Some("returned false")),
            "  ✗ test_a\n    returned false"
        );
        assert_eq!(
            test_summary(Style::Mono, 2, 1, "3 ms"),
            "\n  2 passed, 1 failed in 3 ms"
        );
    }

    #[test]
    fn help_names_only_real_commands() {
        let listed = COMMANDS
            .iter()
            .flat_map(|(_, commands)| commands.iter().map(|(command, _)| *command));
        for command in listed.chain(ALSO.split([',', '\n']).map(str::trim)) {
            let name = command.split(' ').next().unwrap();
            if matches!(
                name,
                "" | "setup" | "repl" | "script" | "lsp" | "skill" | "mcp"
            ) {
                continue;
            }
            let error = super::super::parse_arguments([name.into()]).err();
            assert!(
                !error.unwrap_or_default().starts_with("expected `new`"),
                "{name}"
            );
        }
    }
}
