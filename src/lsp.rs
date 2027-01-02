mod references;
mod signature;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, BufRead, Read, Write};
use std::path::{Path, PathBuf};
use ubi_lang::{
    editor_tokens, format_source, Compiler, ParseCache, Severity, Span, BUILTINS, KEYWORDS,
    MAX_SOURCE_BYTES,
};

pub fn run() -> Result<(), String> {
    serve(io::stdin().lock(), io::stdout().lock()).map_err(|e| e.to_string())
}

fn frame(input: &mut impl BufRead) -> io::Result<Option<Vec<u8>>> {
    let invalid = || io::Error::new(io::ErrorKind::InvalidData, "invalid LSP frame");
    let mut header = input.by_ref().take(8192);
    let mut length = None;
    loop {
        let mut line = String::new();
        if header.read_line(&mut line)? == 0 {
            return if header.limit() == 8192 {
                Ok(None)
            } else {
                Err(invalid())
            };
        }
        if line == "\r\n" || line == "\n" {
            break;
        }
        let (name, value) = line.split_once(':').ok_or_else(invalid)?;
        if name.eq_ignore_ascii_case("Content-Length") {
            if length.is_some() {
                return Err(invalid());
            }
            length = Some(value.trim().parse::<usize>().map_err(|_| invalid())?);
        }
    }
    let mut bytes = vec![
        0;
        length
            .filter(|n| *n <= 8 * MAX_SOURCE_BYTES)
            .ok_or_else(invalid)?
    ];
    input.read_exact(&mut bytes)?;
    Ok(Some(bytes))
}

fn send(out: &mut impl Write, message: Value) -> io::Result<()> {
    let bytes = serde_json::to_vec(&message)?;
    write!(out, "Content-Length: {}\r\n\r\n", bytes.len())?;
    out.write_all(&bytes)?;
    out.flush()
}

