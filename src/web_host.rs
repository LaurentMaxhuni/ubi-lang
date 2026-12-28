//! The browser host for pure Ubi UIs, shared by `ubi dev` and `ubi package`.
use std::collections::BTreeMap;

/// Renderer files, served from `/__ubi/ui/` in development and `ui/` in packages.
const RUNTIME: &[(&str, &str)] = &[
    ("renderer.css", include_str!("../ubi-ui/web/renderer.css")),
    ("codec.mjs", include_str!("../examples/ui/web/codec.mjs")),
    ("renderer.mjs", include_str!("../ubi-ui/web/renderer.mjs")),
    ("effects.mjs", include_str!("../ubi-ui/web/effects.mjs")),
    ("sculpture.mjs", include_str!("../ubi-ui/web/sculpture.mjs")),
    ("icons.mjs", include_str!("../ubi-ui/web/icons.mjs")),
    ("motion.mjs", include_str!("../ubi-ui/web/motion.mjs")),
    ("overlays.mjs", include_str!("../ubi-ui/web/overlays.mjs")),
    (
        "presentation.mjs",
        include_str!("../ubi-ui/web/presentation.mjs"),
    ),
    ("validate.mjs", include_str!("../ubi-ui/web/validate.mjs")),
];

pub(crate) fn runtime(name: &str) -> Option<&'static str> {
    RUNTIME
        .iter()
        .find(|(file, _)| *file == name)
        .map(|(_, contents)| *contents)
}

/// Static host files that mount the compiled module at `modules/<entry_url>`.
pub(crate) fn package(title: &str, entry_url: &str) -> BTreeMap<String, Vec<u8>> {
    let title = title
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let mut files = BTreeMap::from([
        (
            "index.html".to_owned(),
            include_str!("web_host.html").replace("{title}", &title),
        ),
        (
            "app.js".to_owned(),
            include_str!("web_host.js").replace("{entry}", entry_url),
        ),
        (
            "style.css".to_owned(),
            include_str!("web_host.css").to_owned(),
        ),
        // The icon geometry's license must travel with it.
        (
            "ui/LUCIDE-LICENSE.txt".to_owned(),
            include_str!("../ubi-ui/web/LUCIDE-LICENSE.txt").to_owned(),
        ),
    ]);
    for (name, contents) in RUNTIME {
        files.insert(format!("ui/{name}"), (*contents).to_owned());
    }
    files
        .into_iter()
        .map(|(name, contents)| (name, contents.into_bytes()))
        .collect()
}
