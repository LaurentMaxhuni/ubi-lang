use std::collections::BTreeMap;
use std::fmt::Write;

use percent_encoding::{utf8_percent_encode, CONTROLS};
use serde::Deserialize;

#[derive(Deserialize)]
pub(crate) struct Site {
    origin: String,
    language: String,
    head: Vec<Element>,
    pub(crate) pages: Vec<Page>,
}

#[derive(Deserialize)]
pub(crate) struct Page {
    pub(crate) path: String,
    title: String,
    description: String,
    head: Vec<Element>,
    body: Vec<Attribute>,
    scripts: Vec<String>,
}

#[derive(Deserialize)]
pub(crate) struct Element {
    tag: String,
    attributes: Vec<Attribute>,
    children: Vec<Element>,
    content: String,
}

#[derive(Deserialize)]
struct Attribute {
    name: String,
    value: String,
}

impl Page {
    /// Links are checked within their own page only.
    pub(crate) fn link_problems(&self, elements: &[Element]) -> Vec<String> {
        let mut ids: BTreeMap<&str, usize> = BTreeMap::new();
        let mut fragments = Vec::new();
        let mut pending: Vec<&Element> = elements.iter().rev().collect();
        for attribute in &self.body {
            if attribute.name.eq_ignore_ascii_case("id") {
                *ids.entry(&attribute.value).or_default() += 1;
            }
        }
        while let Some(element) = pending.pop() {
            let link = ["a", "area"]
                .iter()
                .any(|tag| element.tag.eq_ignore_ascii_case(tag));
            for Attribute { name, value } in &element.attributes {
                if name.eq_ignore_ascii_case("id") {
                    *ids.entry(value).or_default() += 1;
                } else if link && name.eq_ignore_ascii_case("href") {
                    if let Some((page, fragment)) = value.trim().split_once('#') {
                        if page.is_empty() || page == self.path {
                            fragments.push(fragment);
                        }
                    }
                }
            }
            pending.extend(element.children.iter().rev());
        }
        let mut problems: Vec<_> = ids
            .iter()
            .filter(|(_, count)| **count > 1)
            .map(|(id, count)| format!("ID {id} is used {count} times"))
            .collect();
        for fragment in fragments {
            // Text fragments name words, not an ID.
            let id = fragment.split(":~:").next().unwrap_or_default();
            let decoded = percent_encoding::percent_decode_str(id).decode_utf8_lossy();
            if !id.is_empty()
                && !decoded.eq_ignore_ascii_case("top")
                && !ids.contains_key(id)
                && !ids.contains_key(decoded.as_ref())
            {
                problems.push(format!("no element has the ID for #{fragment}"));
            }
        }
        problems
    }
}

impl Site {
    pub(crate) fn validate(&self) -> Result<(), String> {
        if self.language.trim().is_empty() {
            return Err("site language cannot be empty".into());
        }
        if !self.origin.is_empty() && !valid_origin(&self.origin) {
            return Err("expected an http or https origin without a path".into());
        }
        Ok(())
    }

    fn address(&self, page: &Page) -> String {
        const PATH: &percent_encoding::AsciiSet = &CONTROLS
            .add(b' ')
            .add(b'"')
            .add(b'<')
            .add(b'>')
            .add(b'`')
            .add(b'{')
            .add(b'}');
        escaped(&format!(
            "{}{}",
            self.origin,
            utf8_percent_encode(&page.path, PATH)
        ))
    }

    pub(crate) fn metadata(&self) -> BTreeMap<String, Vec<u8>> {
        if self.origin.is_empty() {
            return BTreeMap::new();
        }
        let mut xml = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n");
        for page in &self.pages {
            writeln!(xml, "<url><loc>{}</loc></url>", self.address(page)).unwrap();
        }
        xml.push_str("</urlset>\n");
        let robots = format!(
            "User-agent: *\nAllow: /\nSitemap: {}/sitemap.xml\n",
            self.origin
        );
        BTreeMap::from([
            ("sitemap.xml".into(), xml.into_bytes()),
            ("robots.txt".into(), robots.into_bytes()),
        ])
    }

