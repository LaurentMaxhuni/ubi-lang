use std::collections::BTreeMap;
use ubi_lang::{Compiler, DeclarationSummary, Runtime};

use crate::website_html::{Element, Site};

pub(crate) struct Website {
    runtime: Runtime,
    entry: String,
    site: Site,
    metadata: BTreeMap<String, Vec<u8>>,
    routes: BTreeMap<String, usize>,
    outputs: BTreeMap<String, String>,
}

impl Website {
    pub(crate) fn load(compiler: &Compiler, entry: &str) -> Result<Option<Self>, String> {
        if !compiler.contains_source("ubi_modules/@ubi/web/lib.ubi") {
            return Ok(None);
        }
        let inspection = compiler
            .inspect()
            .map_err(|_| "cannot inspect website exports")?;
        let module = inspection
            .modules
            .iter()
            .find(|m| m.id == entry)
            .ok_or("missing website entry")?;
        let signature = |name: &str, args: &[&str], result: &str| {
            module.exports.iter().any(|e| {
                e.name == name
                    && e.type_parameters.is_empty()
                    && matches!(&e.declaration, DeclarationSummary::Function {
                    parameters, return_type, asynchronous: false, effects
                } if effects.is_empty() && return_type == result &&
                    parameters.iter().map(|p| p.ty.as_str()).eq(args.iter().copied()))
            })
        };
        if !signature("site", &[], "ubi_modules/@ubi/web/lib.ubi::Site") {
            return Ok(None);
        }
        if !signature(
            "view",
            &["string"],
            "List<ubi_modules/@ubi/web/lib.ubi::Element>",
        ) {
            return Err(
                "expected export fn view(path: string) List<Element> using @ubi/web".into(),
            );
        }

        let runtime = compiler
            .runtime()
            .map_err(|_| "cannot build website runtime")?
            .with_step_limit(10_000_000);
        let value = runtime
            .invoke(entry, "site", &[])
            .map_err(|e| format!("site(): {e}"))?;
        let site: Site =
            serde_json::from_value(value).map_err(|e| format!("invalid site(): {e}"))?;
        site.validate()?;
        let mut routes = BTreeMap::new();
        let mut outputs = BTreeMap::new();
        let metadata = site.metadata();
        for name in metadata.keys() {
            check_output(&mut outputs, name, name)?;
        }
        for (index, page) in site.pages.iter().enumerate() {
            let name = output_name(&page.path)?;
            check_output(&mut outputs, &name, &page.path)?;
            routes.insert(page.path.clone(), index);
        }
        Ok(Some(Self {
            runtime,
            entry: entry.into(),
            site,
            metadata,
            routes,
            outputs,
        }))
    }

    pub(crate) fn check_asset(&mut self, name: &str) -> Result<(), String> {
        if !self.metadata.contains_key(name) {
            check_output(&mut self.outputs, name, name)?;
        }
        Ok(())
    }

    pub(crate) fn metadata(&self, name: &str) -> Option<&[u8]> {
        self.metadata.get(name).map(Vec::as_slice)
    }

    fn elements(&self, path: &str) -> Result<Vec<Element>, String> {
        let value = self
            .runtime
            .invoke(&self.entry, "view", &[path.into()])
            .map_err(|e| format!("{path}: {e}"))?;
        serde_json::from_value(value).map_err(|e| format!("{path}: invalid view: {e}"))
    }

    /// Finds links to IDs that no element on the page has, and repeated IDs.
    pub(crate) fn check_links(&self) -> Result<(), String> {
        let mut problems = Vec::new();
        for (path, &index) in &self.routes {
            let elements = self.elements(path)?;
            for problem in self.site.pages[index].link_problems(&elements) {
                problems.push(format!("{path}: {problem}"));
            }
        }
        if problems.is_empty() {
            return Ok(());
        }
        Err(format!("broken page links\n{}", problems.join("\n")))
    }

    pub(crate) fn render(&self, path: &str) -> Result<Option<String>, String> {
        let Some(&index) = self.routes.get(path) else {
            return Ok(None);
        };
        let elements = self.elements(path)?;
        self.site
            .render(&self.site.pages[index], elements)
            .map(Some)
            .map_err(|e| format!("{path}: {e}"))
    }

