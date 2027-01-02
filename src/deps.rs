use crate::cli::{load_source, replace_artifact, valid_source_id, SourceBudget};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::path::{Component, Path, PathBuf};
use ubi_lang::{Compiler, Severity, MAX_PACKAGE_BYTES, MAX_PACKAGE_MODULES};

#[path = "generate.rs"]
mod generate;
#[path = "git_source.rs"]
mod git_source;
#[path = "registry.rs"]
mod registry;
#[path = "versions.rs"]
mod versions;

fn validate_location(path: &str) -> Result<(), String> {
    if let Some(version) = path.strip_prefix("registry:") {
        if !valid_version(version) {
            return Err("invalid registry version".into());
        }
    } else if path.starts_with("git+") {
        git_source::parse(path)?;
    } else if path != BUNDLED {
        validate_path(path)?;
    }
    Ok(())
}

const ENTRY: &str = "lib.ubi";

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Lock {
    dependencies: BTreeMap<String, Package>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Package {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    requirement: Option<String>,
    path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    manifest: Option<Manifest>,
    files: BTreeMap<String, String>,
}

const MANIFEST: &str = "ubi.package.json";
const BUNDLED: &str = "bundled:";
const LIBRARIES: &[(&str, &str)] = &[
    (
        include_str!("../std/web/ubi.package.json"),
        include_str!("../std/web/lib.ubi"),
    ),
    (
        include_str!("../std/router/ubi.package.json"),
        include_str!("../std/router/lib.ubi"),
    ),
    (
        include_str!("../std/state/ubi.package.json"),
        include_str!("../std/state/lib.ubi"),
    ),
    (
        include_str!("../std/forms/ubi.package.json"),
        include_str!("../std/forms/lib.ubi"),
    ),
    (
        include_str!("../ubi-ui/packages/ubi-ui/ubi.package.json"),
        include_str!("../ubi-ui/packages/ubi-ui/components.ubi"),
    ),
    (
        include_str!("../std/date/ubi.package.json"),
        include_str!("../std/date/lib.ubi"),
    ),
    (
        include_str!("../std/net/ubi.package.json"),
        include_str!("../std/net/lib.ubi"),
    ),
    (
        include_str!("../std/server/ubi.package.json"),
        include_str!("../std/server/lib.ubi"),
    ),
    (
        include_str!("../std/storage/ubi.package.json"),
        include_str!("../std/storage/lib.ubi"),
    ),
    (
        include_str!("../std/pattern/ubi.package.json"),
        include_str!("../std/pattern/lib.ubi"),
    ),
    (
        include_str!("../std/math/ubi.package.json"),
        include_str!("../std/math/lib.ubi"),
    ),
    (
        include_str!("../std/slug/ubi.package.json"),
        include_str!("../std/slug/lib.ubi"),
    ),
    (
        include_str!("../std/semver/ubi.package.json"),
        include_str!("../std/semver/lib.ubi"),
    ),
    (
        include_str!("../std/duration/ubi.package.json"),
        include_str!("../std/duration/lib.ubi"),
    ),
    (
        include_str!("../std/markdown/ubi.package.json"),
        include_str!("../std/markdown/lib.ubi"),
    ),
    (
        include_str!("../std/diff/ubi.package.json"),
        include_str!("../std/diff/lib.ubi"),
    ),
    (
        include_str!("../std/collections/ubi.package.json"),
        include_str!("../std/collections/lib.ubi"),
    ),
    (
        include_str!("../std/pagination/ubi.package.json"),
        include_str!("../std/pagination/lib.ubi"),
    ),
    (
        include_str!("../std/validation/ubi.package.json"),
        include_str!("../std/validation/lib.ubi"),
    ),
    (
        include_str!("../std/color/ubi.package.json"),
        include_str!("../std/color/lib.ubi"),
    ),
    (
        include_str!("../std/url/ubi.package.json"),
        include_str!("../std/url/lib.ubi"),
    ),
    (
        include_str!("../std/csv/ubi.package.json"),
        include_str!("../std/csv/lib.ubi"),
    ),
    (
        include_str!("../std/maps/ubi.package.json"),
        include_str!("../std/maps/lib.ubi"),
    ),
    (
        include_str!("../std/result/ubi.package.json"),
        include_str!("../std/result/lib.ubi"),
    ),
    (
        include_str!("../std/option/ubi.package.json"),
        include_str!("../std/option/lib.ubi"),
    ),
    (
        include_str!("../std/numbers/ubi.package.json"),
        include_str!("../std/numbers/lib.ubi"),
    ),
    (
        include_str!("../std/text/ubi.package.json"),
        include_str!("../std/text/lib.ubi"),
    ),
    (
        include_str!("../std/lists/ubi.package.json"),
        include_str!("../std/lists/lib.ubi"),
    ),
];

/// Released sources that later changed without a new package version. Locks pin
/// exact bytes, so even a comment edit needs the released source kept here.
const PREVIOUS: &[(&str, &str)] = &[
    (
        "@ubi/color",
        include_str!("../std/color/legacy/ubi-0.3.0.ubi"),
    ),
    (
        "@ubi/lists",
        include_str!("../std/lists/legacy/ubi-0.3.0.ubi"),
    ),
    ("@ubi/url", include_str!("../std/url/legacy/ubi-0.3.0.ubi")),
    (
        "@ubi/storage",
        include_str!("../std/storage/legacy/ubi-0.5.0.ubi"),
    ),
    (
        "@ubi/validation",
        include_str!("../std/validation/legacy/ubi-0.3.0.ubi"),
    ),
];

#[derive(Deserialize, Serialize, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
struct Manifest {
    name: String,
    version: String,
    exports: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    dependencies: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    generators: BTreeMap<String, BTreeMap<String, String>>,
}

fn valid_version(value: &str) -> bool {
    value.split('.').count() == 3
        && value
            .split('.')
            .all(|n| n.parse::<u32>().is_ok_and(|v| v.to_string() == n))
}

impl Manifest {
    fn validate(&self, name: &str) -> Result<(), String> {
        validate_name(&self.name)?;
        if !(self.name == name
            || (!name.starts_with('@') && self.name.strip_prefix("@ubi/") == Some(name)))
            || !valid_version(&self.version)
            || self.exports != ENTRY
        {
            return Err(format!(
                "expected {name}, numeric major.minor.patch and exports lib.ubi in {MANIFEST}"
            ));
        }
        for (dep, version) in &self.dependencies {
            validate_name(dep)?;
            if !dep.starts_with('@')
                || dep == name
                || !valid_version(version.strip_prefix(['^', '~']).unwrap_or(version))
            {
                return Err(format!("invalid dependency {dep}"));
            }
        }
        for (key, files) in &self.generators {
            validate_name(key)?;
            if key.starts_with('@') || files.is_empty() || files.len() > MAX_PACKAGE_MODULES {
                return Err(format!("invalid generator {key}"));
            }
            let mut seen = BTreeSet::new();
            for id in files.keys() {
                if !id.starts_with("src/") && !id.starts_with("tests/")
                    || !valid_source_id(id)
                    || !id.split('/').all(|p| portable(p) && !p.starts_with('.'))
                    || !seen.insert(id.to_lowercase())
                {
                    return Err(format!("invalid generated path {id}"));
                }
            }
            reject_collisions(&seen)?;
        }
        Ok(())
    }
}

fn parse_manifest(bytes: &[u8]) -> Result<Manifest, String> {
    let m: Manifest =
        serde_json::from_slice(bytes).map_err(|e| format!("invalid {MANIFEST}: {e}"))?;
    m.validate(&m.name)?;
    Ok(m)
}

fn source_revision(source: &str) -> Result<String, String> {
    let mut compiler = Compiler::new();
    compiler
        .add_source(ENTRY, source.as_bytes().to_vec())
        .map_err(|e| format!("invalid library source: {e:?}"))?;
    let found = compiler.source_revisions().into_iter().next();
    Ok(found.ok_or("missing source revision")?.revision)
}

fn bundled(name: &str) -> Result<(Manifest, &'static str), String> {
    for (json, source) in LIBRARIES {
        let m = parse_manifest(json.as_bytes())?;
        if m.name == name {
            return Ok((m, source));
        }
    }
    Err(format!("unknown bundled package {name}; try ubi search"))
}

pub(crate) fn run(
    root: &Path,
    command: &str,
    args: &[String],
    stdout: &mut impl Write,
) -> Result<u8, String> {
    let lock_path = root.join("ubi.lock.json");
    let mut lock: Lock = match read_file(&lock_path)? {
        Some(bytes) => {
            serde_json::from_slice(&bytes).map_err(|e| format!("invalid ubi.lock.json: {e}"))?
        }
        None => Lock::default(),
    };
    let mut names = BTreeSet::new();
    for (name, package) in &lock.dependencies {
        validate_name(name)?;
        if !names.insert(name.to_ascii_lowercase()) {
            return Err(format!("duplicate package name: {name}"));
        }
        validate_location(&package.path)?;
        if let Some(req) = &package.requirement {
            if !package
                .path
                .strip_prefix("registry:")
                .is_some_and(|v| versions::matches(req, v))
            {
                return Err(format!("invalid version pin for {name}"));
            }
        }
        if let Some(m) = &package.manifest {
            m.validate(name)?;
        }
        validate_files(&package.files)?;
    }
    match (command, args) {
        ("publish", []) => {
            let spec = registry::publish(root, &lock)?;
            writeln!(stdout, "{spec}").map_err(|e| e.to_string())?;
            return Ok(0);
        }
        ("search", [] | [_]) => {
            let mut results = registry::search()?;
            for (json, _) in LIBRARIES {
                let m = parse_manifest(json.as_bytes())?;
                results.insert((m.name, m.version));
            }
            for (name, version) in results {
                if name.contains(args.first().map_or("", String::as_str)) {
                    writeln!(stdout, "{name} {version}").map_err(|e| e.to_string())?;
                }
            }
            return Ok(0);
        }
        ("generate", _) => {
            let dry = args.last().is_some_and(|s| s == "--dry-run");
            let generated;
            let files = match &args[..args.len() - usize::from(dry)] {
                [key] => {
                    let mut matches = lock.dependencies.values()
                        .filter_map(|p| p.manifest.as_ref())
                        .filter_map(|m| m.generators.get(key));
                    let files = matches.next().ok_or("unknown generator")?;
                    if matches.next().is_some() {
                        return Err("ambiguous generator name".into());
                    }
                    files
                }
                [kind, source, name] if matches!(kind.as_str(), "json" | "http" | "cli") => {
                    generated = generate::record(root, kind, source, name)?;
                    &generated
                }
                _ => return Err("expected ubi generate NAME or ubi generate <json|http|cli> <source.ubi> <Record> [--dry-run]".into()),
            };
            for id in files.keys() {
                let path = inspect_components(root, Path::new(id))?;
                crate::package::check_parents(&path)?;
                if metadata(&path)?.is_some() {
                    return Err(format!("conflicting file: {id}"));
                }
                writeln!(stdout, "{id}").map_err(|e| e.to_string())?;
            }
            if !dry {
                for (id, text) in files {
                    create(root, Path::new(id), text.as_bytes())?;
                }
            }
            return Ok(0);
        }
        ("update", _) => {
            let dry = args.last().is_some_and(|s| s == "--dry-run");
            let args = &args[..args.len() - usize::from(dry)];
            if args.len() > 1 {
                return Err("expected ubi update [NAME] [--dry-run]".into());
            }
            return update(root, lock, args.first(), dry, stdout);
        }
        ("outdated", []) => {
            let releases = registry::search()?;
            for (name, p) in &lock.dependencies {
                let Some(current) = p.path.strip_prefix("registry:") else {
                    continue;
                };
                let Some(latest) = releases
                    .iter()
                    .filter(|(n, _)| n == name)
                    .map(|(_, v)| v.as_str())
                    .max_by_key(|v| versions::parts(v))
                else {
                    continue;
                };
                if versions::parts(latest) > versions::parts(current) {
                    let wanted = p
                        .requirement
                        .as_deref()
                        .and_then(|r| versions::latest(&releases, name, r))
                        .filter(|v| versions::parts(v) > versions::parts(current))
                        .unwrap_or(current);
                    writeln!(
                        stdout,
                        "{name} current {current} wanted {wanted} latest {latest}"
                    )
                    .map_err(|e| e.to_string())?;
                }
            }
            return Ok(0);
        }
        ("info", [name]) => {
            let data = if let Some(p) = lock.dependencies.get(name) {
                serde_json::to_value(p)
            } else if let Some((n, v)) = name.rsplit_once('@').filter(|(n, _)| n.starts_with('@')) {
                validate_name(n)?;
                if !valid_version(v) {
                    return Err("expected an exact release".into());
                }
                serde_json::to_value(registry::load(n, v)?.manifest)
            } else {
                serde_json::to_value(bundled(name)?.0)
            }
            .map_err(|e| e.to_string())?;
            writeln!(
                stdout,
                "{}",
                serde_json::to_string_pretty(&data).map_err(|e| e.to_string())?
            )
            .map_err(|e| e.to_string())?;
            return Ok(0);
        }
        ("tree", []) => {
            dependency_tree(&lock, stdout).map_err(|e| e.to_string())?;
            return Ok(0);
        }
        ("verify", []) => {
            for (name, p) in &lock.dependencies {
                for (id, wanted) in &p.files {
                    let relative = Path::new("ubi_modules").join(name).join(id);
                    let path = inspect_components(root, &relative)?;
                    let bytes = read_file(&path)?
                        .ok_or_else(|| format!("missing {}", relative.display()))?;
                    let mut c = Compiler::new();
                    c.add_source(id, bytes)
                        .map_err(|e| format!("invalid {}: {e:?}", relative.display()))?;
                    if c.source_revisions()[0].revision != *wanted {
                        return Err(format!("modified {}", relative.display()));
                    }
                }
                writeln!(stdout, "verified {name}").map_err(|e| e.to_string())?;
            }
            return Ok(0);
        }
        ("list", []) => {
            for (name, package) in lock.dependencies {
                writeln!(stdout, "{name} {}", package.path).map_err(|e| e.to_string())?;
            }
            return Ok(0);
        }
        ("install", []) => {
            let mut remaining: BTreeSet<_> = lock.dependencies.keys().collect();
            while !remaining.is_empty() {
                let name = *remaining
                    .iter()
                    .find(|name| {
                        lock.dependencies[**name]
                            .manifest
                            .as_ref()
                            .is_none_or(|m| m.dependencies.keys().all(|d| !remaining.contains(d)))
                    })
                    .ok_or("cyclic package dependencies")?;
                let pin = &lock.dependencies[name];
                let (_, compiler) = library(root, name, &pin.path, &lock, Some(pin))?;
                install(root, &format!("ubi_modules/{name}"), &compiler)?;
                remaining.remove(name);
            }
            return Ok(0);
        }
        ("add", [spec, ..]) => {
            let source = args.last().is_some_and(|v| v == "--source");
            let operands = &args[..args.len() - usize::from(source)];
            let (name, path) = match operands {
                [_] => match spec.rsplit_once('@') {
                    Some((name, version)) if name.starts_with('@') => {
                        (name, format!("registry:{version}"))
                    }
                    _ => (spec.as_str(), BUNDLED.to_owned()),
                },
                [_, path] => (spec.as_str(), path.clone()),
                _ => return Err("expected ubi add NAME [PATH] [--source]".into()),
            };
            validate_name(name)?;
            if !source && names.contains(&name.to_ascii_lowercase()) {
                return Err(format!("package already tracked: {name}"));
            }
            let requirement = path
                .strip_prefix("registry:")
                .filter(|v| v.starts_with(['^', '~']))
                .map(str::to_owned);
            let path = if let Some(req) = &requirement {
                let available = registry::search()?;
                let version = versions::latest(&available, name, req)
                    .ok_or_else(|| format!("no release satisfies {name}@{req}"))?;
                format!("registry:{version}")
            } else {
                path
            };
            validate_location(&path)?;
            let (mut package, compiler) = library(root, name, &path, &lock, None)?;
            package.requirement = requirement;
            if source {
                install(root, &format!("src/vendor/{name}"), &compiler)?;
                return Ok(0);
            }
            lock.dependencies.insert(name.to_owned(), package);
            let bytes = encode(&lock)?;
            install(root, &format!("ubi_modules/{name}"), &compiler)?;
            replace_artifact(&lock_path, &bytes)?;
            return Ok(0);
        }
        ("remove", [name]) => {
            if lock.dependencies.values().any(|p| {
                p.manifest
                    .as_ref()
                    .is_some_and(|m| m.dependencies.contains_key(name))
            }) {
                return Err(format!("package still required: {name}"));
            }
            if lock.dependencies.remove(name).is_none() {
                return Err(format!("package not tracked: {name}"));
            }
        }
        _ => return Err(format!("invalid arguments for ubi {command}")),
    }
    replace_artifact(&lock_path, &encode(&lock)?)?;
    Ok(0)
}

fn update(
    root: &Path,
    mut lock: Lock,
    target: Option<&String>,
    dry: bool,
    out: &mut impl Write,
) -> Result<u8, String> {
    if let Some(name) = target {
        if !lock.dependencies.contains_key(name) {
            return Err(format!("package not tracked: {name}"));
        }
    }
    let releases = registry::search()?;
    let mut writes = Vec::new();
    let mut pins = Vec::new();
    for (name, old) in &lock.dependencies {
        if target.is_some_and(|t| t != name) {
            continue;
        }
        let Some(req) = old.requirement.as_deref() else {
            continue;
        };
        let Some(next) = versions::latest(&releases, name, req) else {
            continue;
        };
        if versions::parts(next) <= old.path.strip_prefix("registry:").and_then(versions::parts) {
            continue;
        }
        let (_, before) = library(root, name, &old.path, &lock, Some(old))?;
        let (mut new, after) = library(root, name, &format!("registry:{next}"), &lock, None)?;
        if new.files.keys().ne(old.files.keys()) {
            return Err(format!("{name} changed file layout, reinstall manually"));
        }
        for id in old.files.keys() {
            let path = inspect_components(root, &Path::new("ubi_modules").join(name).join(id))?;
            let bytes = before.source_bytes(id).ok_or("missing old source")?;
            if read_file(&path)?.as_deref() != Some(bytes) {
                return Err(format!("missing or edited file: {}", path.display()));
            }
            let replacement = after.source_bytes(id).ok_or("missing new source")?;
            if bytes != replacement {
                writes.push((path, bytes.to_vec(), replacement.to_vec()));
            }
        }
        new.requirement = old.requirement.clone();
        pins.push((name.clone(), new));
    }
    if pins.is_empty() {
        return Ok(0);
    }
    let changes: Vec<_> = pins
        .iter()
        .map(|(n, p)| format!("{n} {} -> {}", lock.dependencies[n].path, p.path))
        .collect();
    lock.dependencies.extend(pins);
    for (name, p) in &lock.dependencies {
        if let Some(m) = &p.manifest {
            for (dep, req) in &m.dependencies {
                let selected = lock
                    .dependencies
                    .get(dep)
                    .and_then(|p| p.manifest.as_ref())
                    .ok_or("missing dependency")?;
                check_requirement(name, dep, req, &selected.version)?;
            }
        }
    }
    let encoded = encode(&lock)?;
    if dry {
        for line in changes {
            writeln!(out, "{line}").map_err(|e| e.to_string())?
        }
        return Ok(0);
    }
    let mut done = 0;
    let result = (|| {
        for (path, _, bytes) in &writes {
            replace_artifact(path, bytes)?;
            done += 1;
        }
        replace_artifact(&root.join("ubi.lock.json"), &encoded)
    })();
    if let Err(mut error) = result {
        for (path, original, _) in writes[..done].iter().rev() {
            if let Err(e) = replace_artifact(path, original) {
                error.push_str(&format!("; rollback failed: {e}"))
            }
        }
        return Err(error);
    }
    Ok(0)
}

fn dependency_tree(lock: &Lock, out: &mut impl Write) -> std::io::Result<()> {
    let deps = &lock.dependencies;
    let children: BTreeSet<_> = deps
        .values()
        .filter_map(|p| p.manifest.as_ref())
        .flat_map(|m| m.dependencies.keys())
        .collect();
    let mut seen = BTreeSet::new();
    for root in deps
        .keys()
        .filter(|n| !children.contains(n))
        .chain(deps.keys())
    {
        if seen.contains(root) {
            continue;
        }
        let mut pending = vec![(root, 0usize)];
        while let Some((name, depth)) = pending.pop() {
            write!(
                out,
                "{}{}",
                "  ".repeat(depth.min(40)),
                if depth == 0 { "" } else { "- " }
            )?;
            let Some(p) = deps.get(name) else {
                writeln!(out, "{name} (missing)")?;
                continue;
            };
            let version = p
                .manifest
                .as_ref()
                .map_or(p.path.as_str(), |m| m.version.as_str());
            if !seen.insert(name) {
                writeln!(out, "{name} {version} (seen)")?;
                continue;
            }
            writeln!(out, "{name} {version}")?;
            if let Some(m) = &p.manifest {
                pending.extend(m.dependencies.keys().rev().map(|n| (n, depth + 1)))
            }
        }
    }
    Ok(())
}

fn encode(lock: &Lock) -> Result<Vec<u8>, String> {
    let mut bytes = serde_json::to_vec_pretty(lock).map_err(|e| e.to_string())?;
    bytes.push(b'\n');
    if bytes.len() > MAX_PACKAGE_BYTES {
        return Err("ubi.lock.json exceeds size limit".into());
    }
    Ok(bytes)
}

fn check(compiler: &Compiler) -> Result<(), String> {
    if let Some(error) = compiler
        .check()
        .diagnostics
        .iter()
        .find(|d| d.severity == Severity::Error)
    {
        return Err(format!("invalid library: {} {}", error.code, error.message));
    }
    Ok(())
}

// Check the same graph the consumer will see. Dependency files are read
// from installed packages and verified against their own pins.
fn check_requirement(owner: &str, dep: &str, req: &str, version: &str) -> Result<(), String> {
    if versions::matches(req, version) {
        return Ok(());
    }
    Err(format!(
        "dependency conflict: {owner} requires {dep}@{req}, lock selects {version}"
    ))
}

#[test]
fn conflict_identifies_both_packages() {
    let err = check_requirement("@app/ui", "@app/base", "^1.0.0", "2.0.0").unwrap_err();
    assert_eq!(
        err,
        "dependency conflict: @app/ui requires @app/base@^1.0.0, lock selects 2.0.0"
    );
}

fn library(
    root: &Path,
    name: &str,
    path: &str,
    lock: &Lock,
    pin: Option<&Package>,
) -> Result<(Package, Compiler), String> {
    let snapshot = path
        .starts_with("git+")
        .then(|| git_source::Snapshot::fetch(root, path))
        .transpose()?;
    let mut published = None;
    let (manifest, dir, embedded) = if let Some(version) = path.strip_prefix("registry:") {
        let release = registry::load(name, version)?;
        published = Some(release.sources);
        (Some(release.manifest), None, None)
    } else if let Some(git) = &snapshot {
        (Some(parse_manifest(&git.read(MANIFEST)?)?), None, None)
    } else if path == BUNDLED {
        let (mut m, mut src) = bundled(name)?;
        // Existing locks pin the exact original source, even for bundled libraries.
        if name == "@ubi/http"
            && pin
                .and_then(|p| p.manifest.as_ref())
                .is_some_and(|m| m.version == "0.1.0")
        {
            m.version = "0.1.0".into();
            src = include_str!("../std/net/legacy/0.1.0.ubi");
        }
        if name == "@ubi/server"
            && pin
                .and_then(|p| p.manifest.as_ref())
                .is_some_and(|m| m.version == "0.1.0")
        {
            m.version = "0.1.0".into();
            src = include_str!("../std/server/legacy/0.1.0.ubi");
        }
        if let Some(revision) = pin.and_then(|p| p.files.get(ENTRY)) {
            for (_, previous) in PREVIOUS.iter().filter(|(library, _)| *library == name) {
                if source_revision(previous)? == *revision {
                    src = previous;
                }
            }
        }
        (Some(m), None, Some(src))
    } else {
        let dir = source_dir(root, path)?;
        let m = read_file(&dir.join(MANIFEST))?
            .as_deref()
            .map(parse_manifest)
            .transpose()?;
        // Legacy locks pin only source bytes. Never adopt recipes on restore.
        let m = if pin.is_some_and(|p| p.manifest.is_none()) {
            None
        } else {
            m
        };
        (m, Some(dir), None)
    };
    if pin.is_some_and(|p| p.manifest != manifest) {
        return Err("package manifest changed since add".into());
    }
    if let Some(m) = &manifest {
        m.validate(name)?;
        for (dep, version) in &m.dependencies {
            let locked = lock
                .dependencies
                .get(dep)
                .and_then(|p| p.manifest.as_ref())
                .ok_or_else(|| {
                    format!("{name} requires {dep}: add {dep} version {version} first")
                })?;
            check_requirement(name, dep, version, &locked.version)?;
        }
    }
    let mut compiler = Compiler::new();
    let mut budget = SourceBudget::default();
    let mut package_bytes = 0;
    let mut pending = BTreeSet::from([ENTRY.to_owned()]);
    let mut files = BTreeMap::new();
    while !pending.is_empty() {
        for id in pending {
            if !valid_source_id(&id) || !id.split('/').all(portable) {
                return Err(format!("invalid source path {id}"));
            }
            let dependency = id
                .strip_prefix("ubi_modules/")
                .map(|tail| {
                    let (scope, rest) = tail.split_once('/').ok_or("invalid dependency")?;
                    let (pkg, file) = rest.split_once('/').ok_or("invalid dependency")?;
                    let key = format!("{scope}/{pkg}");
                    let revision = lock
                        .dependencies
                        .get(&key)
                        .and_then(|p| p.files.get(file))
                        .ok_or("unlocked dependency")?;
                    Ok::<_, String>(revision)
                })
                .transpose()?;
            let expected = if let Some(rev) = dependency {
                Some(rev)
            } else if let Some(p) = pin {
                Some(p.files.get(&id).ok_or("unpinned library source")?)
            } else {
                None
            };
            let bytes = if let Some(files) = published.as_mut().filter(|_| dependency.is_none()) {
                files
                    .remove(&id)
                    .ok_or("missing published source")?
                    .into_bytes()
            } else if let Some(git) = snapshot.as_ref().filter(|_| dependency.is_none()) {
                git.read(&id)?
            } else if let Some(entry) = embedded.filter(|_| dependency.is_none()) {
                let source = if id == ENTRY {
                    entry
                } else if name == "@ubi/ui" {
                    include!(concat!(env!("OUT_DIR"), "/ui_sources.rs"))
                } else {
                    return Err("missing bundled module".into());
                };
                source.as_bytes().to_vec()
            } else {
                let base = if dependency.is_some() {
                    root
                } else {
                    dir.as_deref().ok_or("missing package root")?
                };
                inspect_components(base, Path::new(&id))?;
                load_source(base, &id, true, &mut budget)?
                    .ok_or_else(|| format!("missing library source: {id}"))?
            };
            if dependency.is_none() {
                package_bytes += bytes.len();
                if package_bytes > MAX_PACKAGE_BYTES {
                    return Err(format!("{name} exceeds the 4 MiB package limit"));
                }
            }
            compiler
                .add_source(&id, bytes)
                .map_err(|e| format!("invalid library source: {e:?}"))?;
            let revision = compiler
                .source_revisions()
                .into_iter()
                .find(|s| s.id == id)
                .ok_or("missing source revision")?
                .revision;
            if expected.is_some_and(|r| r != &revision) {
                return Err("library source changed since add".into());
            }
            if dependency.is_none() {
                files.insert(id, revision);
            }
        }
        pending = BTreeSet::new();
        for import in compiler.check().imports {
            let Some(target) = import.target_id else {
                continue;
            };
            if !import.importer_id.starts_with("ubi_modules/")
                && target.starts_with("ubi_modules/")
                && !manifest
                    .as_ref()
                    .is_some_and(|m| m.dependencies.contains_key(&import.path))
            {
                return Err(format!("undeclared dependency {}", import.path));
            }
            if !compiler.contains_source(&target) {
                pending.insert(target);
            }
        }
    }
    validate_files(&files)?;
    if pin.is_some_and(|p| p.files != files) {
        return Err("library graph differs from ubi.lock.json".into());
    }
    check(&compiler)?;
    Ok((
        Package {
            requirement: pin.and_then(|p| p.requirement.clone()),
            path: path.into(),
            manifest,
            files,
        },
        compiler,
    ))
}

pub(crate) fn desktop_starter(root: &Path) -> Result<BTreeMap<String, String>, String> {
    let name = "@ubi/ui";
    let mut lock = Lock::default();
    let (package, compiler) = library(root, name, BUNDLED, &lock, None)?;
    let mut files = package
        .manifest
        .as_ref()
        .and_then(|manifest| manifest.generators.get("counter"))
        .ok_or("missing bundled counter generator")?
        .clone();
    let test = files
        .remove("tests/counter.ubi")
        .ok_or("missing counter test")?;
    files.insert("tests/main.ubi".into(), test);
    for id in package.files.keys() {
        let bytes = compiler.source_bytes(id).ok_or("missing UI source")?;
        let source = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
        files.insert(format!("ubi_modules/{name}/{id}"), source.into());
    }
    lock.dependencies.insert(name.into(), package);
    files.insert(
        "ubi.lock.json".into(),
        String::from_utf8(encode(&lock)?).map_err(|e| e.to_string())?,
    );
    Ok(files)
}

fn install(root: &Path, name: &str, compiler: &Compiler) -> Result<(), String> {
    let base = Path::new(name);
    let mut missing = Vec::new();
    for source in compiler.source_revisions() {
        if source.id.starts_with("ubi_modules/") {
            continue;
        }
        let bytes = compiler
            .source_bytes(&source.id)
            .ok_or("missing source snapshot")?;
        let relative = base.join(&source.id);
        let path = inspect_components(root, &relative)?;
        match read_file(&path)? {
            Some(existing) if existing != bytes => {
                return Err(format!("conflicting file: {}", path.display()))
            }
            Some(_) => (),
            None => missing.push((relative, bytes)),
        }
    }
    for (relative, bytes) in missing {
        create(root, &relative, bytes)?;
    }
    Ok(())
}

fn create(root: &Path, relative: &Path, bytes: &[u8]) -> Result<(), String> {
    let path = inspect_components(root, relative)?;
    let parent = path.parent().ok_or("missing package directory")?;
    fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    inspect_components(root, relative)?;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|e| format!("cannot create {}: {e}", path.display()))?;
    file.write_all(bytes)
        .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    Ok(())
}

