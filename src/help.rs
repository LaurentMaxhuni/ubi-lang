//! `ubi help`, `ubi --help` and `ubi <command> --help`. Needs no project.

pub(crate) struct Help {
    pub(crate) name: &'static str,
    about: &'static str,
    usage: &'static str,
    example: &'static str,
}

const fn entry(
    name: &'static str,
    about: &'static str,
    usage: &'static str,
    example: &'static str,
) -> Help {
    Help {
        name,
        about,
        usage,
        example,
    }
}

/// Every command, in the order `ubi help` lists them.
pub(crate) const COMMANDS: &[Help] = &[
    entry(
        "new",
        "Create a project",
        "<directory> [--template desktop|cli|mobile|api|app|library]",
        "ubi new tasks --template api",
    ),
    entry(
        "init",
        "Create a project, same as new",
        "<directory> [--template desktop|cli|mobile|api|app|library]",
        "ubi init tasks",
    ),
    entry(
        "dev",
        "Run a project and reload on save",
        "[entry.ubi] [--root <dir>]
[--target web|desktop|mobile|android|ios|cli|server]
[--web | --desktop | --android | --ios | --cli | --server]
[--port <0-65535>] [--db <file>] [--native]",
        "ubi dev --web",
    ),
    entry(
        "run",
        "Run main once",
        "[entry.ubi] [--root <dir>] [--target <target>]
[--engine node|interpreter] [--function <name>] [--args <JSON array>]
[--read-file <key=path>] [--create-file <key=path>]",
        "ubi run main.ubi --engine interpreter",
    ),
    entry(
        "test",
        "Run exported test_ functions",
        "[entry.ubi] [--root <dir>] [--filter <text> | --function <name>]
[--list | --fail-fast] [--watch] [--json]",
        "ubi test --filter money",
    ),
    entry(
        "check",
        "Find errors without building",
        "[entry.ubi] [--root <dir>] [--target web|mobile|desktop|cli] [--json]",
        "ubi check src/main.ubi",
    ),
    entry(
        "fmt",
        "Format source files",
        "[entry.ubi] [--root <dir>] [--check]",
        "ubi fmt --check",
    ),
    entry(
        "build",
        "Compile to JavaScript or Rust",
        "[entry.ubi] [--root <dir>] [--target <target>] [--out-dir <dir>] [--json]
[--backend javascript|rust|native|desktop|android|ios|server|wasm]
[--fast] [--services] [--app] [--ui] [--state-key <name>]
[--mobile-config <file.json>]",
        "ubi build main.ubi --out-dir build",
    ),
    entry(
        "package",
        "Make a web, desktop, mobile, CLI or server build",
        "[entry.ubi] --target web|mobile|desktop|cli|server
[--root <dir>] [--out-dir <dir>] [--standalone] [--json]
Web:     [--static] [--check-links]
CLI:     [--backend native]
Desktop: [--services] [--fast] [--msi] [--icon <file.ico>]
Apps:    [--app-name <name>] [--app-version <version>] [--publisher <name>]",
        "ubi package --target web",
    ),
    entry(
        "serve",
        "Run an API",
        "[entry.ubi] [--root <dir>] [--port <0-65535>] [--db <file>]
[--allow-origin <origin>] [--max-body <bytes>] [--max-steps <count>]
[--shutdown-stdin]",
        "ubi serve --db tasks.sqlite",
    ),
    entry(
        "ui",
        "Open a desktop view from source",
        "<entry.ubi> [--root <dir>] [--style <snapshot>] [--db <file>]
[--allow-origin <origin>] [--read-file <key=path>] [--create-file <key=path>]
[--timeout-ms <1-600000>] [--smoke | --capture <new.png>]",
        "ubi ui src/main.ubi",
    ),
    entry(
        "add",
        "Add a package",
        "<name> [path] [--source] [--root <dir>]",
        "ubi add @ubi/text",
    ),
    entry(
        "remove",
        "Remove a package from the lock file",
        "<name> [--root <dir>]",
        "ubi remove @ubi/text",
    ),
    entry(
        "install",
        "Restore locked packages",
        "[--root <dir>]",
        "ubi install",
    ),
    entry("list", "Show dependencies", "[--root <dir>]", "ubi list"),
    entry(
        "search",
        "Find packages",
        "[text] [--root <dir>]",
        "ubi search date",
    ),
    entry(
        "info",
        "Show a package",
        "<name> [--root <dir>]",
        "ubi info @ubi/text",
    ),
    entry(
        "outdated",
        "Compare packages with newer releases",
        "[--root <dir>]",
        "ubi outdated",
    ),
    entry(
        "update",
        "Move ranged packages to newer releases",
        "[name] [--dry-run] [--root <dir>]",
        "ubi update --dry-run",
    ),
    entry(
        "tree",
        "Show the dependency tree",
        "[--root <dir>]",
        "ubi tree",
    ),
    entry(
        "verify",
        "Compare installed packages with the lock file",
        "[--root <dir>]",
        "ubi verify",
    ),
    entry(
        "publish",
        "Publish a library to a local registry",
        "[--root <dir>]",
        "ubi publish --root math",
    ),
    entry(
        "generate",
        "Write code from a record or a package recipe",
        "<recipe> [--dry-run] [--root <dir>]
ubi generate json|http|cli <source.ubi> <Record> [--dry-run] [--root <dir>]",
        "ubi generate json model.ubi Task",
    ),
    entry(
        "inspect",
        "Print a checked module summary as JSON",
        "[entry.ubi] [--root <dir>] [--target <target>] [--json]",
        "ubi inspect main.ubi",
    ),
    entry(
        "edit",
        "Apply checked source edits",
        "[entry.ubi] --request <request.json> [--root <dir>]
[--target <target>] [--apply] [--json]",
        "ubi edit main.ubi --request edit.json",
    ),
    entry(
        "doc",
        "Write API notes from exports",
        "[entry.ubi] [--root <dir>]",
        "ubi doc src/main.ubi",
    ),
    entry("repl", "Try expressions", "", "ubi repl"),
    entry(
        "script",
        "Run a file of statements",
        "<file | ->",
        "ubi script scores.ubi",
    ),
    entry(
        "doctor",
        "Show which tools are on PATH",
        "[--json]",
        "ubi doctor",
    ),
    #[cfg(feature = "native-ui")]
    entry(
        "setup",
        "Install Ubi and platform tools",
        "[--yes] [--dir <dir>] [--with android,rust,vscode] [--no-path]
[--dry-run] [--uninstall]",
        "ubi setup --dry-run",
    ),
    entry(
        "skill",
        "Teach your AI agent Ubi",
        "[--global | --dir <skills folder>] [--force]",
        "ubi skill",
    ),
    entry("mcp", "Give AI agents Ubi tools", "", "ubi mcp"),
    entry("lsp", "Run the editor language server", "", "ubi lsp"),
];