fn serve(mut input: impl BufRead, mut out: impl Write) -> io::Result<()> {
    let mut workspace = Workspace::default();
    let mut shutdown = false;
    while let Some(bytes) = frame(&mut input)? {
        let Ok(msg) = serde_json::from_slice::<Value>(&bytes) else {
            send(
                &mut out,
                json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}}),
            )?;
            continue;
        };
        let method = msg["method"].as_str().unwrap_or_default();
        let params = &msg["params"];
        let uri = params["textDocument"]["uri"].as_str().unwrap_or_default();
        if method == "exit" {
            return if shutdown {
                Ok(())
            } else {
                Err(io::Error::other("exit before shutdown"))
            };
        }
        let mut response = json!({"jsonrpc":"2.0","id":msg["id"]});
        if shutdown {
            response["error"] = json!({"code":-32600,"message":"Server shut down"});
        } else {
            match method {
                "initialize" => {
                    workspace.roots = params["workspaceFolders"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|f| &f["uri"])
                        .chain([&params["rootUri"]])
                        .filter_map(Value::as_str)
                        .filter_map(file_path)
                        .filter_map(|p| fs::canonicalize(p).ok())
                        .filter(|p| p.is_dir())
                        .collect();
                    response["result"] = json!({"capabilities":{
                        "positionEncoding":"utf-16","textDocumentSync":1,
                        "signatureHelpProvider":{"triggerCharacters":["(",","]},"completionProvider":{},"hoverProvider":true,"documentSymbolProvider":true,
                        "workspaceSymbolProvider":true,"codeActionProvider":true,"inlayHintProvider":true,"renameProvider":true,"referencesProvider":true,"definitionProvider":true,"documentFormattingProvider":true
                    }});
                }
                "shutdown" => {
                    shutdown = true;
                    response["result"] = Value::Null;
                }
                "textDocument/didOpen" | "textDocument/didChange" | "textDocument/didClose" => {
                    if uri.is_empty() {
                        continue;
                    }
                    if method.ends_with("didClose") {
                        workspace.open.remove(uri);
                        publish(&mut out, uri, vec![])?;
                    } else {
                        let text = if method.ends_with("didOpen") {
                            params["textDocument"]["text"].as_str()
                        } else {
                            params["contentChanges"]
                                .as_array()
                                .and_then(|changes| changes.last())
                                .filter(|change| change.get("range").is_none())
                                .and_then(|change| change["text"].as_str())
                        };
                        let Some(text) = text else { continue };
                        workspace.open.insert(uri.to_owned(), text.to_owned());
                    }
                    // A changed dependency can invalidate other open modules.
                    for (file, source) in &workspace.open {
                        let graph = workspace.analyze(file, source);
                        publish(&mut out, file, graph.diagnostics)?;
                    }
                    continue;
                }
                "workspace/symbol" => {
                    response["result"] = workspace.symbols(params["query"].as_str().unwrap_or(""))
                }
                "textDocument/codeAction" => {
                    let mut imports = vec![];
                    workspace.auto_imports(uri, &mut imports);
                    response["result"] =
                        quick_fixes(uri, &params["context"]["diagnostics"], &imports);
                }
                "textDocument/inlayHint" => {
                    let hints=workspace.project(uri).and_then(|p|{
                        let source=&p.files.get(&p.entry)?.1;
                        let lo=offset(source,&params["range"]["start"])?;
                        let hi=offset(source,&params["range"]["end"])?;
                        Some(p.compiler()?.binding_hints(&p.entry).into_iter().filter(|(s,_)| (lo..=hi).contains(&s.end))
                        .map(|(s,t)|json!({"position":position(source,s.end),"label":format!(": {t}"),"kind":1})).collect())
                    }).unwrap_or_default();
                    response["result"] = Value::Array(hints);
                }
                "textDocument/rename" => {
                    if let Some(edit) = workspace.project(uri).and_then(|p| p.rename(params)) {
                        response["result"] = edit;
                    } else {
                        response["error"] = json!({"code":-32602,"message":"Select a checked function or let binding in a Ubi project and choose an unused identifier"});
                    }
                }
                "textDocument/references" => {
                    response["result"] = workspace
                        .project(uri)
                        .and_then(|p| p.references(params))
                        .unwrap_or(Value::Null);
                }
                "textDocument/documentSymbol" => {
                    response["result"] = workspace
                        .open
                        .get(uri)
                        .map_or(Value::Null, |s| document_symbols(s));
                }
                "textDocument/formatting"
                | "textDocument/signatureHelp"
                | "textDocument/completion"
                | "textDocument/hover"
                | "textDocument/definition" => {
                    response["result"] = workspace.open.get(uri).map_or(Value::Null, |source| {
                        if method.ends_with("formatting") {
                            return match format_source(source) {
                                Ok(new) if new != *source => {
                                    json!([{"range":range(source,0,source.len()),"newText":new}])
                                }
                                _ => json!([]),
                            };
                        }
                        let mut answer = workspace.analyze(uri, source).query(
                            method,
                            source,
                            &params["position"],
                        );
                        if method.ends_with("completion") {
                            if let Some(items) = answer.as_array_mut() {
                                workspace.auto_imports(uri, items);
                            }
                        }
                        answer
                    });
                }
                _ => response["error"] = json!({"code":-32601,"message":"Method not found"}),
            }
        }
        if msg.get("id").is_some() {
            send(&mut out, response)?;
        }
    }
    Ok(())
}

fn quick_fixes(uri: &str, diagnostics: &Value, items: &[Value]) -> Value {
    let mut fixes = vec![];
    for d in diagnostics
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| d["source"] == "ubi")
    {
        let Some(name) = d["message"]
            .as_str()
            .and_then(|m| m.strip_prefix("Unknown name: "))
            // The message can end with a suggestion.
            .and_then(|m| m.split(". ").next())
        else {
            continue;
        };
        for item in items.iter().filter(|i| i["label"] == name) {
            fixes.push(
                json!({"title":item["detail"],"kind":"quickfix","diagnostics":[d],
                "edit":{"changes":{(uri):item["additionalTextEdits"]}}}),
            );
        }
    }
    Value::Array(fixes)
}

