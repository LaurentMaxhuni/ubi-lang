//! Public independent SPEC section 22 portable-package and durable CLI conformance.
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

struct Project(PathBuf);

#[test]
fn web_pages_example_packages_both_pages() {
    let p = Project::new();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/web-pages");
    let out = p.0.join("dist");
    let packaged = package_web(&root, "src/main.ubi", &out);
    assert!(
        packaged.status.success(),
        "{}",
        String::from_utf8_lossy(&packaged.stderr)
    );
    for (name, title, link) in [
        ("index.html", "Field notes", "/about.html"),
        ("about.html", "About the notebook", "/"),
    ] {
        let html = fs::read_to_string(out.join(name)).unwrap();
        assert!(html.contains(&format!("<h1>{title}</h1>")));
        assert!(html.contains(&format!("href=\"{link}\"")));
        assert!(html.contains("href=\"/style.css\""));
        assert!(!html.contains("<script"));
    }
    for name in [
        "style.css",
        "robots.txt",
        "sitemap.xml",
        "modules/src/main.mjs",
    ] {
        assert!(out.join(name).is_file(), "{name}");
    }
}

fn website() -> Project {
    let p = Project::new();
    assert!(p.run(&["add", "@ubi/web"]).status.success());
    fs::create_dir(p.0.join("src")).unwrap();
    fs::write(
        p.0.join("src/main.ubi"),
        include_str!("fixtures/web-pages.ubi"),
    )
    .unwrap();
    p
}

const PACKAGE_SITE: &[&str] = &["package", "src/main.ubi", "--target", "web"];

#[test]
fn website_packages_without_node_or_host_and_preserves_old_outputs() {
    let p = website();
    let out = Command::new(env!("CARGO_BIN_EXE_ubi"))
        .current_dir(&p.0)
        .env("PATH", "")
        .args(PACKAGE_SITE)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let dist = p.0.join(".ubi-dist/web");
    let read = |name: &str| fs::read_to_string(dist.join(name)).unwrap();
    assert!(read("index.html").contains("<main>Home page</main>"));
    assert!(read("café/index.html").contains("Menu"));
    assert!(read("sitemap.xml").contains("/caf%C3%A9/"));
    assert!(read("robots.txt").contains("https://example.com/sitemap.xml"));
    assert!(dist.join("modules/src/main.mjs").is_file());
    let src = p.0.join("src/main.ubi");
    fs::write(
        &src,
        fs::read_to_string(&src).unwrap().replace("/café/", "/new/"),
    )
    .unwrap();
    fs::create_dir(p.0.join("web")).unwrap();
    fs::write(p.0.join("web/style.css"), "body {}").unwrap();
    assert!(p.run(PACKAGE_SITE).status.success());
    assert_eq!(read("style.css"), "body {}");
    assert!(read("café/index.html").contains("Menu"));
    assert!(read("new/index.html").contains("Menu"));
    assert!(!read("sitemap.xml").contains("caf"));
}

#[test]
fn website_preflights_assets_before_writing() {
    for name in [
        "index.html",
        "Index.html",
        "café",
        "café/index.html/file",
        "Robots.txt",
        "MODULES/src/Main.mjs",
    ] {
        let p = website();
        let path = p.0.join("web").join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "conflict").unwrap();
        let out = p.run(PACKAGE_SITE);
        let error = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && error.contains("conflict") && error.contains(name),
            "{name}: {error}"
        );
        assert!(!p.0.join(".ubi-dist/web/index.html").exists());
    }
}

#[test]
fn website_overrides_metadata_and_rewrites_scripts() {
    let p = website();
    let web = p.0.join("web");
    fs::create_dir(&web).unwrap();
    fs::write(web.join("robots.txt"), "custom robots").unwrap();
    fs::write(web.join("sitemap.xml"), "custom sitemap").unwrap();
    fs::write(web.join("page.js"), "import '/__ubi/modules/src/main.mjs';").unwrap();
    let out = p.run(PACKAGE_SITE);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let read = |name: &str| fs::read_to_string(p.0.join(".ubi-dist/web").join(name)).unwrap();
    assert_eq!(read("robots.txt"), "custom robots");
    assert_eq!(read("sitemap.xml"), "custom sitemap");
    assert_eq!(read("page.js"), "import './modules/src/main.mjs';");
}

#[test]
fn website_detection_ignores_local_site_records() {
    let p = website();
    fs::write(
        p.0.join("src/main.ubi"),
        r#"import { text } from "@ubi/web";
        export record Site { name: string }
        export fn site() Site { Site { name: "Local" } }"#,
    )
    .unwrap();
    fs::create_dir(p.0.join("web")).unwrap();
    for name in ["index.html", "app.js", "style.css", "storage.js"] {
        fs::write(p.0.join("web").join(name), "custom").unwrap();
    }
    let out = p.run(PACKAGE_SITE);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        fs::read_to_string(p.0.join(".ubi-dist/web/index.html")).unwrap(),
        "custom"
    );
}