fn metadata(path: &Path) -> Result<Option<fs::Metadata>, String> {
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("cannot inspect {}: {e}", path.display())),
    };
    #[cfg(windows)]
    let linked = std::os::windows::fs::MetadataExt::file_attributes(&meta) & 0x400 != 0;
    #[cfg(not(windows))]
    let linked = meta.is_symlink();
    if linked {
        return Err(format!("refusing linked path: {}", path.display()));
    }
    Ok(Some(meta))
}

fn read_file(path: &Path) -> Result<Option<Vec<u8>>, String> {
    let Some(meta) = metadata(path)? else {
        return Ok(None);
    };
    if !meta.is_file() || meta.len() > MAX_PACKAGE_BYTES as u64 {
        return Err(format!(
            "expected a bounded regular file: {}",
            path.display()
        ));
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|f| f.take(MAX_PACKAGE_BYTES as u64 + 1).read_to_end(&mut bytes))
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    if bytes.len() > MAX_PACKAGE_BYTES {
        return Err(format!("file too large: {}", path.display()));
    }
    Ok(Some(bytes))
}

fn inspect_components(root: &Path, path: &Path) -> Result<PathBuf, String> {
    let mut current = if path.is_absolute() {
        PathBuf::new()
    } else {
        root.to_owned()
    };
    for part in path.components() {
        match part {
            Component::CurDir => continue,
            Component::ParentDir => {
                current.pop();
            }
            Component::Normal(segment) => {
                current.push(segment);
                metadata(&current)?;
            }
            _ => current.push(part),
        }
    }
    Ok(current)
}

