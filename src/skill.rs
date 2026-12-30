//! `ubi skill`: installs the guide in `skills/ubi` where AI agents look for it.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

const SKILL: &str = include_str!("../skills/ubi/SKILL.md");
pub(crate) const LANGUAGE: &str = include_str!("../skills/ubi/references/language.md");
pub(crate) const APPS: &str = include_str!("../skills/ubi/references/apps.md");

const FILES: [(&str, &str); 3] = [
    ("SKILL.md", SKILL),
    ("references/language.md", LANGUAGE),
    ("references/apps.md", APPS),
];

/// `.agents/skills` is shared by most agents. Claude Code reads its own folder.
const FOLDERS: [&str; 2] = [".agents/skills", ".claude/skills"];

const USAGE: &str = "usage: ubi skill [--global | --dir <skills folder>] [--force]";

/// The guide without the header that only skill loaders need.
pub(crate) fn body() -> &'static str {
    SKILL
        .splitn(3, "---")
        .nth(2)
        .expect("the skill has a header")
        .trim_start()
}

pub(crate) fn run(arguments: impl Iterator<Item = OsString>) -> Result<String, String> {
    let (mut global, mut folder, mut force) = (false, None, false);
    let mut arguments = arguments;
    while let Some(argument) = arguments.next() {
        match argument.to_str() {
            Some("--global") if !global => global = true,
            Some("--force") if !force => force = true,
            Some("--dir") if folder.is_none() => {
                folder = Some(PathBuf::from(arguments.next().ok_or(USAGE)?));
            }
            _ => return Err(USAGE.into()),
        }
    }
    let folders = match folder {
        Some(_) if global => return Err(USAGE.into()),
        Some(folder) => vec![folder],
        None => {
            let base = if global {
                home().ok_or("cannot find your home folder; use --dir")?
            } else {
                std::env::current_dir().map_err(|error| error.to_string())?
            };
            FOLDERS.iter().map(|folder| base.join(folder)).collect()
        }
    };
    let folders: Vec<_> = folders.iter().map(|folder| folder.join("ubi")).collect();
    if !force {
        // Look at every folder first, so a refusal changes nothing.
        for folder in &folders {
            for (name, text) in FILES {
                let file = folder.join(name);
                if file.exists() && !same(&file, text) {
                    return Err(format!(
                        "{} is from another version or was edited. Run again with --force to replace it.",
                        file.display()
                    ));
                }
            }
        }
    }
    let mut report = String::new();
    for folder in &folders {
        for (name, text) in FILES {
            let file = folder.join(name);
            fs::create_dir_all(file.parent().expect("a file in a folder"))
                .and_then(|()| fs::write(&file, text))
                .map_err(|error| format!("cannot write {}: {error}", file.display()))?;
        }
        report.push_str(&format!("Installed {}\n", folder.display()));
    }
    report.push_str("Restart your AI agent, then ask it to build something in Ubi.\n");
    Ok(report)
}

/// Git may have changed the line endings of an installed copy.
fn same(file: &Path, text: &str) -> bool {
    fs::read_to_string(file)
        .is_ok_and(|old| old.replace("\r\n", "\n") == text.replace("\r\n", "\n"))
}

fn home() -> Option<PathBuf> {
    let name = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(name)
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_skill_follows_the_agent_skills_format() {
        let header = SKILL.strip_prefix("---\n").unwrap();
        let header = header.split("\n---\n").next().unwrap();
        let field = |name: &str| {
            let line = header.lines().find(|line| line.starts_with(name)).unwrap();
            line[name.len()..].trim().to_owned()
        };
        assert_eq!(field("name:"), "ubi");
        let about = field("description:");
        assert!((1..=1024).contains(&about.len()));
        // A colon and space, or a hash, would end or break an unquoted YAML value.
        assert!(!about.contains(": ") && !about.contains(" #"));
        assert!(field("compatibility:").len() <= 500);
        assert!(SKILL.lines().count() < 500);
        assert!(body().starts_with("# Writing Ubi"));
        for (name, _) in &FILES[1..] {
            assert!(SKILL.contains(&format!("({name})")), "{name} is not linked");
        }
    }
}
