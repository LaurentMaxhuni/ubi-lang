use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Component, Path, PathBuf};

const TEMPLATE: &[(&str, &str)] = &[
    ("ubi.json", include_str!("../examples/v1/ubi.json")),
    (".gitignore", include_str!("../examples/v1/.gitignore")),
    ("README.md", include_str!("../examples/v1/README.md")),
    ("src/main.ubi", include_str!("../examples/v1/src/main.ubi")),
    (
        "tests/main.ubi",
        include_str!("../examples/v1/tests/main.ubi"),
    ),
    (
        "web/index.html",
        include_str!("../examples/v1/web/index.html"),
    ),
    ("web/app.js", include_str!("../examples/v1/web/app.js")),
    (
        "web/style.css",
        include_str!("../examples/v1/web/style.css"),
    ),
    (
        "web/storage.js",
        include_str!("../examples/v1/web/storage.js"),
    ),
    ("cli/run.mjs", include_str!("../examples/v1/cli/run.mjs")),
    (
        "mobile/package.json",
        include_str!("../examples/v1/mobile/package.json"),
    ),
    (
        "mobile/package-lock.json",
        include_str!("../examples/v1/mobile/package-lock.json"),
    ),
    (
        "mobile/capacitor.config.json",
        include_str!("../examples/v1/mobile/capacitor.config.json"),
    ),
    (
        "mobile/native.mjs",
        include_str!("../examples/v1/mobile/native.mjs"),
    ),
    (
        "mobile/storage.mjs",
        include_str!("../examples/v1/mobile/storage.mjs"),
    ),
    (
        "mobile/native-storage.js",
        include_str!("../examples/v1/mobile/native-storage.js"),
    ),
];