fn source_dir(root: &Path, path: &str) -> Result<PathBuf, String> {
    let dir = inspect_components(root, Path::new(path))?;
    let dir = fs::canonicalize(dir).map_err(|e| format!("cannot resolve library {path}: {e}"))?;
    metadata(&dir.join(ENTRY))?;
    Ok(dir)
}

fn validate_path(path: &str) -> Result<(), String> {
    if path.is_empty()
        || path.starts_with("//")
        || path.starts_with(r"\\")
        || path.chars().any(char::is_control)
    {
        return Err(format!("invalid library directory: {path}"));
    }
    for part in Path::new(path).components() {
        match part {
            Component::Normal(segment) if !portable(segment.to_str().unwrap_or_default()) => {
                return Err(format!("invalid library directory: {path}"))
            }
            Component::Prefix(prefix)
                if !matches!(prefix.kind(), std::path::Prefix::Disk(_))
                    || !Path::new(path).is_absolute() =>
            {
                return Err(format!("invalid library drive: {path}"))
            }
            Component::RootDir if !Path::new(path).is_absolute() => {
                return Err(format!("invalid library root: {path}"))
            }
            _ => (),
        }
    }
    Ok(())
}

fn validate_name(name: &str) -> Result<(), String> {
    if !ubi_lang::valid_package_name(name) {
        return Err(format!("invalid package name: {name}"));
    }
    Ok(())
}