#[test]
fn universal_starter_checks_one_entry_across_targets() {
    let project = Project::new();
    let made = project.run(&["new", "counter", "--template", "universal"]);
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    let root = project.0.join("counter");
    let guide = fs::read_to_string(root.join("README.md")).unwrap();
    for flag in ["--desktop", "--web", "--android", "--ios"] {
        assert!(guide.contains(flag) && String::from_utf8_lossy(&made.stdout).contains(flag));
    }
    for args in [
        &["test"][..],
        &["check", "--target", "desktop"],
        &["check", "--target", "web"],
        &["check", "--target", "mobile"],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_ubi"))
            .current_dir(&root)
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

#[test]
fn package_validates_all_branding_flags_before_building() {
    let project = Project::new();
    for (flags, expected) in [
        ("--app-name Demo", "require --standalone"),
        ("--standalone --msi", "--msi requires --app-name"),
        ("--standalone --app-name ../escape", "invalid app name"),
        ("--app-name CON --standalone", "invalid app name"),
        ("--standalone --publisher Demo", "require --msi"),
        (
            "--msi --standalone --app-name Demo --app-version 256.0.0",
            "--app-version requires",
        ),
    ] {
        let mut args = vec!["package", "--target", "cli"];
        args.extend(flags.split_whitespace());
        let output = project.run(&args);
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(
            !output.status.success() && error.contains(expected),
            "{flags}: {error}"
        );
    }
}

impl Project {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let p = std::env::temp_dir().join(format!(
            "ubi-v1-package-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&p).unwrap();
        Self(p)
    }
    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_ubi"))
            .current_dir(&self.0)
            .args(args)
            .output()
            .unwrap()
    }
    fn init(&self) {
        let out = self.run(&["init", "app", "--template", "app"]);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    fn package(&self, target: &str) {
        let out = Command::new(env!("CARGO_BIN_EXE_ubi"))
            .current_dir(self.0.join("app"))
            .args(["package", "--target", target])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    fn cli(&self, args: &[&str]) -> Output {
        Command::new("node")
            .arg(self.0.join("app/.ubi-dist/cli/run.mjs"))
            .args(args)
            .output()
            .unwrap()
    }
}
impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn init_preflights_existing_files_without_clobber_or_partial_creation() {
    let p = Project::new();
    fs::create_dir_all(p.0.join("app")).unwrap();
    fs::write(p.0.join("app/ubi.json"), "user config").unwrap();
    fs::write(p.0.join("app/keep.txt"), "unrelated").unwrap();
    let out = p.run(&["init", "app"]);
    assert!(!out.status.success());
    assert_eq!(
        fs::read_to_string(p.0.join("app/ubi.json")).unwrap(),
        "user config"
    );
    assert_eq!(fs::read_dir(p.0.join("app")).unwrap().count(), 2);
}

#[test]
fn portable_packages_have_modules_assets_and_safe_host_configurations() {
    let p = Project::new();
    p.init();
    for target in ["web", "cli", "mobile"] {
        p.package(target);
        let out = p.0.join("app/.ubi-dist").join(target);
        let assets = if target == "mobile" {
            out.join("www")
        } else {
            out.clone()
        };
        assert!(assets.join("modules/src/main.mjs").is_file());
        if target == "cli" {
            assert!(out.join("run.mjs").is_file());
            continue;
        }
        for asset in ["index.html", "app.js", "style.css", "storage.js"] {
            assert!(assets.join(asset).is_file(), "missing {target}/{asset}");
        }
        let app = fs::read_to_string(assets.join("app.js")).unwrap();
        assert!(!app.contains("/__ubi/"));
        assert!(app.contains("./modules/"));
        if target == "mobile" {
            let config: serde_json::Value =
                serde_json::from_slice(&fs::read(out.join("capacitor.config.json")).unwrap())
                    .unwrap();
            assert!(config.get("server").and_then(|s| s.get("url")).is_none());
            assert!(out.join("native.mjs").is_file());
            assert!(out.join("package-lock.json").is_file());
        }
    }
}

#[test]
fn packaged_cli_creates_validates_completes_filters_deletes_and_reloads_tasks() {
    let p = Project::new();
    p.init();
    p.package("cli");
    for args in [
        &["add", "write tests"][..],
        &["add", "ship app"][..],
        &["complete", "1"][..],
    ] {
        let out = p.cli(args);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let active = p.cli(&["list", "active"]);
    assert!(active.status.success());
    let active = String::from_utf8_lossy(&active.stdout);
    assert!(active.contains("ship app"));
    assert!(!active.contains("write tests"));
    let completed = p.cli(&["list", "completed"]);
    assert!(completed.status.success());
    assert!(String::from_utf8_lossy(&completed.stdout).contains("write tests"));
    let before = fs::read(p.0.join("app/.ubi-dist/cli/tasks.json")).unwrap();
    assert!(!p.cli(&["add", "   "]).status.success());
    assert_eq!(
        fs::read(p.0.join("app/.ubi-dist/cli/tasks.json")).unwrap(),
        before
    );
    assert!(p.cli(&["delete", "1"]).status.success());
    let all = p.cli(&["list"]);
    assert!(all.status.success());
    assert!(!String::from_utf8_lossy(&all.stdout).contains("write tests"));
    assert!(String::from_utf8_lossy(&all.stdout).contains("ship app"));
}

#[test]
fn corrupt_or_invalid_persistence_is_preserved_and_reported() {
    let p = Project::new();
    p.init();
    p.package("cli");
    let store = p.0.join("app/.ubi-dist/cli/tasks.json");
    for text in ["{","null","[{}]","[{\"id\":1,\"title\":\"\",\"completed\":false}]","[{\"id\":1,\"title\":\"ok\",\"completed\":false},{\"id\":1,\"title\":\"duplicate\",\"completed\":true}]"] {
        fs::write(&store,text).unwrap();let result=p.cli(&["add","keep data"]);assert!(!result.status.success(),"corruption accepted: {text}");assert_eq!(fs::read_to_string(&store).unwrap(),text);assert!(!result.stderr.is_empty());
    }
}

#[test]
fn failed_persistence_leaves_existing_store_untouched() {
    let p = Project::new();
    p.init();
    p.package("cli");
    let store = p.0.join("app/.ubi-dist/cli/tasks.json");
    fs::create_dir(&store).unwrap();
    fs::write(store.join("keep"), "preserve").unwrap();
    let result = p.cli(&["add", "cannot persist"]);
    assert!(!result.status.success());
    assert_eq!(fs::read_to_string(store.join("keep")).unwrap(), "preserve");
    assert!(store.is_dir());
}

#[test]
fn web_failed_writes_and_corrupt_reload_preserve_visible_and_persisted_tasks() {
    let p = Project::new();
    p.init();
    p.package("web");
    let web = p.0.join("app/.ubi-dist/web");
    // Exercise shipped host logic with controllable platform storage and minimal DOM.
    // Real browser accessibility/layout/native launch checks remain separate.
    fs::write(web.join("package.json"), "{\"type\":\"module\"}").unwrap();
    fs::write(web.join("conformance.mjs"),r#"
import assert from 'node:assert/strict';
class Element extends EventTarget {
  constructor(){super();this.children=[];this.hidden=false;this.disabled=false;this.value='';this.textContent='';this.classList={toggle(){}};}
  append(...items){this.children.push(...items);} replaceChildren(...items){this.children=items;}
  querySelector(){return submit;} setAttribute(){} focus(){}
}
const submit=new Element();const nodes=new Map(['#add-task','#title','#tasks','#error','#filter','#empty','#status','#reload'].map(key=>[key,new Element()]));nodes.get('#filter').value='all';
globalThis.document=new EventTarget();document.querySelector=key=>nodes.get(key);document.createElement=()=>new Element();document.hidden=false;globalThis.window=new EventTarget();
let saved=JSON.stringify([{id:1,title:'keep task',completed:false}]);let fail=false;
globalThis.localStorage={getItem:()=>saved,setItem:(key,value)=>{if(fail)throw Error('disk full');saved=value;}};
await import('./app.js');
const titles=()=>nodes.get('#tasks').children.map(row=>row.children[0].textContent);
const settle=async()=>{await new Promise(r=>setImmediate(r));await new Promise(r=>setImmediate(r));};
assert.deepEqual(titles(),['keep task']);const before=saved;
fail=true;nodes.get('#title').value='new task';nodes.get('#add-task').dispatchEvent(new Event('submit',{cancelable:true}));await settle();
assert.equal(saved,before);assert.deepEqual(titles(),['keep task']);assert.equal(nodes.get('#error').hidden,false);assert.equal(nodes.get('#title').value,'new task');
saved='{';nodes.get('#reload').dispatchEvent(new Event('click'));await settle();assert.equal(saved,'{');assert.deepEqual(titles(),['keep task']);assert.equal(nodes.get('#error').hidden,false);assert.equal(submit.disabled,true);
fail=false;saved=JSON.stringify([{id:1,title:'resumed task',completed:true}]);window.dispatchEvent(new Event('pageshow'));await settle();assert.deepEqual(titles(),['resumed task']);assert.equal(nodes.get('#error').hidden,true);assert.equal(submit.disabled,false);
"#).unwrap();
    let output = Command::new("node")
        .arg(web.join("conformance.mjs"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn packaging_preserves_unrelated_output_files_and_rejects_unknown_target() {
    let p = Project::new();
    p.init();
    let dist = p.0.join("app/.ubi-dist/web");
    fs::create_dir_all(&dist).unwrap();
    fs::write(dist.join("keep.txt"), "user data").unwrap();
    p.package("web");
    assert_eq!(
        fs::read_to_string(dist.join("keep.txt")).unwrap(),
        "user data"
    );
    let out = p.run(&["package", "--target", "unsupported"]);
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn public_assets_are_copied_with_relative_paths_and_output_override() {
    let p = Project::new();
    p.init();
    let root = p.0.join("app");
    fs::create_dir_all(root.join("web/assets")).unwrap();
    fs::write(root.join("web/assets/space name.txt"), "asset bytes").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_ubi"))
        .current_dir(&root)
        .args(["package", "--target", "web", "--out-dir", "../custom"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        fs::read_to_string(p.0.join("custom/assets/space name.txt")).unwrap(),
        "asset bytes"
    );
    assert!(p.0.join("custom/modules/src/main.mjs").is_file());
}

#[test]
fn public_asset_symlink_escape_cannot_be_packaged() {
    let p = Project::new();
    p.init();
    fs::write(p.0.join("outside.txt"), "private").unwrap();
    let link = p.0.join("app/web/escape.txt");
    #[cfg(windows)]
    let result = std::os::windows::fs::symlink_file(p.0.join("outside.txt"), &link);
    #[cfg(unix)]
    let result = std::os::unix::fs::symlink(p.0.join("outside.txt"), &link);
    if let Err(error) = result {
        eprintln!("asset symlink check unavailable: {error}");
        return;
    }
    let out = Command::new(env!("CARGO_BIN_EXE_ubi"))
        .current_dir(p.0.join("app"))
        .args(["package", "--target", "web"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(!p.0.join("app/.ubi-dist/web/escape.txt").exists());
    assert_eq!(
        fs::read_to_string(p.0.join("outside.txt")).unwrap(),
        "private"
    );
}

#[test]
fn packaging_replaces_hardlinked_output_without_mutating_unrelated_inode() {
    let p = Project::new();
    p.init();
    let sentinel = p.0.join("external-user-data.txt");
    let contents = b"preserve external bytes\0exactly\n";
    fs::write(&sentinel, contents).unwrap();
    let output = p.0.join("app/.ubi-dist/web");
    fs::create_dir_all(&output).unwrap();
    let artifact = output.join("app.js");
    fs::hard_link(&sentinel, &artifact).unwrap();
    p.package("web");
    assert!(
        fs::read(&sentinel).unwrap() == contents,
        "packaging mutated unrelated hardlink target"
    );
    let generated = fs::read_to_string(artifact).unwrap();
    assert!(generated.contains("./modules/"));
    assert_ne!(generated.as_bytes(), contents);
}

#[test]
fn standalone_cli_ships_one_relocatable_binary_and_preserves_it_on_failure() {
    let project = Project::new();
    fs::write(
        project.0.join("ubi.json"),
        r#"{"schemaVersion":1,"name":"portable","entry":"main.ubi","targets":["cli"]}"#,
    )
    .unwrap();
    let source = project.0.join("main.ubi");
    fs::write(&source, include_str!("../examples/node-free/argv.ubi")).unwrap();
    let args = ["package", "--target", "cli", "--standalone"];
    let built = project.run(&args);
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let dist = project.0.join(".ubi-dist/cli/standalone");
    assert_eq!(fs::read_dir(&dist).unwrap().count(), 1);
    fs::write(source, "export fn main() int = missing").unwrap();
    assert!(!project.run(&args).status.success());
    let destination = Project::new();
    let name = format!("ubi-app{}", std::env::consts::EXE_SUFFIX);
    let app = destination.0.join(&name);
    fs::copy(dist.join(name), &app).unwrap();
    let run = Command::new(app)
        .current_dir(&destination.0)
        .env("PATH", "")
        .args(["two words", "", "--literal"])
        .output()
        .unwrap();
    assert!(run.status.success());
    assert_eq!(
        String::from_utf8(run.stdout).unwrap().trim_end(),
        "two words||--literal"
    );
}

#[test]
fn packages_leave_out_dotfiles_that_can_hold_secrets() {
    let p = Project::new();
    p.init();
    let web = p.0.join("app/web");
    fs::create_dir_all(web.join(".git")).unwrap();
    fs::create_dir_all(web.join(".well-known")).unwrap();
    fs::write(web.join(".env"), "TOKEN=secret").unwrap();
    fs::write(web.join(".git/config"), "secret").unwrap();
    fs::write(web.join(".well-known/security.txt"), "public").unwrap();
    p.package("web");
    p.package("mobile");
    for assets in ["web", "mobile/www"] {
        let out = p.0.join("app/.ubi-dist").join(assets);
        assert!(out.join("index.html").is_file());
        assert!(out.join(".well-known/security.txt").is_file());
        assert!(!out.join(".env").exists(), "{assets} ships .env");
        assert!(!out.join(".git").exists(), "{assets} ships .git");
    }
}

#[cfg(windows)]
#[test]
fn standalone_msi_contains_an_installer_database() {
    let p = Project::new();
    fs::write(p.0.join("main.ubi"), "export fn main() int = 42").unwrap();
    let built = p.run(&[
        "package",
        "main.ubi",
        "--target",
        "cli",
        "--standalone",
        "--msi",
        "--app-name",
        "Demo",
    ]);
    assert!(built.status.success(), "{built:?}");
    let msi = fs::read(p.0.join(".ubi-dist/cli/standalone/Demo.msi")).unwrap();
    assert!(msi.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]));
}

#[test]
fn fast_packages_are_only_for_desktop_apps_without_an_installer() {
    let project = Project::new();
    fs::write(project.0.join("main.ubi"), "export fn main() int = 42").unwrap();
    for (args, expected) in [
        (&["--target", "cli", "--standalone"][..], "--fast requires"),
        (&["--target", "server", "--standalone"], "--fast requires"),
        (&["--target", "web"], "--fast requires"),
        (
            &["--target", "desktop", "--msi", "--app-name", "Demo"],
            // Installers are refused earlier on other systems.
            if cfg!(windows) {
                "--fast requires"
            } else {
                "Windows build host"
            },
        ),
        (&["--target", "desktop", "--fast"], "--fast"),
        // A desktop package accepts it and goes on to check the entry.
        (&["--target", "desktop"], "UBI0091"),
    ] {
        let all = [&["package", "main.ubi", "--fast"], args].concat();
        let output = project.run(&all);
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(!output.status.success(), "{all:?}");
        assert!(text.contains(expected), "{all:?}: {text}");
    }
}

#[test]
fn standalone_package_rejects_bad_options_and_non_ui_desktop_entries() {
    let project = Project::new();
    fs::write(project.0.join("main.ubi"), "export fn main() int = 42").unwrap();
    for (target, extra, expected) in [
        ("web", false, "--standalone"),
        ("mobile", false, "--standalone"),
        ("cli", true, "only once"),
        ("desktop", false, "UBI0091"),
    ] {
        let mut args = vec!["package", "main.ubi", "--target", target, "--standalone"];
        if extra {
            args.push("--standalone");
        }
        let result = project.run(&args);
        assert!(!result.status.success());
        let message = String::from_utf8_lossy(&result.stderr);
        assert!(message.contains(expected), "{message}");
        assert!(!project.0.join(".ubi-dist").exists());
    }
    // Desktop packages are native even without the flag.
    let result = project.run(&["package", "main.ubi", "--target", "desktop"]);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("UBI0091"));
}

/// Copy one packaged file away from its project and run it without any tools.
fn relocated(project: &Project, target: &str, name: &str) -> (Project, PathBuf) {
    let name = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    let dist = project
        .0
        .join(format!(".ubi-dist/{target}/standalone/{name}"));
    let destination = Project::new();
    let app = destination.0.join(name);
    fs::copy(dist, &app).unwrap();
    (destination, app)
}

fn request(port: &str, method: &str, body: &str) -> String {
    use std::io::{Read, Write};
    let mut stream = std::net::TcpStream::connect(format!("127.0.0.1:{port}")).unwrap();
    write!(
        stream,
        "{method} /tasks/42 HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    response
}

#[test]
fn standalone_server_runs_from_one_file_and_keeps_its_database() {
    use std::io::{BufRead, BufReader};
    let project = Project::new();
    let made = project.run(&["new", "api", "--template", "api"]);
    assert!(made.status.success(), "{made:?}");
    let api = Project(project.0.join("api"));
    let built = api.run(&["package", "--target", "server", "--standalone"]);
    assert!(built.status.success(), "{built:?}");
    let (home, app) = relocated(&api, "server", "ubi-server");
    for (method, body, status, text) in [
        ("PUT", r#"{"title":"Ship","done":false}"#, "200", ""),
        ("GET", "", "200", "Ship"),
    ] {
        let mut server = Command::new(&app)
            .current_dir(&home.0)
            .env("PATH", "")
            .args(["--port", "0", "--db", "tasks.sqlite", "--shutdown-stdin"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let mut line = String::new();
        BufReader::new(server.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        let port = line
            .trim()
            .trim_end_matches('/')
            .rsplit(':')
            .next()
            .unwrap();
        let response = request(port, method, body);
        drop(server.stdin.take());
        assert!(server.wait().unwrap().success());
        assert!(
            response.starts_with(&format!("HTTP/1.1 {status}")),
            "{response}"
        );
        assert!(response.contains(text), "{response}");
    }
    fs::write(api.0.join("main.ubi"), "export fn main() int = 42").unwrap();
    let rejected = api.run(&["package", "--target", "server", "--standalone"]);
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("serve expects"));
    let flagless = api.run(&["package", "--target", "server"]);
    assert!(String::from_utf8_lossy(&flagless.stderr).contains("requires --standalone"));
}

#[cfg(feature = "native-ui")]
#[test]
fn standalone_desktop_services_run_from_one_file() {
    let project = Project::new();
    for args in [
        &["add", "@ubi/ui"][..],
        &["generate", "counter"],
        &[
            "package",
            "src/counter.ubi",
            "--target",
            "desktop",
            "--standalone",
            "--services",
        ],
    ] {
        let output = project.run(args);
        assert!(output.status.success(), "{args:?}: {output:?}");
    }
    let (home, app) = relocated(&project, "desktop", "ubi-app");
    let run = |args: &[&str]| {
        Command::new(&app)
            .current_dir(&home.0)
            .env("PATH", "")
            .args(args)
            .output()
            .unwrap()
    };
    let checked = run(&["--check"]);
    assert!(checked.status.success(), "{checked:?}");
    assert!(!run(&["--unknown"]).status.success());
    // Every font in the renderer must ship with its notice.
    let notices = String::from_utf8(run(&["--licenses"]).stdout).unwrap();
    let renderer = include_str!("../ubi-ui/crates/ubi-ui-render/src/text.rs");
    let fonts = renderer
        .split('"')
        .filter_map(|part| part.strip_suffix(".ttf")?.rsplit('/').next())
        .collect::<Vec<_>>();
    assert_eq!(fonts.len(), 17);
    for font in fonts {
        let heading = format!("Bundled font: {} ====", font.to_lowercase());
        assert!(notices.contains(&heading), "{font}");
    }
    assert!(notices.contains("SIL OPEN FONT LICENSE"));
    assert!(notices.contains("Rust crates linked into Ubi"));
}

#[test]
fn new_projects_are_named_after_their_folder() {
    let project = Project::new();
    for template in ["universal", "desktop", "cli", "app", "mobile"] {
        let folder = format!("my-{template}");
        let made = project.run(&["new", &folder, "--template", template]);
        assert!(made.status.success(), "{made:?}");
        let manifest = fs::read_to_string(project.0.join(&folder).join("ubi.json")).unwrap();
        let manifest: serde_json::Value = serde_json::from_str(&manifest).unwrap();
        assert_eq!(manifest["name"], folder);
    }
}

#[cfg(feature = "native-ui")]
#[test]
fn standalone_desktop_apps_keep_their_own_data_without_arguments() {
    let project = Project::new();
    assert!(project.run(&["add", "@ubi/ui"]).status.success());
    // The first launch saves the app's name. Later launches fail unless it is still there.
    let source = |name: &str| {
        format!(
            r#"import {{ View, Event }} from "./ubi_modules/@ubi/ui/core.ubi";
import {{ heading }} from "@ubi/ui";
export enum Message {{ None }}
export fn init(store: Storage) -> string effects(storage) {{
    match (storageGet(store, "name")) {{
        Result.Ok(saved) => match (saved) {{
            Option.Some(name) => if name == "{name}" {{ name }} else {{ fail(name) }},
            Option.None => match (storageSet(store, "name", "{name}")) {{
                Result.Ok(_) => "{name}",
                Result.Err(_) => "error"
            }}
        }},
        Result.Err(_) => "error"
    }}
}}
fn fail(name: string) -> string {{ toString(1 / (length(name) - length(name))) }}
export fn update(model: string, event: Event<Message>) -> string {{ model }}
export fn view(model: string) -> View<Message> {{ heading("title", model, 1) }}
"#
        )
    };
    let package = |name: &str, extra: &[&str]| {
        fs::write(project.0.join("main.ubi"), source(name)).unwrap();
        fs::write(
            project.0.join("ubi.json"),
            format!(
                r#"{{"schemaVersion":1,"name":"{name}","entry":"main.ubi","targets":["desktop"]}}"#
            ),
        )
        .unwrap();
        let args = [&["package", "--target", "desktop", "--services"], extra].concat();
        let made = project.run(&args);
        assert!(made.status.success(), "{made:?}");
    };
    let home = Project::new();
    let launch = |app: &PathBuf, args: &[&str]| {
        Command::new(app)
            .current_dir(app.parent().unwrap())
            .env("LOCALAPPDATA", &home.0)
            .env("HOME", &home.0)
            .env("XDG_DATA_HOME", &home.0)
            .arg("--check")
            .args(args)
            .output()
            .unwrap()
    };
    let data = if cfg!(target_os = "macos") {
        home.0.join("Library/Application Support")
    } else {
        home.0.clone()
    };
    let file = |name: &str| data.join("ubi-apps").join(name).join("data.sqlite");

    package("notes", &[]);
    let (_notes, notes) = relocated(&project, "desktop", "ubi-app");
    // The CLI contains this setting once as data. The app also has it in its manifest.
    if cfg!(windows) {
        let manifests = |path: &std::path::Path| {
            let text = b">detached</consoleAllocationPolicy>";
            let bytes = fs::read(path).unwrap();
            bytes.windows(text.len()).filter(|b| b == text).count()
        };
        let cli = manifests(env!("CARGO_BIN_EXE_ubi").as_ref());
        assert_eq!(manifests(&notes), cli + 1);
    }
    package("budget", &["--app-name", "My Budget"]);
    let (_budget, budget) = relocated(&project, "desktop", "My Budget");
    // Each app finds its own value again on the second launch.
    for app in [&notes, &budget, &notes, &budget] {
        let started = launch(app, &[]);
        assert!(started.status.success(), "{started:?}");
    }
    assert!(file("notes").is_file());
    assert!(file("My Budget").is_file());
    assert!(!file("budget").exists());

    // --db still wins, so sharing one file on purpose reaches the other app's value.
    let shared = file("notes").display().to_string();
    assert!(!launch(&budget, &["--db", &shared]).status.success());

    // Starters from 0.4 all have the same name, so their apps must not share a file.
    package("ubi-desktop", &[]);
    let (_old, old) = relocated(&project, "desktop", "ubi-app");
    let refused = launch(&old, &[]);
    assert!(!refused.status.success());
    let message = String::from_utf8_lossy(&refused.stderr);
    assert!(message.contains("--app-name"), "{message}");
    assert!(!file("ubi-desktop").exists());
}

#[test]
fn web_package_rewrites_imports_in_every_script_and_leaves_data_alone() {
    let p = Project::new();
    let write = |name: &str, text: &str| {
        let path = p.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    write("main.ubi", "export fn main() -> int { 42 }\n");
    write(
        "web/index.html",
        "<script type=\"module\" src=\"./app.js\"></script>",
    );
    write("web/style.css", "");
    write("web/storage.js", "");
    write(
        "web/app.js",
        "import './helper.js';\nawait import('./nested/deep/lazy.mjs');\nconsole.log('/__ubi/modules/main.mjs');\n",
    );
    write(
        "web/helper.js",
        "import { main } from \"/__ubi/modules/main.mjs\";\nconsole.log('helper', main());\n",
    );
    write(
        "web/nested/deep/lazy.mjs",
        "const { main } = await import('/__ubi/modules/main.mjs');\nconsole.log('lazy', main());\n",
    );
    let packaged = p.run(&["package", "main.ubi", "--target", "web"]);
    assert!(
        packaged.status.success(),
        "{}",
        String::from_utf8_lossy(&packaged.stderr)
    );
    let web = p.0.join(".ubi-dist/web");
    fs::write(web.join("package.json"), "{\"type\":\"module\"}").unwrap();
    let ran = Command::new("node")
        .arg(web.join("app.js"))
        .output()
        .unwrap();
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&ran.stdout).replace("\r\n", "\n"),
        "helper 42\nlazy 42\n/__ubi/modules/main.mjs\n"
    );
}

fn package_web(root: &std::path::Path, entry: &str, out: &std::path::Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ubi"))
        .args(["package", entry, "--target", "web", "--root"])
        .arg(root)
        .arg("--out-dir")
        .arg(out)
        .output()
        .unwrap()
}

#[cfg(unix)]
#[test]
fn packaging_refuses_a_linked_output_folder() {
    let p = Project::new();
    let base = fs::canonicalize(&p.0).unwrap();
    fs::create_dir(base.join("elsewhere")).unwrap();
    std::os::unix::fs::symlink(base.join("elsewhere"), base.join("dist")).unwrap();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("ubi-ui");
    for out in ["dist", "dist/web"] {
        let packaged = package_web(&root, "examples/tasks.ubi", &base.join(out));
        assert!(!packaged.status.success());
        assert!(String::from_utf8_lossy(&packaged.stderr).contains("package refuses symlink"));
    }
    assert_eq!(fs::read_dir(base.join("elsewhere")).unwrap().count(), 0);
}

#[test]
fn pure_ui_packages_for_the_web_without_host_files() {
    let p = Project::new();
    let out = p.0.join("dist");
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("ubi-ui");
    let packaged = package_web(&root, "examples/tasks.ubi", &out);
    assert!(
        packaged.status.success(),
        "{}",
        String::from_utf8_lossy(&packaged.stderr)
    );
    // ubi-ui/web has files but no index.html, so say that they are left out.
    assert!(String::from_utf8_lossy(&packaged.stderr).contains("built-in UI host"));
    let read = |name: &str| fs::read_to_string(out.join(name)).unwrap();
    let html = read("index.html");
    assert!(html.contains("<title>tasks</title>"));
    for name in ["index.html", "app.js", "style.css", "ui/renderer.mjs"] {
        assert!(!read(name).contains("/__ubi/"), "{name}");
    }
    assert!(out.join("ui/LUCIDE-LICENSE.txt").is_file());
    assert!(!out.join("README.md").exists());
    fs::write(out.join("package.json"), "{\"type\":\"module\"}").unwrap();
    fs::write(
        out.join("check.mjs"),
        r#"
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
// Every reference must stay inside the package and exist.
const seen = new Set();
const visit = file => {
  if (seen.has(file)) return;
  seen.add(file);
  const text = fs.readFileSync(file, 'utf8');
  const pattern = file.endsWith('.html') ? /(?:src|href)="([^"]+)"/g : /^\s*(?:import\s*|(?:import|export)\b[^'";=]*?\bfrom\s*)["']([^"']+)["']/gm;
  if (!/\.(html|js|mjs)$/.test(file)) return;
  for (const [, url] of text.matchAll(pattern)) {
    if (url.startsWith('data:')) continue;
    assert.match(url, /^\.\.?\//, `${file}: ${url}`);
    const next = path.resolve(path.dirname(file), url);
    assert(next.startsWith(path.resolve('.') + path.sep), next);
    visit(next);
  }
};
visit(path.resolve('index.html'));
const names = [...seen].map(file => path.relative('.', file).replaceAll('\\', '/'));
for (const name of ['app.js', 'ui/codec.mjs', 'ui/overlays.mjs', 'modules/examples/tasks.mjs']) assert(names.includes(name), name);
await import('./ui/renderer.mjs');
const app = await import('./modules/examples/tasks.mjs');
assert.equal(app.init().tasks.length, 0);
"#,
    )
    .unwrap();
    let checked = Command::new("node")
        .current_dir(&out)
        .arg("check.mjs")
        .output()
        .unwrap();
    assert!(
        checked.status.success(),
        "{}",
        String::from_utf8_lossy(&checked.stderr)
    );
}

#[test]
fn web_package_reports_incomplete_hosts_and_entries_without_a_ui() {
    let p = Project::new();
    let root = p.0.join("app");
    fs::create_dir(&root).unwrap();
    let out = root.join(".ubi-dist/web");
    let fails = |entry: &str, expected: &[&str]| {
        let result = package_web(&root, entry, &out);
        let error = String::from_utf8_lossy(&result.stderr).into_owned();
        assert!(!result.status.success());
        for text in expected {
            assert!(error.contains(text), "{text}: {error}");
        }
        assert!(!out.exists());
    };
    fs::write(root.join("plain.ubi"), "export fn main() int = 42\n").unwrap();
    // The host check covers signatures. The tasks test packages a full view.
    fs::write(
        root.join("counter.ubi"),
        "export fn init() int = 0\nexport fn view(n: int) int = n\nexport fn update(n: int, by: int) int = n + by\n",
    )
    .unwrap();
    fs::write(
        root.join("ubi.json"),
        r#"{"schemaVersion":1,"name":"Fish & <Chips>","entry":"counter.ubi","targets":["web"]}"#,
    )
    .unwrap();
    fails("plain.ubi", &["pure UI export init", "web/index.html"]);

    // Any one host file means a custom host was intended.
    fs::create_dir(root.join("web")).unwrap();
    fs::write(root.join("web/app.js"), "").unwrap();
    fails(
        "counter.ubi",
        &["web/index.html, web/style.css, web/storage.js"],
    );
    fs::write(root.join("web/index.html"), "custom").unwrap();
    fails("counter.ubi", &["web/style.css, web/storage.js"]);
    fs::write(root.join("web/style.css"), "").unwrap();
    fs::write(root.join("web/storage.js"), "").unwrap();
    assert!(package_web(&root, "counter.ubi", &out).status.success());
    assert_eq!(
        fs::read_to_string(out.join("index.html")).unwrap(),
        "custom"
    );
    assert!(!out.join("ui").exists());

    fs::remove_dir_all(root.join("web")).unwrap();
    fs::remove_dir_all(&out).unwrap();
    let packaged = package_web(&root, "counter.ubi", &out);
    assert!(
        packaged.status.success(),
        "{}",
        String::from_utf8_lossy(&packaged.stderr)
    );
    assert!(fs::read_to_string(out.join("index.html"))
        .unwrap()
        .contains("<title>Fish &amp; &lt;Chips&gt;</title>"));
}

#[test]
fn static_sites_can_leave_out_modules_and_check_links() {
    let project = Project::new();
    assert!(project.run(&["add", "@ubi/web"]).status.success());
    let site = |scripts: &str, href: &str| {
        format!(
            r##"import {{ Site, Page, Element, page, el, attr, text }} from "@ubi/web";
export fn site() -> Site {{
    Site {{ origin: "", language: "en", head: [], pages: [Page {{ ...page("/", "Home", "Example"), scripts: [{scripts}] }}] }}
}}
export fn view(path: string) -> List<Element> {{
    [el("a", [attr("href", "{href}")], [text("See \"modules/main.mjs\"")]), el("h2", [attr("id", "team")], [])]
}}
"##
        )
    };
    let package = |out: &str, options: &[&str]| {
        let mut arguments = vec!["package", "main.ubi", "--target", "web", "--out-dir", out];
        arguments.extend(options);
        project.run(&arguments)
    };
    let out = |name: &str| project.0.join(name);
    let write = |name: &str, text: &str| fs::write(out(name), text).unwrap();
    fs::create_dir(out("web")).unwrap();

    write("main.ubi", &site("", "#missing"));
    write("web/logo.svg", "<svg/>");
    assert!(package("plain", &[]).status.success());
    assert!(out("plain/modules/main.mjs").exists());
    let made = package("static", &["--static"]);
    assert!(made.status.success(), "{made:?}");
    assert!(out("static/index.html").exists() && out("static/logo.svg").exists());
    assert!(!out("static/modules").exists());

    let broken = package("broken", &["--check-links"]);
    assert!(!broken.status.success() && !out("broken").exists());
    let error = String::from_utf8_lossy(&broken.stderr).into_owned();
    assert!(
        error.contains("/: no element has the ID for #missing"),
        "{error}"
    );
    write("main.ubi", &site("", "#team"));
    let both = package("both", &["--check-links", "--static"]);
    assert!(both.status.success(), "{both:?}");

    for (scripts, asset) in [
        (r#""/modules/main.mjs""#, ""),
        (r##""/modules/main.mjs#v1""##, ""),
        (
            r#""/app.js""#,
            "import { site } from '/__ubi/modules/main.mjs';\n",
        ),
    ] {
        write("main.ubi", &site(scripts, "#team"));
        write("web/app.js", asset);
        let refused = package("refused", &["--static"]);
        let error = String::from_utf8_lossy(&refused.stderr).into_owned();
        assert!(
            !refused.status.success() && error.contains("modules/main.mjs"),
            "{error}"
        );
        assert!(!out("refused").exists());
    }

    let other = project.run(&["package", "main.ubi", "--target", "cli", "--static"]);
    assert!(String::from_utf8_lossy(&other.stderr).contains("--target web"));
}