fn overview() -> String {
    let mut text = "Usage: ubi <command> [options]\n\n".to_owned();
    for command in COMMANDS {
        text.push_str(&format!("  {:9} {}\n", command.name, command.about));
    }
    text.push_str("\nubi <command> --help shows its options.\nubi --version prints the version.\n");
    text
}

fn details(command: &Help) -> String {
    let usage = format!("ubi {} {}", command.name, command.usage);
    format!(
        "{}\n\nUsage:\n  {}\n\nExample:\n  {}\n",
        command.about,
        usage.trim_end().replace('\n', "\n    "),
        command.example
    )
}

/// The help text, if these arguments ask for it. `--help` counts only straight
/// after the command, so a script or an option can still take it as a value.
pub(crate) fn requested(arguments: &[&str]) -> Option<Result<String, String>> {
    let flag = |text: &str| matches!(text, "--help" | "-h");
    let name = match arguments {
        [first] if *first == "help" || flag(first) => return Some(Ok(overview())),
        ["help", name] => name,
        [name, second] if flag(second) && !name.starts_with('-') => name,
        _ => return None,
    };
    if *name == "help" {
        return Some(Ok(overview()));
    }
    Some(match COMMANDS.iter().find(|c| c.name == *name) {
        Some(command) => Ok(details(command)),
        None => Err(unknown()),
    })
}

/// The error for a missing or unknown command.
pub(crate) fn unknown() -> String {
    let names: Vec<_> = COMMANDS.iter().map(|c| format!("`{}`", c.name)).collect();
    format!("expected {}, `help` or `--version`", names.join(", "))
}