    pub(crate) fn files(&self) -> Result<BTreeMap<String, Vec<u8>>, String> {
        let mut files = self.metadata.clone();
        for path in self.routes.keys() {
            let html = self.render(path)?.expect("registered page");
            files.insert(output_name(path)?, html.into_bytes());
        }
        Ok(files)
    }
}

fn output_name(path: &str) -> Result<String, String> {
    let Some(rest) = path.strip_prefix('/') else {
        return Err(format!("invalid page path: {path}"));
    };
    let name = if path.ends_with('/') {
        format!("{rest}index.html")
    } else {
        rest.to_owned()
    };
    if !name.ends_with(".html")
        || name.contains(['?', '#', '%', '\\', ':'])
        || name.chars().any(char::is_control)
        || name.split('/').any(|s| s.is_empty() || s.starts_with('.'))
        || matches!(
            name.split('/')
                .next()
                .unwrap()
                .to_ascii_lowercase()
                .as_str(),
            "__ubi" | "modules"
        )
    {
        return Err(format!("invalid page path: {path}"));
    }
    Ok(name)
}

// Compare full names and their ancestors in either insertion order.
fn check_output(
    outputs: &mut BTreeMap<String, String>,
    name: &str,
    source: &str,
) -> Result<(), String> {
    let key = name.to_lowercase();
    let prefix = format!("{key}/");
    let conflict = outputs
        .get(&key)
        .or_else(|| {
            key.match_indices('/')
                .find_map(|(i, _)| outputs.get(&key[..i]))
        })
        .or_else(|| {
            outputs
                .range(prefix.clone()..)
                .next()
                .filter(|(k, _)| k.starts_with(&prefix))
                .map(|(_, v)| v)
        });
    if let Some(other) = conflict {
        return Err(format!("website output conflict: {other} and {source}"));
    }
    outputs.insert(key, source.to_owned());
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    const EXAMPLE: &str = r#"
import { Site, Page, Element, page, el, attr, text } from "@ubi/web";

export fn site() Site {
    Site {
        origin: "https://example.com",
        language: "en",
        head: [el("link", [attr("rel", "stylesheet"), attr("href", "/style.css")], [])],
        pages: [
            page("/", "Home", "What this site is about."),
            Page { ...page("/about.html", "About", "Who we are."), scripts: ["/about.js"] }
        ]
    }
}

export fn view(path: string) List<Element> {
    if (path == "/about.html") { [el("main", [], [text("About us")])] }
    else { [el("main", [], [text("Hello")])] }
}
"#;

    fn load(source: &str) -> Result<Website, String> {
        let mut compiler = Compiler::new();
        compiler
            .add_source(
                "ubi_modules/@ubi/web/lib.ubi",
                include_str!("../std/web/lib.ubi"),
            )
            .unwrap();
        compiler.add_source("main.ubi", source).unwrap();
        assert!(compiler.inspect().is_ok(), "{:?}", compiler.inspect().err());
        Website::load(&compiler, "main.ubi")?.ok_or("website not recognized".into())
    }

    pub(crate) fn example(from: &str, to: &str) -> Result<Website, String> {
        assert!(EXAMPLE.contains(from));
        load(&EXAMPLE.replace(from, to))
    }

    #[test]
    fn routes() {
        for (path, name) in [
            ("/", "index.html"),
            ("/about.html", "about.html"),
            ("/about/", "about/index.html"),
        ] {
            assert_eq!(output_name(path).unwrap(), name);
        }
        for path in [
            "about.html",
            "/a//b.html",
            "/../a.html",
            "/.x.html",
            "/a?b.html",
            "/a#b.html",
            "/a%2fb.html",
            "/__ubi/a.html",
            "/modules/a.html",
            "/about",
            "/a\\b.html",
            "//",
            "/a//",
        ] {
            assert!(output_name(path).is_err(), "{path}");
        }
    }

    #[test]
    fn conflicting_routes_name_both_paths() {
        for (a, b) in [
            ("/", "/index.html"),
            ("/a.html", "/a.html"),
            ("/A.html", "/a.html"),
            ("/a.html/", "/a.html"),
            ("/a.html", "/A.html/b.html"),
        ] {
            let err = load(
                &EXAMPLE
                    .replace("\"/\"", &format!("\"{a}\""))
                    .replace("/about.html", b),
            )
            .err()
            .unwrap();
            assert!(
                err.contains(a) && err.contains(b) && err.contains("conflict"),
                "{err}"
            );
        }
    }

    #[test]
    fn renders_example() {
        let site = load(EXAMPLE).unwrap();
        let files = site.files().unwrap();
        assert_eq!(files.len(), 4);
        let home = site.render("/").unwrap().unwrap();
        assert_eq!(home.as_bytes(), files["index.html"]);
        assert!(home.starts_with("<!doctype html>"));
        assert!(home.contains("<main>Hello</main>"));
        let about = site.render("/about.html").unwrap().unwrap();
        assert!(about.contains("<main>About us</main>"));
        assert!(about.contains(r#"<script type="module" src="/about.js"></script>"#));
        assert_eq!(site.render("/index.html").unwrap(), None);
        assert_eq!(site.render("/missing").unwrap(), None);
    }

    #[test]
    fn requires_correct_view() {
        let (site, _) = EXAMPLE.split_once("export fn view").unwrap();
        for view in [
            "",
            "export fn view() List<Element> { [] }",
            "export fn view(path: int) List<Element> { [] }",
            "export fn view(path: string) string { path }",
            "fn view(path: string) List<Element> { [] }",
        ] {
            let err = load(&format!("{site}{view}")).err().unwrap();
            assert!(err.contains("view(path: string) List<Element>"), "{err}");
        }
    }

    #[test]
    fn limits_name_page() {
        let mut nested = "let e0 = text(path);".to_owned();
        for i in 1..=17 {
            nested += &format!("let e{i} = el(\"div\", [], [e{}]);", i - 1);
        }
        for (body, expected) in [
            (
                "while (true) {} []".to_owned(),
                "Work limit reached (10000000 steps)",
            ),
            (format!("{nested} [e17]"), "limit 32"),
        ] {
            let (site, _) = EXAMPLE.split_once("export fn view").unwrap();
            let site = load(&format!(
                "{site}export fn view(path: string) List<Element> {{ {body} }}"
            ))
            .unwrap();
            let err = site.render("/about.html").unwrap_err();
            assert!(
                err.contains("/about.html") && err.contains(expected),
                "{err}"
            );
        }
    }

    #[test]
    fn link_check_reports_missing_and_repeated_ids() {
        let check = |body: &str| {
            let (site, _) = EXAMPLE.split_once("export fn view").unwrap();
            load(&format!(
                "{site}export fn view(path: string) List<Element> {{ if (path != \"/\") {{ return []; }}; {body} }}"
            ))
            .unwrap()
            .check_links()
        };
        let link = |href: &str| format!("el(\"a\", [attr(\"href\", \"{href}\")], [])");
        let target = |id: &str| format!("el(\"p\", [attr(\"id\", \"{id}\")], [])");
        for (href, id) in [
            ("#team", "team"),
            ("/#team", "team"),
            ("#caf%C3%A9", "café"),
            ("#50%25", "50%"),
            ("#a%20b", "a%20b"),
            ("#", "x"),
            ("#Top", "x"),
            ("#:~:text=hi", "x"),
            ("/about.html#elsewhere", "x"),
            ("https://example.org/#x", "y"),
        ] {
            let body = format!("[el(\"div\", [], [{}]), {}]", link(href), target(id));
            assert_eq!(check(&body), Ok(()), "{href}");
        }
        let error = check(&format!("[{}]", link("#missing"))).unwrap_err();
        assert!(
            error.contains("/: no element has the ID for #missing"),
            "{error}"
        );
        let error = check(&format!("[{}, {}]", target("a"), target("a"))).unwrap_err();
        assert!(error.contains("/: ID a is used 2 times"), "{error}");
    }

    #[test]
    fn metadata_cannot_be_a_directory() {
        let err = example("/about.html", "/robots.txt/").err().unwrap();
        assert!(err.contains("robots.txt") && err.contains("/robots.txt/"));
    }
}