#[test]
fn quick_fix_matches_only_the_missing_export() {
    let items =
        [json!({"label":"sum","detail":"Import sum","additionalTextEdits":[{"newText":"import"}]})];
    let fixes = quick_fixes(
        "file:///a",
        &json!([{"source":"ubi","message":"Unknown name: sum. Did you mean `sun`?"},{"source":"ubi","message":"Unknown name: other"}]),
        &items,
    );
    assert_eq!(fixes.as_array().unwrap().len(), 1);
    assert_eq!(
        fixes[0]["edit"]["changes"]["file:///a"][0]["newText"],
        "import"
    );

    // A hint for a common foreign name still leaves the name readable.
    let items = [json!({"label":"print","detail":"Import print","additionalTextEdits":[]})];
    let hinted =
        json!([{"source":"ubi","message":"Unknown name: print. Return the text from `main`"}]);
    assert_eq!(
        quick_fixes("file:///a", &hinted, &items)
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

fn publish(out: &mut impl Write, uri: &str, diagnostics: Vec<Value>) -> io::Result<()> {
    send(
        out,
        json!({"jsonrpc":"2.0","method":"textDocument/publishDiagnostics","params":{"uri":uri,"diagnostics":diagnostics}}),
    )
}

fn file_path(uri: &str) -> Option<PathBuf> {
    let mut bytes = uri.strip_prefix("file://")?.bytes();
    let mut path = Vec::new();
    while let Some(b) = bytes.next() {
        path.push(if b == b'%' {
            let hex = [bytes.next()?, bytes.next()?];
            u8::from_str_radix(std::str::from_utf8(&hex).ok()?, 16).ok()?
        } else {
            b
        });
    }
    let path = String::from_utf8(path).ok()?;
    if !path.starts_with('/') || path.starts_with("//") || path.contains('\\') {
        return None;
    }
    #[cfg(windows)]
    let path = &path[1..];
    let path = PathBuf::from(path);
    path.is_absolute().then_some(path)
}

fn file_uri(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    let mut uri = if cfg!(windows) { "file:///" } else { "file://" }.to_owned();
    for byte in raw.trim_start_matches("//?/").bytes() {
        if byte.is_ascii_alphanumeric() || b"/:._-~".contains(&byte) {
            uri.push(byte as char);
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri
}

fn document_symbols(source: &str) -> Value {
    // Visit sorted spans once, including documents with many short declarations.
    let (mut offset, mut line, mut character) = (0usize, 0usize, 0usize);
    let mut advance = |end: usize| {
        for c in source[offset..end].chars() {
            if c == '\n' {
                line += 1;
                character = 0;
            } else {
                character += c.len_utf16();
            }
        }
        offset = end;
        json!({"line":line,"character":character})
    };
    Value::Array(
        ubi_lang::editor_outline(source)
            .into_iter()
            .map(|(decl, name, kind)| {
                let start = advance(decl.start);
                let selection = advance(name.start);
                let selection_end = advance(name.end);
                let end = advance(decl.end);
                json!({"name":&source[name.start..name.end],"kind":kind,
            "range":{"start":start,"end":end},
            "selectionRange":{"start":selection,"end":selection_end}})
            })
            .collect(),
    )
}

fn position(source: &str, offset: usize) -> Value {
    let before = source.get(..offset).unwrap_or(source);
    let line = before.bytes().filter(|&b| b == b'\n').count();
    let character = before
        .rsplit('\n')
        .next()
        .unwrap_or_default()
        .encode_utf16()
        .count();
    json!({"line":line,"character":character})
}

fn range(source: &str, start: usize, end: usize) -> Value {
    json!({"start":position(source,start),"end":position(source,end)})
}

fn offset(source: &str, pos: &Value) -> Option<usize> {
    let line = pos["line"].as_u64()? as usize;
    let mut units = pos["character"].as_u64()? as usize;
    let start = if line == 0 {
        0
    } else {
        source.match_indices('\n').nth(line - 1)?.0 + 1
    };
    for (i, ch) in source[start..].char_indices() {
        if units == 0 || matches!(ch, '\r' | '\n') {
            return Some(start + i);
        }
        units = units.checked_sub(ch.len_utf16())?;
    }
    Some(source.len())
}

#[derive(Default)]
struct Workspace {
    roots: Vec<PathBuf>,
    open: BTreeMap<String, String>,
    parses: ParseCache,
}

// Unsaved files may not exist yet. Resolve the parent before checking containment.
fn canonical(path: &Path) -> Option<PathBuf> {
    match fs::canonicalize(path) {
        Ok(p) => Some(p),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Some(
            fs::canonicalize(path.parent()?)
                .ok()?
                .join(path.file_name()?),
        ),
        _ => None,
    }
}

struct Graph {
    uri: String,
    diagnostics: Vec<Value>,
    imports: BTreeMap<String, (Vec<Span>, String, String)>,
}

impl Workspace {
    fn analyze(&self, uri: &str, source: &str) -> Graph {
        let mut graph = Graph {
            uri: uri.to_owned(),
            diagnostics: vec![],
            imports: BTreeMap::new(),
        };
        let path = file_path(uri).and_then(|p| canonical(&p));
        let workspace = self
            .roots
            .iter()
            .filter_map(|root| {
                let id = path
                    .as_ref()?
                    .strip_prefix(root)
                    .ok()?
                    .to_str()?
                    .replace('\\', "/");
                crate::cli::valid_source_id(&id).then_some((root, id))
            })
            .max_by_key(|(root, _)| root.components().count());
        let (root, entry) =
            workspace.map_or((None, "buffer.ubi".to_owned()), |(r, id)| (Some(r), id));
        let mut compiler = Compiler::with_parse_cache(self.parses.clone());
        if compiler.add_source(&entry, source).is_err() {
            graph.diagnostics.push(
                json!({"range":range(source,0,0),"severity":1,"source":"ubi",
                "code":"UBI0090","message":"Source exceeds compiler limits"}),
            );
            return graph;
        }
        let mut attempted = BTreeSet::new();
        loop {
            let result = compiler.check();
            let mut changed = false;
            for request in &result.imports {
                let (Some(root), Some(id)) = (root, request.target_id.as_deref()) else {
                    continue;
                };
                if compiler.contains_source(id) || !attempted.insert(id.to_owned()) {
                    continue;
                }
                let Some((target, text)) = self.load(root, id) else {
                    continue;
                };
                if compiler.add_source(id, text.as_str()).is_err() {
                    continue;
                }
                changed = true;
                if request.importer_id == entry {
                    graph.imports.insert(id.to_owned(), (vec![], target, text));
                }
            }
            if !changed {
                for request in result
                    .imports
                    .into_iter()
                    .filter(|r| r.importer_id == entry)
                {
                    if let Some((spans, _, _)) =
                        request.target_id.and_then(|id| graph.imports.get_mut(&id))
                    {
                        spans.push(request.span);
                    }
                }
                for d in result
                    .diagnostics
                    .into_iter()
                    .filter(|d| d.primary.source_id == entry)
                {
                    let severity = match d.severity {
                        Severity::Error => 1,
                        Severity::Warning => 2,
                        Severity::Note => 3,
                    };
                    graph
                        .diagnostics
                        .push(json!({"range":range(source,d.primary.start,d.primary.end),
                        "severity":severity,"source":"ubi","code":d.code,"message":d.message}));
                }
                return graph;
            }
        }
    }

    fn auto_imports(&self, uri: &str, items: &mut Vec<Value>) {
        let Some(path) = file_path(uri).and_then(|p| canonical(&p)) else {
            return;
        };
        let Some(parent) = path
            .parent()
            .filter(|dir| self.roots.iter().any(|r| dir.starts_with(r)))
        else {
            return;
        };
        let Ok(entries) = fs::read_dir(parent) else {
            return;
        };
        let visible: BTreeSet<_> = items
            .iter()
            .filter_map(|v| v["label"].as_str().map(str::to_owned))
            .collect();
        let mut budget = 4 * MAX_SOURCE_BYTES;
        for entry in entries.take(256).flatten() {
            let file = entry.file_name();
            let Some(id) = file.to_str() else {
                continue;
            };
            if entry.path() == path
                || !id.ends_with(".ubi")
                || !id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
            {
                continue;
            }
            let Some((_, text)) = self.load(parent, id) else {
                continue;
            };
            if text.len() > budget {
                break;
            }
            budget -= text.len();
            for (decl, token, kind) in ubi_lang::editor_outline(&text) {
                let name = &text[token.start..token.end];
                if !text[decl.start..decl.end].starts_with("export") || visible.contains(name) {
                    continue;
                }
                let insert = format!("import {{ {name} }} from \"./{id}\";\n");
                items.push(json!({"label":name,"kind":if kind==12{3}else{22},"detail":format!("Auto-import from {id}"),
                    "additionalTextEdits":[{"range":range("",0,0),"newText":insert}]}));
            }
        }
    }

    fn load(&self, root: &Path, id: &str) -> Option<(String, String)> {
        if !crate::cli::valid_source_id(id) {
            return None;
        }
        let path = canonical(&root.join(id))?;
        if !path.starts_with(root) {
            return None;
        }
        for (uri, text) in &self.open {
            if file_path(uri).and_then(|p| canonical(&p)).as_ref() == Some(&path) {
                return Some((uri.clone(), text.clone()));
            }
        }
        let meta = fs::metadata(&path).ok()?;
        if !meta.is_file() || meta.len() > MAX_SOURCE_BYTES as u64 {
            return None;
        }
        let mut text = String::new();
        fs::File::open(&path)
            .ok()?
            .take(MAX_SOURCE_BYTES as u64 + 1)
            .read_to_string(&mut text)
            .ok()?;
        Some((file_uri(&path), text))
    }
}

struct Symbol<'a> {
    uri: &'a str,
    text: &'a str,
    start: usize,
    detail: &'a str,
    kind: u8,
}

impl Graph {
    fn query(&self, method: &str, source: &str, pos: &Value) -> Value {
        let cursor = offset(source, pos).unwrap_or(source.len());
        let tokens = editor_tokens(source);
        let mut symbols = BTreeMap::new();
        for (spans, uri, text) in self.imports.values() {
            let mut names = BTreeSet::new();
            for span in spans {
                let end = tokens.partition_point(|t| t.start < span.start);
                names.extend(
                    tokens[..end]
                        .iter()
                        .rev()
                        .map(|t| &source[t.start..t.end])
                        .take_while(|s| *s != "import"),
                );
            }
            let mut exports = BTreeMap::new();
            declarations(&mut exports, uri, text, &editor_tokens(text), None);
            symbols.extend(exports.into_iter().filter(|(name, _)| names.contains(name)));
        }
        declarations(&mut symbols, &self.uri, source, &tokens, Some(cursor));
        if method.ends_with("signatureHelp") {
            return signature::help(source, &tokens, cursor, &symbols).unwrap_or(Value::Null);
        }
        if method.ends_with("completion") {
            let mut items = vec![];
            for (name, symbol) in symbols {
                items.push(json!({"label":name,"kind":symbol.kind,"detail":symbol.detail}));
            }
            for (names, kind) in [
                (KEYWORDS, 14),
                (
                    &["type", "interface", "var", "and", "or", "not", "fail"][..],
                    14,
                ),
                (BUILTINS, 3),
            ] {
                items.extend(names.iter().map(|name| json!({"label":name,"kind":kind})));
            }
            return Value::Array(items);
        }
        let Some(token) = tokens.iter().find(|t| t.start <= cursor && cursor < t.end) else {
            return Value::Null;
        };
        let name = &source[token.start..token.end];
        if method.ends_with("definition") {
            return symbols.get(name).map_or(Value::Null, |s| {
                json!({
                    "uri":s.uri,"range":range(s.text,s.start,s.start+name.len())
                })
            });
        }
        let detail = match symbols.get(name) {
            Some(s) => s.detail.to_owned(),
            None if BUILTINS.contains(&name) => format!("builtin fn {name}"),
            None => return Value::Null,
        };
        json!({"contents":{"kind":"plaintext","value":detail},"range":range(source,token.start,token.end)})
    }
}

// Use compiler tokens so strings and comments never introduce declarations.
fn declarations<'a>(
    symbols: &mut BTreeMap<&'a str, Symbol<'a>>,
    uri: &'a str,
    text: &'a str,
    tokens: &[Span],
    cursor: Option<usize>,
) {
    let word = |i: usize| tokens.get(i).map_or("", |t| &text[t.start..t.end]);
    let mut scopes = vec![BTreeMap::new()];
    let breaks = cursor
        .map(|_| ubi_lang::editor_statement_breaks(text))
        .unwrap_or_default();
    let mut parameters = BTreeMap::new();
    let mut signature = false;
    // The subject and arm list open at the same delimiter depth. Only commas
    // at that depth in the arm list end a binding's scope.
    enum MatchPart {
        Subject,
        Pattern,
        Body,
    }
    let mut matches = Vec::new();
    let mut depth = 0usize;
    for (i, t) in tokens.iter().enumerate() {
        let previous = if i > 0 { word(i - 1) } else { "" };
        let here = word(i);
        let visible = cursor.is_some_and(|c| t.start <= c);
        if visible {
            if here == "(" && previous == "match" {
                matches.push((depth + 1, MatchPart::Subject));
            }
            if let Some((level, part)) = matches.last_mut() {
                if depth == *level {
                    match here {
                        ")" if matches!(part, MatchPart::Subject) => *part = MatchPart::Pattern,
                        "," if matches!(part, MatchPart::Body) => {
                            scopes.last_mut().unwrap().clear();
                            *part = MatchPart::Pattern;
                        }
                        "if" | "=>" if matches!(part, MatchPart::Pattern) => {
                            *part = MatchPart::Body
                        }
                        "}" => {
                            matches.pop();
                        }
                        _ => {}
                    }
                }
            }
            match here {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
        let binding = matches!(matches.last(), Some((_, MatchPart::Pattern)))
            && here.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
            && here != "_"
            && !KEYWORDS.contains(&here)
            && previous != "."
            && word(i + 1) != ".";
        let contextual = matches!(here, "type" | "interface")
            && word(i + 1).starts_with(|c: char| c.is_ascii_alphabetic() || c == '_');
        match here {
            "fn" if word(i + 1) == "(" => continue, // function type
            _ if contextual || matches!(here, "fn" | "record" | "enum") => {
                if visible {
                    parameters.clear();
                }
                signature = here == "fn" && visible;
                if cursor.is_none()
                    && previous != "export"
                    && !(previous == "async" && i > 1 && word(i - 2) == "export")
                {
                    continue;
                }
                let Some(name) = tokens.get(i + 1) else {
                    continue;
                };
                let end = tokens[i + 1..]
                    .iter()
                    .find(|s| matches!(&text[s.start..s.end], "{" | "=" | "record" | "enum"))
                    .map_or(name.end, |s| s.start);
                let kind = match here {
                    "fn" => 3,
                    "record" | "type" => 22,
                    "interface" => 8,
                    _ => 13,
                };
                symbols.insert(
                    word(i + 1),
                    Symbol {
                        uri,
                        text,
                        start: name.start,
                        detail: text[t.start..end].trim(),
                        kind,
                    },
                );
            }
            "{" if visible => {
                signature = false;
                scopes.push(std::mem::take(&mut parameters));
            }
            "}" if visible && scopes.len() > 1 => {
                scopes.pop();
            }
            _ if visible && signature && word(i + 1) == ":" => {
                let mut end = t.end;
                let mut depth = 0;
                for token in tokens.iter().skip(i + 2) {
                    match &text[token.start..token.end] {
                        "," | ")" if depth == 0 => break,
                        "{" | ":" => break,
                        "<" | "(" => depth += 1,
                        ">" | ")" => depth -= 1,
                        _ => {}
                    }
                    end = token.end;
                }
                parameters.insert(
                    here,
                    Symbol {
                        uri,
                        text,
                        start: t.start,
                        detail: &text[t.start..end],
                        kind: 6,
                    },
                );
            }
            _ if visible
                && (binding
                    || previous == "let" && here != "mut"
                    || previous == "mut"
                    || previous == "var" && matches!(word(i + 1), "=" | ":")
                    || matches!(previous, "for" | "catch") && here != "("
                    || previous == "(" && i > 1 && word(i - 2) == "for") =>
            {
                let symbol = Symbol {
                    uri,
                    text,
                    start: t.start,
                    detail: here,
                    kind: 6,
                };
                if binding {
                    scopes.last_mut().unwrap().insert(here, symbol);
                } else if matches!(previous, "(" | "for" | "catch") {
                    parameters.insert(here, symbol);
                } else if cursor.is_some_and(|c| c < t.end) {
                    scopes.last_mut().unwrap().insert(here, symbol);
                } else {
                    // A local only shadows the outer binding after its initializer.
                    let mut depth = 0;
                    for token in tokens[i + 1..].iter().take_while(|s| Some(s.end) <= cursor) {
                        if depth == 0 && breaks.binary_search(&token.start).is_ok() {
                            scopes.last_mut().unwrap().insert(here, symbol);
                            break;
                        }
                        match &text[token.start..token.end] {
                            "{" => depth += 1,
                            "}" if depth == 0 => break,
                            "}" => depth -= 1,
                            ";" if depth == 0 => {
                                scopes.last_mut().unwrap().insert(here, symbol);
                                break;
                            }
                            _ => {}
                        }
                    }
                }
            }
            _ => {}
        }
    }
    for scope in scopes {
        symbols.extend(scope);
    }
    symbols.extend(parameters);
}