    pub(crate) fn render(&self, page: &Page, elements: Vec<Element>) -> Result<String, String> {
        let title = escaped(&page.title);
        let description = escaped(&page.description);
        let mut out = format!(
            r#"<!doctype html>
<html lang="{}"><head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<meta name="description" content="{description}">
"#,
            escaped(&self.language)
        );
        let address = self.address(page);
        if !self.origin.is_empty() {
            writeln!(out, r#"<link rel="canonical" href="{address}">"#).unwrap();
        }
        writeln!(out, r#"<meta property="og:title" content="{title}">"#).unwrap();
        writeln!(
            out,
            r#"<meta property="og:description" content="{description}">"#
        )
        .unwrap();
        if !self.origin.is_empty() {
            writeln!(out, r#"<meta property="og:url" content="{address}">"#).unwrap();
        }
        out.push_str("<meta property=\"og:type\" content=\"website\">\n");
        render_elements(&mut out, &self.head)?;
        render_elements(&mut out, &page.head)?;
        for src in &page.scripts {
            check_url(src)?;
            write!(
                out,
                r#"<script type="module" src="{}"></script>"#,
                escaped(src)
            )
            .unwrap();
        }
        out.push_str("</head><body");
        attributes(&mut out, &page.body)?;
        out.push('>');
        render_elements(&mut out, &elements)?;
        out.push_str("</body></html>\n");
        Ok(out)
    }
}

fn valid_origin(value: &str) -> bool {
    let Some((scheme, host)) = value.split_once("://") else {
        return false;
    };
    if !matches!(scheme.to_ascii_lowercase().as_str(), "http" | "https")
        || host.contains(['@', '%'])
    {
        return false;
    }
    let Ok(authority) = host.parse::<axum::http::uri::Authority>() else {
        return false;
    };
    let name = authority.host();
    !name.is_empty() && (name == host || authority.port_u16().is_some())
}

pub(crate) fn escaped(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn check_url(value: &str) -> Result<(), String> {
    let normalized: String = value
        .trim_start_matches(|c: char| c <= ' ')
        .chars()
        .filter(|c| !matches!(c, '\n' | '\r' | '\t'))
        .take(11)
        .collect();
    if normalized.eq_ignore_ascii_case("javascript:") {
        return Err("javascript: URL is not allowed".into());
    }
    Ok(())
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b':' | b'.'))
}

fn attributes(out: &mut String, attrs: &[Attribute]) -> Result<(), String> {
    let mut names = std::collections::BTreeSet::new();
    for Attribute { name, value } in attrs {
        let lower = name.to_ascii_lowercase();
        if !valid_name(name) || lower.starts_with("on") || lower == "srcdoc" {
            return Err(format!("invalid attribute: {name}"));
        }
        if matches!(
            lower.as_str(),
            "href"
                | "xlink:href"
                | "src"
                | "action"
                | "formaction"
                | "data"
                | "poster"
                | "cite"
                | "background"
                | "longdesc"
                | "usemap"
                | "manifest"
                | "srcset"
                | "ping"
        ) {
            check_url(value)?;
        }
        if !names.insert(lower) {
            return Err(format!("duplicate attribute: {name}"));
        }
        write!(out, r#" {name}="{}""#, escaped(value)).unwrap();
    }
    Ok(())
}

fn render_elements(out: &mut String, elements: &[Element]) -> Result<(), String> {
    for element in elements {
        let tag = &element.tag;
        if tag.is_empty() {
            if !element.attributes.is_empty() || !element.children.is_empty() {
                return Err("text cannot have attributes or children".into());
            }
            out.push_str(&escaped(&element.content));
            continue;
        }
        let lower = tag.to_ascii_lowercase();
        if !valid_name(tag)
            || !tag.as_bytes()[0].is_ascii_alphabetic()
            || lower == "style"
            || !element.content.is_empty()
        {
            return Err(format!("invalid element: {tag}"));
        }
        let void = matches!(
            lower.as_str(),
            "area"
                | "base"
                | "br"
                | "col"
                | "embed"
                | "hr"
                | "img"
                | "input"
                | "link"
                | "meta"
                | "param"
                | "source"
                | "track"
                | "wbr"
        );
        if (void || lower == "script") && !element.children.is_empty() {
            return Err(format!("{tag} cannot have children"));
        }
        if lower == "script"
            && !element
                .attributes
                .iter()
                .any(|a| a.name.eq_ignore_ascii_case("src") && !a.value.trim().is_empty())
        {
            return Err("script requires src".into());
        }
        write!(out, "<{tag}").unwrap();
        attributes(out, &element.attributes)?;
        out.push('>');
        // HTML parsers drop one line break directly after these start tags.
        if matches!(lower.as_str(), "pre" | "textarea" | "listing") {
            out.push('\n');
        }
        if !void {
            render_elements(out, &element.children)?;
            write!(out, "</{tag}>").unwrap();
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::website::tests::example;

    #[test]
    fn rejects_unsafe_markup() {
        for node in [
            r#"el("a href=x", [], [])"#,
            r#"el("a", [attr("a b", "")], [])"#,
            r#"el("a", [attr("id", ""), attr("ID", "")], [])"#,
            r#"el("a", [attr("onClick", "")], [])"#,
            r#"el("iframe", [attr("srcDoc", "")], [])"#,
            r#"el("a", [attr("href", "  JaVaScRiPt:alert()")], [])"#,
            r#"el("use", [attr("xlink:href", "JaVa\tScRi\nPt:test")], [])"#,
            r#"el("style", [], [])"#,
            r#"el("script", [], [])"#,
            r#"el("script", [attr("src", "x")], [text("unsafe")])"#,
            r#"el("br", [], [text("x")])"#,
            r#"el("", [attr("id", "x")], [])"#,
            r#"el("", [], [text("x")])"#,
            r#"Element { ...text("x"), tag: "div" }"#,
        ] {
            let err = example(r#"text("About us")"#, node)
                .unwrap()
                .render("/about.html")
                .unwrap_err();
            assert!(err.contains("/about.html"), "{node}: {err}");
        }
        let err = example("/about.js", "javascript:alert()")
            .and_then(|s| s.files())
            .unwrap_err();
        assert!(err.contains("/about.html"), "{err}");
    }

    #[test]
    fn escapes_and_preserves_names() {
        let html = example(
            r#"text("Hello")"#,
            r#"el("svg", [attr("viewBox", "\"<&")], []), el("br", [], []), text("a < b & \"c\"")"#,
        )
        .unwrap()
        .render("/")
        .unwrap()
        .unwrap();
        assert!(
            html.contains(
                r#"<svg viewBox="&quot;&lt;&amp;"></svg><br>a &lt; b &amp; &quot;c&quot;"#
            ),
            "{html}"
        );
        let html = example("Home", "</title><script>")
            .unwrap()
            .render("/")
            .unwrap()
            .unwrap();
        assert!(html.contains("<title>&lt;/title&gt;&lt;script&gt;</title>"));
        assert!(!html.contains("</title><script>"));
    }

    #[test]
    fn keeps_leading_line_breaks_in_code() {
        let node = r#"el("pre", [], [el("code", [], [text("\nlet a")])]), el("textarea", [], [text("\nb")])"#;
        let html = example(r#"text("Hello")"#, node)
            .unwrap()
            .render("/")
            .unwrap()
            .unwrap();
        assert!(html.contains("<pre>\n<code>\nlet a</code></pre>"), "{html}");
        assert!(html.contains("<textarea>\n\nb</textarea>"), "{html}");
    }

    #[test]
    fn canonical_links_and_sitemap() {
        let files = example("/about.html", "/café&tea.html")
            .unwrap()
            .files()
            .unwrap();
        let html = std::str::from_utf8(&files["café&tea.html"]).unwrap();
        let url = "https://example.com/caf%C3%A9&amp;tea.html";
        assert!(
            html.contains(&format!(r#"rel="canonical" href="{url}""#)),
            "{html}"
        );
        assert!(std::str::from_utf8(&files["sitemap.xml"])
            .unwrap()
            .contains(&format!("<loc>{url}</loc>")));
        let files = example("https://example.com", "").unwrap().files().unwrap();
        assert_eq!(files.len(), 2);
        let home = std::str::from_utf8(&files["index.html"]).unwrap();
        assert!(!home.contains("canonical") && !home.contains("og:url"));
    }

    #[test]
    fn rejects_invalid_site_settings() {
        for origin in [
            "ftp://example.com",
            "https://example.com/path",
            "https://",
            "http://user@host",
            "http://host?x",
            "http://host:70000",
            "https://a b",
        ] {
            let err = example("https://example.com", origin).err().unwrap();
            assert!(err.contains("origin"), "{err}");
        }
        assert!(example(r#""en""#, r#""""#)
            .err()
            .unwrap()
            .contains("language"));
    }
}