pub(crate) fn init(destination: &Path, template: &str) -> Result<(), String> {
    let manifest;
    let desktop;
    let mut files = match template {
        "app" => TEMPLATE.to_vec(),
        "desktop" | "universal" => {
            desktop = crate::cli::desktop_starter(destination)?;
            let mut files: Vec<_> = desktop.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
            if template == "universal" {
                files.push(("ubi.json", r#"{"schemaVersion":1,"name":"ubi-universal","entry":"src/counter.ubi","targets":["desktop","web","mobile"]}"#));
                files.push(("README.md", include_str!("../docs/universal-starter.md")));
            } else {
                files.push(("ubi.json", r#"{"schemaVersion":1,"name":"ubi-desktop","entry":"src/counter.ubi","targets":["desktop"]}"#));
            }
            files.push((".gitignore", ".ubi-build/\n.ubi-dist/\nubi_modules/\n"));
            files
        }
        "api" => vec![
            ("main.ubi", include_str!("../examples/api/main.ubi")),
            ("tests/main.ubi", include_str!("../examples/api/tests/main.ubi")),
            (".gitignore", include_str!("../examples/api/.gitignore")),
            ("ubi.lock.json", include_str!("../examples/api/ubi.lock.json")),
            ("ubi_modules/@ubi/server/lib.ubi", include_str!("../std/server/lib.ubi")),
            ("ubi_modules/@ubi/storage/lib.ubi", include_str!("../std/storage/lib.ubi")),
        ],
        "mobile" => TEMPLATE.iter().copied().filter(|(name,_)| !name.starts_with("cli/") && !matches!(*name,"README.md"|"ubi.json")).chain([("ubi.json",r#"{"schemaVersion":1,"name":"ubi-mobile","entry":"src/main.ubi","targets":["mobile","web"]}"#)]).collect(),
        "cli" => vec![
            ("ubi.json",r#"{"schemaVersion":1,"name":"ubi-cli","entry":"src/main.ubi","targets":["cli"]}"#),
            ("src/main.ubi","export fn main() int = 42\n"),
            ("tests/main.ubi","import { main } from \"../src/main.ubi\";\nexport fn test_main() bool = main() == 42\n"),
            ("cli/run.mjs","import { main } from './modules/src/main.mjs';\nconsole.log(main());\n"),
            (".gitignore",".ubi-build/\n.ubi-dist/\nubi_modules/\n"),
        ],
        "library" => {
            let name = destination.file_name().and_then(|s|s.to_str()).filter(|s|ubi_lang::valid_package_name(s)).ok_or("use a portable library directory name")?;
            manifest = serde_json::to_string_pretty(&serde_json::json!({
                "name":format!("@local/{name}"),"version":"0.1.0","exports":"lib.ubi",
                "generators":{format!("{name}-test"):{"tests/example.ubi":format!("import {{ double }} from \"@local/{name}\";\nexport fn test_double() bool = double(21) == 42\n")}}
            })).map_err(|e|e.to_string())? + "\n";
            vec![
                ("ubi.package.json",manifest.as_str()),
                ("lib.ubi","export fn double(value: int) int = value * 2\n"),
                ("tests/main.ubi","import { double } from \"../lib.ubi\";\nexport fn test_double() bool = double(21) == 42\n"),
                (".gitignore",".ubi-build/\nubi_modules/\n"),
            ]
        }
        _ => return Err("expected template app, api, desktop, universal, cli, mobile or library".into()),
    };
    let destination = absolute(destination)?;
    reject_links(&destination)?;
    // A desktop app keeps its data under the project's name, so starters need their own.
    let folder = destination
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| crate::standalone::valid_name(name));
    let named;
    if let (Some(folder), Some(file)) = (
        folder,
        files.iter_mut().find(|(name, _)| *name == "ubi.json"),
    ) {
        let shared = [
            "ubi-universal",
            "ubi-desktop",
            "ubi-mobile",
            "ubi-cli",
            "ubi-tasks",
        ];
        named = shared.iter().fold(file.1.to_owned(), |text, name| {
            text.replace(&format!("\"{name}\""), &format!("\"{folder}\""))
        });
        file.1 = &named;
    }
    for (name, _) in &files {
        let path = destination.join(name);
        reject_links(&path)?;
        if fs::symlink_metadata(&path).is_ok() {
            return Err(format!("init refuses existing file: {}", path.display()));
        }
        check_parents(&path)?;
    }
    for (name, contents) in files {
        let path = destination.join(name);
        fs::create_dir_all(path.parent().unwrap())
            .map_err(|error| format!("cannot create app directory: {error}"))?;
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|error| format!("cannot create {}: {error}", path.display()))?;
        file.write_all(contents.as_bytes())
            .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    }
    Ok(())
}

/// Options for sites made with `@ubi/web`.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct WebOptions {
    /// Leave out the compiled modules.
    pub(crate) html_only: bool,
    /// Refuse pages with links to missing or repeated IDs.
    pub(crate) check_links: bool,
}

/// Package already checked, freshly generated modules with the project's hosts.
pub(crate) fn package(
    compiler: &ubi_lang::Compiler,
    root: &Path,
    entry: &str,
    target: &str,
    out_dir: &Path,
    modules: &BTreeMap<String, String>,
    options: WebOptions,
) -> Result<(), String> {
    if !crate::project::valid_target(target) {
        return Err(format!("unknown package target: {target}"));
    }
    if !crate::cli::valid_source_id(entry) {
        return Err("invalid package entry".to_owned());
    }
    let root =
        fs::canonicalize(root).map_err(|error| format!("cannot resolve package root: {error}"))?;
    let entry_module = format!("{}.mjs", entry.strip_suffix(".ubi").unwrap());
    let module_url = module_url(&entry_module);
    if !modules.contains_key(&entry_module) {
        return Err("compiled package entry is missing".to_owned());
    }
    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let prefix = if target == "mobile" { "www/" } else { "" };
    for (name, contents) in modules {
        validate_relative(name)?;
        files.insert(
            format!("{prefix}modules/{name}"),
            contents.as_bytes().to_vec(),
        );
    }
    let website = if target == "web" {
        crate::website::Website::load(compiler, entry)?
    } else {
        None
    };
    if (options.html_only || options.check_links) && website.is_none() {
        return Err(
            "--static and --check-links need an entry that exports site() and view() from @ubi/web"
                .into(),
        );
    }
    let built_in = target == "web" && website.is_none() && !has_web_host(&root)?;
    if let Some(mut site) = website {
        let web = root.join("web");
        if web.try_exists().map_err(|e| e.to_string())? {
            collect(&root, &web, "", &mut files)?;
        }
        for name in files.keys() {
            site.check_asset(name)?;
        }
        if options.check_links {
            site.check_links()?;
        }
        for (name, contents) in site.files()? {
            // Only exact robots.txt and sitemap.xml overrides passed validation.
            files.entry(name).or_insert(contents);
        }
    } else if built_in {
        crate::dev::check_ui(compiler, entry)?;
        if root.join("web").is_dir() {
            let text = "using the built-in UI host; files in web/ are not packaged";
            ubi_lang::terminal::report_notice(&format!("ubi: {text}"), text);
        }
        let stem = entry_module.rsplit('/').next().unwrap();
        let title = crate::project::name(&root)?
            .unwrap_or_else(|| stem.trim_end_matches(".mjs").to_owned());
        merge(&mut files, crate::web_host::package(&title, &module_url))?;
    } else if target != "cli" {
        collect(&root, &root.join("web"), prefix, &mut files)?;
        let missing: Vec<_> = WEB_HOST
            .iter()
            .filter(|name| !files.contains_key(&format!("{prefix}{name}")))
            .map(|name| format!("web/{name}"))
            .collect();
        if !missing.is_empty() {
            let mut error = format!("incomplete custom web host; missing {}", missing.join(", "));
            if target == "web" {
                error.push_str(
                    ". Add them, or remove the other host files from web/ to use the built-in UI host",
                );
            }
            return Err(error);
        }
    }
    match target {
        "cli" => {
            let mut host = BTreeMap::new();
            collect(&root, &root.join("cli"), "", &mut host)?;
            let contents = host
                .get_mut("run.mjs")
                .ok_or("missing CLI host: cli/run.mjs")?;
            let text = String::from_utf8(contents.clone())
                .map_err(|_| "cli/run.mjs must be UTF-8".to_owned())?;
            *contents = text
                .replace("./modules/src/main.mjs", &format!("./modules/{module_url}"))
                .into_bytes();
            merge(&mut files, host)?;
        }
        "mobile" => {
            let mut host = BTreeMap::new();
            collect(&root, &root.join("mobile"), "", &mut host)?;
            for name in [
                "native.mjs",
                "capacitor.config.json",
                "package.json",
                "package-lock.json",
                "native-storage.js",
            ] {
                if !host.contains_key(name) {
                    return Err(format!("missing mobile host: mobile/{name}"));
                }
            }
            files.insert(
                "www/storage.js".to_owned(),
                host.remove("native-storage.js").unwrap(),
            );
            merge(&mut files, host)?;
        }
        _ => {}
    }
    if target != "cli" && !built_in {
        // Without src/main.ubi, the starter's default import means the entry.
        let entry_url = (!modules.contains_key("src/main.mjs")).then_some(module_url.as_str());
        for (key, contents) in &mut files {
            let Some(name) = key.strip_prefix(prefix) else {
                continue;
            };
            let generated = name
                .strip_prefix("modules/")
                .is_some_and(|module| modules.contains_key(module));
            if generated || !(name.ends_with(".js") || name.ends_with(".mjs")) {
                continue;
            }
            let base = match name.matches('/').count() {
                0 => "./".to_owned(),
                depth => "../".repeat(depth),
            };
            *contents =
                crate::web_imports::rewrite(contents, &format!("{base}modules/"), entry_url);
        }
    }
    if options.html_only {
        drop_modules(&mut files, modules)?;
    }
    let out_dir = output_directory(out_dir)?;
    if options.html_only && out_dir.join("modules").exists() {
        let text = "modules/ is left from an earlier build; use a new --out-dir to leave it out";
        ubi_lang::terminal::report_notice(&format!("ubi: {text}"), text);
    }
    // Complete input and destination validation before touching existing outputs.
    for name in files.keys() {
        validate_relative(name)?;
        let path = out_dir.join(name);
        reject_links(&path)?;
        check_parents(&path)?;
        match fs::symlink_metadata(&path) {
            Ok(metadata) if !metadata.is_file() => {
                return Err(format!(
                    "output path is not a regular file: {}",
                    path.display()
                ))
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("cannot inspect {}: {error}", path.display())),
        }
    }
    for (name, contents) in files {
        let path = out_dir.join(name);
        fs::create_dir_all(path.parent().unwrap())
            .map_err(|error| format!("cannot create package directory: {error}"))?;
        crate::cli::replace_artifact(&path, &contents)?;
    }
    Ok(())
}

/// Removes the compiled modules, unless a page or script loads one.
fn drop_modules(
    files: &mut BTreeMap<String, Vec<u8>>,
    modules: &BTreeMap<String, String>,
) -> Result<(), String> {
    for name in modules.keys() {
        files.remove(&format!("modules/{name}"));
    }
    for (name, contents) in files.iter() {
        if ![".html", ".js", ".mjs"]
            .iter()
            .any(|end| name.ends_with(end))
        {
            continue;
        }
        let text = String::from_utf8_lossy(contents);
        for module in modules.keys() {
            let address = format!("modules/{}", module_url(module));
            // Page text escapes quotes, so a quote after the address ends a real URL.
            if ["\"", "'", "`", "?", "#"]
                .iter()
                .any(|end| text.contains(&format!("{address}{end}")))
            {
                return Err(format!(
                    "--static leaves out compiled modules, but {name} loads {address}. Remove that script or package without --static"
                ));
            }
        }
    }
    Ok(())
}

const WEB_HOST: [&str; 4] = ["index.html", "app.js", "style.css", "storage.js"];

/// Any required host file means the project supplies its own web host.
fn has_web_host(root: &Path) -> Result<bool, String> {
    for name in WEB_HOST {
        let path = root.join("web").join(name);
        match fs::symlink_metadata(&path) {
            Ok(_) => return Ok(true),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("cannot inspect {}: {error}", path.display())),
        }
    }
    Ok(false)
}

fn merge(
    files: &mut BTreeMap<String, Vec<u8>>,
    other: BTreeMap<String, Vec<u8>>,
) -> Result<(), String> {
    for (name, contents) in other {
        if files.insert(name.clone(), contents).is_some() {
            return Err(format!(
                "host asset collides with generated artifact: {name}"
            ));
        }
    }
    Ok(())
}

fn collect(
    root: &Path,
    source: &Path,
    prefix: &str,
    files: &mut BTreeMap<String, Vec<u8>>,
) -> Result<(), String> {
    visit_assets(root, source, prefix, &mut |key, path| {
        let data =
            fs::read(path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        if files.insert(key.clone(), data).is_some() {
            return Err(format!("asset collides with generated artifact: {key}"));
        }
        Ok(())
    })
}

pub(crate) fn visit_assets(
    root: &Path,
    source: &Path,
    prefix: &str,
    visit: &mut impl FnMut(String, &Path) -> Result<(), String>,
) -> Result<(), String> {
    reject_links(source)?;
    let canonical = fs::canonicalize(source)
        .map_err(|error| format!("cannot read package assets {}: {error}", source.display()))?;
    if !canonical.starts_with(root) {
        return Err(format!("asset escapes project root: {}", source.display()));
    }
    for entry in fs::read_dir(source).map_err(|error| format!("cannot read assets: {error}"))? {
        let entry = entry.map_err(|error| format!("cannot inspect asset: {error}"))?;
        let name = entry
            .file_name()
            .to_str()
            .ok_or("asset path must be UTF-8")?
            .to_owned();
        // Dotfiles such as .env can hold secrets. .well-known is public by design.
        if name.starts_with('.') && name != ".well-known" {
            let text = format!("not packaging dotfile {}", entry.path().display());
            ubi_lang::terminal::report_notice(&format!("ubi: {text}"), &text);
            continue;
        }
        if source == root.join("mobile")
            && matches!(name.as_str(), "node_modules" | "android" | "ios")
        {
            continue;
        }
        validate_relative(&name)?;
        let path = entry.path();
        reject_links(&path)?;
        let metadata = fs::symlink_metadata(&path)
            .map_err(|error| format!("cannot inspect asset: {error}"))?;
        let key = format!("{prefix}{name}");
        if metadata.is_dir() {
            visit_assets(root, &path, &format!("{key}/"), visit)?;
        } else if metadata.is_file() {
            visit(key, &path)?;
        } else {
            return Err(format!("asset is not a regular file: {}", path.display()));
        }
    }
    Ok(())
}

fn validate_relative(name: &str) -> Result<(), String> {
    if name.is_empty()
        || name.contains(['\\', ':'])
        || name.chars().any(char::is_control)
        || name
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
        || !Path::new(name)
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
    {
        return Err(format!("invalid package asset path: {name}"));
    }
    Ok(())
}

fn module_url(name: &str) -> String {
    let mut url = String::new();
    for byte in name.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~' | b'/') {
            url.push(char::from(byte));
        } else {
            url.push_str(&format!("%{byte:02X}"));
        }
    }
    url
}

pub(crate) fn output_directory(path: &Path) -> Result<PathBuf, String> {
    let dir = resolve_system_link(absolute(path)?)?;
    reject_links(&dir)?;
    Ok(dir)
}

/// Follows a link directly under `/`, such as `/tmp` and `/var` on macOS.
/// Only an administrator can create one, so a project cannot redirect output with it.
#[cfg(unix)]
fn resolve_system_link(path: PathBuf) -> Result<PathBuf, String> {
    let top: PathBuf = path.components().take(2).collect();
    if !top.is_symlink() {
        return Ok(path);
    }
    let real = fs::canonicalize(&top)
        .map_err(|error| format!("cannot resolve {}: {error}", top.display()))?;
    Ok(path
        .strip_prefix(&top)
        .map_or(real.clone(), |rest| real.join(rest)))
}

// Windows lets ordinary users create links at the root of a drive.
#[cfg(not(unix))]
fn resolve_system_link(path: PathBuf) -> Result<PathBuf, String> {
    Ok(path)
}

fn absolute(path: &Path) -> Result<PathBuf, String> {
    let path = if path.is_absolute() {
        path.to_owned()
    } else {
        std::env::current_dir()
            .map_err(|error| error.to_string())?
            .join(path)
    };
    let mut result = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                if !result.pop() {
                    return Err("output path escapes filesystem root".to_owned());
                }
            }
            _ => result.push(part.as_os_str()),
        }
    }
    Ok(result)
}

fn reject_links(path: &Path) -> Result<(), String> {
    let mut current = PathBuf::new();
    for part in path.components() {
        current.push(part.as_os_str());
        if matches!(part, Component::Prefix(_)) {
            continue;
        }
        match fs::symlink_metadata(&current) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(format!("package refuses symlink: {}", current.display()))
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("cannot inspect {}: {error}", current.display())),
        }
    }
    Ok(())
}

pub(crate) fn check_parents(path: &Path) -> Result<(), String> {
    for parent in path.ancestors().skip(1) {
        match fs::symlink_metadata(parent) {
            Ok(metadata) if !metadata.is_dir() => {
                return Err(format!(
                    "output parent is not a directory: {}",
                    parent.display()
                ))
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("cannot inspect {}: {error}", parent.display())),
        }
    }
    Ok(())
}
