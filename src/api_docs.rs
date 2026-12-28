use std::fmt::Write;
use ubi_lang::{DeclarationSummary as Decl, ModuleInspection, ParameterSummary};
fn fields(items: &[ParameterSummary]) -> String {
    items
        .iter()
        .map(|p| format!("{}: {}", p.name, p.ty))
        .collect::<Vec<_>>()
        .join(", ")
}

pub(super) fn render(summary: &ModuleInspection) -> String {
    let mut out = String::from("# Ubi API\n");
    for m in &summary.modules {
        if m.exports.is_empty() {
            continue;
        }
        writeln!(out, "\n## `{}`", m.id).unwrap();
        for e in &m.exports {
            let mut name = e.name.clone();
            if !e.type_parameters.is_empty() {
                let params = e
                    .type_parameters
                    .iter()
                    .map(|p| match &p.bound {
                        Some(b) => format!("{}: {b}", p.name),
                        None => p.name.clone(),
                    })
                    .collect::<Vec<_>>();
                write!(name, "<{}>", params.join(", ")).unwrap();
            }
            let signature = match &e.declaration {
                Decl::Function {
                    parameters,
                    return_type,
                    asynchronous,
                    effects,
                } => format!(
                    "{}fn {name}({}) -> {return_type}{}",
                    if *asynchronous { "async " } else { "" },
                    fields(parameters),
                    if effects.is_empty() {
                        String::new()
                    } else {
                        format!(" effects({})", effects.join(", "))
                    }
                ),
                Decl::Record { fields: f } => format!("record {name} {{ {} }}", fields(f)),
                Decl::Refinement { base, min, max } => {
                    let subject = if base == "string" {
                        "length(value)"
                    } else {
                        "value"
                    };
                    format!("type {name} = {base} where {min} <= {subject} && {subject} <= {max}")
                }
                Decl::Enum { variants } => format!(
                    "enum {name} {{ {} }}",
                    variants
                        .iter()
                        .map(|v| if v.payloads.is_empty() {
                            v.name.clone()
                        } else {
                            format!("{}({})", v.name, v.payloads.join(", "))
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            };
            writeln!(out, "\n### `{signature}`").unwrap();
            if !e.documentation.is_empty() {
                writeln!(out, "\n{}", e.documentation).unwrap()
            }
        }
    }
    out
}

#[test]
fn only_public_api() {
    let mut c = ubi_lang::Compiler::new();
    c.add_source(
        "main.ubi",
        "/// Doubles n\nexport fn twice(n:int) int { n*2 } fn secret() int { 0 }",
    )
    .unwrap();
    let md = render(&c.inspect().unwrap());
    assert!(md.contains("twice(n: int)") && md.contains("Doubles n") && !md.contains("secret"));
}
