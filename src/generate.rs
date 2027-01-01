use crate::cli::{compiler_from_entry, load_compiler, valid_source_id};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use ubi_lang::{DeclarationSummary, Diagnostic, ModuleSummary, ParameterSummary};

fn errors(diagnostics: Vec<Diagnostic>) -> String {
    diagnostics
        .iter()
        .take(3)
        .map(|d| format!("{}: {}", d.code, d.message))
        .collect::<Vec<_>>()
        .join("\n")
}

pub(super) fn record(
    root: &Path,
    kind: &str,
    source: &str,
    name: &str,
) -> Result<BTreeMap<String, String>, String> {
    if !valid_source_id(source)
        || !source
            .split('/')
            .all(|p| super::portable(p) && !p.starts_with('.') && p != "ubi_modules")
    {
        return Err("expected a project-relative Ubi source file".into());
    }
    super::inspect_components(root, Path::new(source))?;
    let inspection = load_compiler(root, source)?.inspect().map_err(errors)?;
    let module = inspection
        .modules
        .iter()
        .find(|m| m.id == source)
        .ok_or("missing source module")?;
    let fields = module
        .exports
        .iter()
        .find(|e| e.name == name)
        .and_then(|e| match &e.declaration {
            DeclarationSummary::Record { fields } if e.type_parameters.is_empty() => Some(fields),
            _ => None,
        })
        .ok_or_else(|| format!("expected an exported, non-generic record {name} in {source}"))?;
    let (dir, file) = source.split_at(source.rfind('/').map_or(0, |i| i + 1));
    let id = format!("{dir}{name}_{kind}.ubi");
    let mut imports = BTreeSet::from([name.to_string()]);
    let body = match kind {
        "json" => format!(
            r#"
export fn encode{name}(value: {name}) -> Option<string> {{
    jsonEncode(value)
}}

export fn decode{name}(body: string) -> Option<{name}> {{
    jsonDecode(body)
}}
"#
        ),
        "http" => http(name),
        "cli" => cli(name, fields, module, &mut imports)?,
        _ => unreachable!(),
    };
    let imports = imports.into_iter().collect::<Vec<_>>().join(", ");
    let code = format!("import {{ {imports} }} from \"./{file}\";\n{body}");
    let compiler = compiler_from_entry(root, &id, code.as_bytes().to_vec())?;
    compiler.inspect().map_err(|ds| {
        let hint = if kind == "http" && !compiler.contains_source("ubi_modules/@ubi/server/lib.ubi")
        {
            " Install the server library with 'ubi add @ubi/server'."
        } else {
            ""
        };
        format!("cannot generate {id}: {}{hint}", errors(ds))
    })?;
    Ok(BTreeMap::from([(id, code)]))
}

fn http(name: &str) -> String {
    let path = name.to_ascii_lowercase();
    format!(
        r#"import {{ Request, Response, header, json, text }} from "@ubi/server";

export fn handle(req: Request) -> Response {{
    if (req.path != "/{path}") {{ return text(404, "Not found"); }};
    if (req.method != "POST") {{ return text(405, "Use POST").header("Allow", "POST"); }};
    let data: Option<{name}> = jsonDecode(req.body);
    match (data) {{
        Option.Some(value) => json(200, value),
        Option.None => text(400, "Invalid {name}")
    }}
}}

export async fn post{name}(client: Http, url: string, value: {name}) -> Result<(int, string, string), HostError> effects(http) {{
    match (jsonEncode(value)) {{
        Option.Some(body) => await httpRequest(client, "POST", url, "{{\"Content-Type\":\"application/json\"}}", body),
        Option.None => Result.Err(HostError.Decode("{name} exceeds JSON budget"))
    }}
}}
"#
    )
}

fn cli(
    name: &str,
    fields: &[ParameterSummary],
    module: &ModuleSummary,
    imports: &mut BTreeSet<String>,
) -> Result<String, String> {
    let mut bindings = String::new();
    let mut members = Vec::new();
    let mut usage = String::new();
    for (i, field) in fields.iter().enumerate() {
        let key = &field.name;
        let (ty, base) = match field.ty.rsplit_once("::") {
            Some((source, local)) if source == module.id => {
                let Some(DeclarationSummary::Refinement { base, min, max }) = module
                    .exports
                    .iter()
                    .find(|e| e.name == local)
                    .map(|e| &e.declaration)
                else {
                    return Err(format!("unsupported CLI field {key}: {}", field.ty));
                };
                imports.insert(local.to_string());
                let unit = if base == "string" { " characters" } else { "" };
                usage.push_str(&format!(" --{key} <{local}: {min}..={max}{unit}>"));
                (local, base.as_str())
            }
            _ => {
                usage.push_str(&format!(" --{key} <{}>", field.ty));
                (field.ty.as_str(), field.ty.as_str())
            }
        };
        let mut parse = match base {
            "string" => format!("mapGet(flags, \"--{key}\")"),
            "int" => format!("parseInt(mapGet(flags, \"--{key}\")?)"),
            "float" => format!("parseFloat(mapGet(flags, \"--{key}\")?)"),
            "bool" => format!("jsonDecode(mapGet(flags, \"--{key}\")?)"),
            _ => {
                return Err(format!(
                    "unsupported CLI field {key}: {ty}. Expected string, int, float or bool"
                ))
            }
        };
        if ty != base {
            parse = format!("refine({parse}?)");
        }
        bindings.push_str(&format!("    let v{i}: Option<{ty}> = {parse};\n"));
        members.push(format!("{key}: v{i}?"));
    }
    let count = fields.len() * 2;
    let members = members.join(", ");
    Ok(format!(
        r#"
export fn parse{name}(args: List<string>) -> Option<{name}> {{
    if (length(args) != {count}) {{ return Option.None; }};
    let mut flags: Map<string, string> = mapEmpty();
    let mut i = 0;
    while (i < length(args)) {{
        flags = mapSet(flags, args[i]?, args[i + 1]?);
        i += 2;
    }}
{bindings}    Option.Some({name} {{ {members} }})
}}

export fn main(args: List<string>) -> Result<string, string> {{
    match (parse{name}(args)) {{
        Option.Some(value) => match (jsonEncode(value)) {{
            Option.Some(text) => Result.Ok(text),
            Option.None => Result.Err("Result exceeds JSON limits")
        }},
        Option.None => Result.Err("Usage:{usage}")
    }}
}}
"#
    ))
}