fn portable(part: &str) -> bool {
    if part.is_empty()
        || part.ends_with([' ', '.'])
        || part.contains(['<', '>', ':', '"', '|', '?', '*', '\\'])
    {
        return false;
    }
    let stem = part
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    !matches!(
        stem.as_str(),
        "CON" | "NUL" | "AUX" | "PRN" | "CONIN$" | "CONOUT$"
    ) && !stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"))
        .is_some_and(|n| "0123456789¹²³".contains(n) && n.chars().count() == 1)
}

fn validate_files(files: &BTreeMap<String, String>) -> Result<(), String> {
    if !files.contains_key(ENTRY) || files.len() > MAX_PACKAGE_MODULES {
        return Err("invalid library source graph".into());
    }
    let mut paths = BTreeSet::new();
    for (id, revision) in files {
        if !valid_source_id(id)
            || !id.split('/').all(portable)
            || !paths.insert(id.to_lowercase())
            || !revision
                .strip_prefix("sha256:")
                .is_some_and(|hash| hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err(format!("invalid library pin: {id}"));
        }
    }
    reject_collisions(&paths)
}

fn reject_collisions(paths: &BTreeSet<String>) -> Result<(), String> {
    for id in paths {
        for (slash, _) in id.match_indices('/') {
            if paths.contains(&id[..slash]) {
                return Err(format!("file used as a directory: {id}"));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_names_exclude_traversal_devices_and_streams() {
        for name in [
            "", "..", "/tmp", "a/b", r"a\b", "CON", "nul", "COM1", "Lpt9", "a:b", "a.", "a ",
        ] {
            assert!(validate_name(name).is_err(), "{name}");
        }
        assert!(validate_name("math_utils-2").is_ok());
    }

    #[test]
    fn reject_edited_pins_before_accessing_paths() {
        let revision = format!("sha256:{}", "0".repeat(64));
        for id in [
            "../lib.ubi",
            "LIB.ubi",
            "aux.ubi",
            "x /file.ubi",
            "x:foo.ubi",
            "lib.ubi/file.ubi",
        ] {
            let files = BTreeMap::from([
                (ENTRY.into(), revision.clone()),
                (id.into(), revision.clone()),
            ]);
            assert!(validate_files(&files).is_err(), "{id}");
        }
    }
}
