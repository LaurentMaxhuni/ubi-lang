//! Native ABI: checked exports and owned JSON values, with no implicit IO authority.
use crate::analyzer::Analysis;
use crate::interpreter::{
    decode_host_value, invoke_limited, InvocationError, Value, DEFAULT_STEPS,
};
use serde::de::{self, DeserializeSeed};
use serde_json::{json, Value as Json};

/// An immutable checked program. Calls own their evaluation scopes and budgets.
pub struct Runtime {
    analysis: std::sync::Arc<Analysis>,
    step_limit: Option<u64>,
}

/// A rejected call or a bounded Ubi runtime fault.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeError(pub String);

impl std::fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for RuntimeError {}

/// A CLI invocation was rejected or encountered a bounded runtime fault.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliInvocationError {
    Invalid(String),
    Fault(String),
    ProgramFault {
        code: &'static str,
        message: String,
        span: Option<Box<crate::Span>>,
    },
}

/// Answers the storage operations of a program's `Storage` parameter.
#[cfg(not(target_arch = "wasm32"))]
pub type StorageHost = Box<dyn Fn(&str, &[String]) -> Result<String, ()>>;

/// Writes one line of text for a program's `Console` parameter.
#[cfg(not(target_arch = "wasm32"))]
pub type ConsoleHost = Box<dyn Fn(&str) -> Result<(), String>>;

/// What a packaged command-line program may use.
#[cfg(not(target_arch = "wasm32"))]
pub struct ProgramHost {
    pub console: ConsoleHost,
    pub storage: Option<StorageHost>,
}

/// What a program's `main` expects from the command line.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgramInput {
    Nothing,
    Arguments,
    TitleAndFiles,
}

/// How a program ended.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProgramOutput {
    /// It already printed everything.
    Done,
    Print(String),
    /// `main` returned `Result.Err` from `Result<string, string>`.
    Rejected(String),
    /// A host operation failed and `main` returned its error.
    Failed(String),
}

#[cfg(not(target_arch = "wasm32"))]
impl Runtime {
    fn return_type(&self, module: &str, export: &str) -> Option<String> {
        let key = (module.to_owned(), export.to_owned());
        let signature = self.analysis.signatures.get(&key)?;
        let span = crate::Span {
            source_id: module.to_owned(),
            start: 0,
            end: 0,
        };
        crate::inspect::type_name(&self.analysis, signature.return_type?, &span).ok()
    }

    /// The text `ubi run` prints: strings as they are, everything else as JSON.
    pub fn run_output(&self, module: &str, export: &str, value: &Json) -> String {
        let float = self.return_type(module, export).as_deref() == Some("float");
        match value {
            // Floats without a JSON number use a quoted tag such as "NaN".
            Json::String(text) if !float => text.clone(),
            Json::Number(number) if float => {
                let text = number.to_string();
                text.strip_suffix(".0").unwrap_or(&text).to_owned()
            }
            other => other.to_string(),
        }
    }

    /// Whether this is a `main` returning `Result<string, string>`. Hosts print
    /// `Ok` text, or print `Err` text to stderr and exit with code 2.
    pub fn rejects_input(&self, module: &str, export: &str) -> bool {
        export == "main"
            && self.return_type(module, export).as_deref() == Some("Result<string, string>")
    }

    pub fn program_input(&self, module: &str) -> ProgramInput {
        use crate::analyzer::{CapabilityKind, ValueType};
        let key = (module.to_owned(), "main".to_owned());
        let parameters = self
            .analysis
            .signatures
            .get(&key)
            .map_or(&[][..], |signature| signature.parameters.as_slice());
        match parameters {
            [_, ValueType::Capability(CapabilityKind::Storage)] => ProgramInput::TitleAndFiles,
            [ValueType::List(_), ..] => ProgramInput::Arguments,
            _ => ProgramInput::Nothing,
        }
    }

    /// Run `main` for a packaged command-line program.
    pub fn run_program(
        &self,
        module: &str,
        arguments: &[Json],
        host: ProgramHost,
    ) -> Result<ProgramOutput, RuntimeError> {
        use crate::analyzer::CapabilityKind;
        use crate::interpreter::HostCapability;
        use std::rc::Rc;
        let write = host.console;
        let console = Rc::new(HostCapability::new(
            CapabilityKind::Console,
            move |_, args: &[String]| {
                Ok(match write(args.first().ok_or(())?) {
                    Ok(()) => json!({"tag":"Ok","values":[null]}),
                    Err(error) => {
                        json!({"tag":"Err","values":[{"tag":"Failure","values":[error]}]})
                    }
                }
                .to_string())
            },
        ));
        let storage = host
            .storage
            .map(|adapter| Rc::new(HostCapability::new(CapabilityKind::Storage, adapter)));
        let bind = |kind| match kind {
            CapabilityKind::Console => Some(Value::Capability(console.clone())),
            CapabilityKind::Storage => storage.clone().map(Value::Capability),
            _ => None,
        };
        let value = self.invoke_bound(module, "main", arguments, Some(&bind))?;
        let ty = self.return_type(module, "main").unwrap_or_default();
        Ok(program_output(&ty, &value))
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn program_output(ty: &str, value: &Json) -> ProgramOutput {
    let text = |value: &Json| match value {
        Json::String(text) if ty == "float" => match text.as_str() {
            "+Infinity" => "inf".to_owned(),
            "-Infinity" => "-inf".to_owned(),
            other => other.to_owned(),
        },
        Json::String(text) => text.clone(),
        // Compiled programs print 42 for the float 42.0.
        Json::Number(number) => match number.as_f64().filter(|_| ty == "float") {
            Some(number) => number.to_string(),
            None => number.to_string(),
        },
        other => other.to_string(),
    };
    if !ty.starts_with("Result<") {
        return match value {
            Json::Null => ProgramOutput::Done,
            value => ProgramOutput::Print(text(value)),
        };
    }
    let inner = &value["values"][0];
    match (value["tag"].as_str(), inner) {
        (Some("Ok"), Json::Null) => ProgramOutput::Done,
        (Some("Ok"), inner) => ProgramOutput::Print(text(inner)),
        (_, Json::String(message)) => ProgramOutput::Rejected(message.clone()),
        (_, error) => ProgramOutput::Failed(text(&error["values"][0])),
    }
}

impl Runtime {
    /// Whether any function that the native UI calls takes Storage.
    #[cfg(feature = "native-ui")]
    pub(crate) fn ui_uses_storage(&self, module: &str) -> bool {
        use crate::analyzer::{CapabilityKind, ValueType};
        let load = self.ui_exports(module, "onStart", true);
        let background = self.ui_exports(module, "background", true);
        [
            ("init", true),
            ("update", true),
            ("onStart", load),
            ("background", background),
            ("onComplete", background),
        ]
        .iter()
        .filter(|(_, called)| *called)
        .filter_map(|(name, _)| {
            self.analysis
                .signatures
                .get(&(module.to_owned(), (*name).to_owned()))
        })
        .any(|signature| {
            signature
                .parameters
                .contains(&ValueType::Capability(CapabilityKind::Storage))
        })
    }
    /// The UI calls `onStart` and `background` only when they are exported and async.
    #[cfg(feature = "native-ui")]
    fn ui_exports(&self, module: &str, name: &str, asynchronous: bool) -> bool {
        self.analysis.modules.get(module).is_some_and(|m| {
            m.declarations.iter().any(|d| {
                matches!(d, crate::parser::Declaration::Function(f) if f.exported && f.asynchronous == asynchronous && f.name.name == name && (asynchronous || f.effects.is_empty()))
            })
        })
    }
    #[cfg(feature = "native-ui")]
    pub(crate) fn ui_grants(
        &self,
        module: &str,
        http: bool,
        storage: bool,
    ) -> Result<(bool, bool), RuntimeError> {
        use crate::analyzer::{CapabilityKind, ValueType};
        let exported = |name: &str, asynchronous| self.ui_exports(module, name, asynchronous);
        let load = exported("onStart", true);
        let background = exported("background", true);
        if background && !(exported("update", false) && exported("onComplete", false)) {
            return Err(RuntimeError(
                "async background requires pure update and onComplete exports".into(),
            ));
        }
        for (name, count) in [
            ("init", 0),
            ("update", 2),
            ("onStart", 1),
            ("background", 2),
            ("onComplete", 2),
        ] {
            if (name == "onStart" && !load)
                || (matches!(name, "background" | "onComplete") && !background)
            {
                continue;
            }
            let sig = self
                .analysis
                .signatures
                .get(&(module.to_owned(), name.into()))
                .ok_or_else(|| RuntimeError(format!("missing UI function {name}")))?;
            let mut inputs = 0;
            for ty in &sig.parameters {
                match ty {
                    ValueType::Capability(CapabilityKind::Http) if !http => {
                        return Err(RuntimeError(format!(
                            "{name} requires --allow-origin <origin>"
                        )))
                    }
                    ValueType::Capability(CapabilityKind::Storage) if !storage => {
                        return Err(RuntimeError(format!("{name} requires --db <file>")))
                    }
                    ValueType::Capability(CapabilityKind::Console) => {
                        return Err(RuntimeError("UI does not grant Console".into()))
                    }
                    ValueType::Capability(_) => (),
                    _ => inputs += 1,
                }
            }
            if inputs != count || !sig.type_parameters.is_empty() {
                return Err(RuntimeError(format!("invalid UI {name} signature")));
            }
        }
        Ok((load, background))
    }
    /// Browser examples can accept a single Http argument. Echo the request
    /// locally without granting access to a network or a JavaScript callback.
    #[cfg(target_arch = "wasm32")]
    pub fn invoke_playground(&self) -> Result<(Json, bool), RuntimeError> {
        use crate::analyzer::{CapabilityKind, ValueType};
        use crate::interpreter::HostCapability;
        use std::rc::Rc;

        let key = ("main.ubi".to_owned(), "main".to_owned());
        let http = CapabilityKind::Http;
        if !self
            .analysis
            .signatures
            .get(&key)
            .is_some_and(|signature| signature.parameters == [ValueType::Capability(http)])
        {
            return self
                .invoke("main.ubi", "main", &[])
                .map(|value| (value, false));
        }
        let echo = HostCapability::new(http, |op, args| {
            let value = match (op, args) {
                ("httpRequest", [method, url, headers, body]) => {
                    let response = json!({"method":method,"url":url,"headers":headers,"body":body});
                    json!([200, "{}", response.to_string()])
                }
                ("httpGet", [url]) => json!(json!({"method":"GET","url":url}).to_string()),
                _ => return Err(()),
            };
            Ok(json!({"tag":"Ok","values":[value]}).to_string())
        });
        let arguments = vec![Value::Capability(Rc::new(echo))];
        let value = invoke_limited(&self.analysis, &key, arguments, self.step_limit)
            .map_err(|e| RuntimeError(format!("HTTP example failed: {e:?}")))?;
        Ok((encode(&value, &mut BoundaryBudget::default(), 0)?, true))
    }

    /// Invoke a checked CLI entry point using owned JSON arguments and, when
    /// supplied by the trusted host, a Storage adapter. No ambient I/O is granted.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn invoke_cli(
        &self,
        module: &str,
        export: &str,
        arguments: &[Json],
        storage: Option<impl Fn(&str, &[String]) -> Result<String, ()> + 'static>,
    ) -> Result<Json, CliInvocationError> {
        use crate::analyzer::{CapabilityKind, ValueType};
        use crate::interpreter::HostCapability;
        use std::rc::Rc;

        let invalid = |message: &str| CliInvocationError::Invalid(message.to_owned());
        let key = (module.to_owned(), export.to_owned());
        let signature = self.analysis.signatures.get(&key).ok_or_else(|| {
            CliInvocationError::Invalid(format!("exported function {module}::{export} not found"))
        })?;
        let exported = self.analysis.modules.get(module).is_some_and(|m| {
            m.declarations.iter().any(|d| {
                matches!(d,
                crate::parser::Declaration::Function(f) if f.exported && f.name.name == export)
            })
        });
        if !exported {
            return Err(invalid("entry function must be exported"));
        }
        if !signature.type_parameters.is_empty() {
            return Err(invalid(
                "interpreter runs require a concrete, non-generic entry function",
            ));
        }
        let needs_storage = signature
            .parameters
            .contains(&ValueType::Capability(CapabilityKind::Storage));
        if needs_storage && storage.is_none() {
            return Err(invalid(
                "entry requires Storage; grant named files with --read-file or --create-file",
            ));
        }
        if !needs_storage && storage.is_some() {
            return Err(invalid(
                "file grants are unused: the entry has no Storage parameter",
            ));
        }
        if signature
            .parameters
            .iter()
            .any(|ty| matches!(ty, ValueType::Capability(kind) if *kind != CapabilityKind::Storage))
        {
            return Err(invalid(
                "interpreter runs support only the Storage host capability",
            ));
        }
        let count = signature
            .parameters
            .iter()
            .filter(|ty| !matches!(ty, ValueType::Capability(_)))
            .count();
        if count != arguments.len() {
            return Err(CliInvocationError::Invalid(format!(
                "expected {count} JSON argument(s), got {}",
                arguments.len()
            )));
        }
        let mut budget = BoundaryBudget::default();
        for argument in arguments {
            budget
                .check(argument, 0)
                .map_err(|error| CliInvocationError::Invalid(error.0))?;
        }
        let storage =
            storage.map(|callback| Rc::new(HostCapability::new(CapabilityKind::Storage, callback)));
        let mut source = arguments.iter();
        let mut values = Vec::with_capacity(signature.parameters.len());
        for ty in &signature.parameters {
            if *ty == ValueType::Capability(CapabilityKind::Storage) {
                values.push(Value::Capability(storage.as_ref().unwrap().clone()));
            } else {
                let json = source.next().unwrap();
                values.push(
                    decode_host_value(json, *ty, &self.analysis, 0)
                        .ok_or_else(|| invalid("invalid interpreter argument type or shape"))?,
                );
            }
        }
        let result =
            invoke_limited(&self.analysis, &key, values, self.step_limit).map_err(|error| {
                match error {
                    InvocationError::Runtime(fault) => CliInvocationError::ProgramFault {
                        code: fault.code,
                        message: fault.message,
                        span: fault.span,
                    },
                    other => CliInvocationError::Invalid(format!(
                        "interpreter invocation rejected: {other:?}"
                    )),
                }
            })?;
        encode(&result, &mut BoundaryBudget::default(), 0)
            .map_err(|error| CliInvocationError::Fault(error.0))
    }

    pub(crate) fn new(analysis: std::sync::Arc<Analysis>) -> Self {
        Self {
            analysis,
            step_limit: DEFAULT_STEPS,
        }
    }

    /// Fault any single call that evaluates more than `steps` expressions,
    /// statements and function entries. Bounds work, not elapsed time.
    pub fn with_step_limit(mut self, steps: u64) -> Self {
        self.step_limit = Some(steps);
        self
    }

    /// Invoke a concrete, exported, synchronous, pure function.
    /// Aggregates use the existing host JSON shapes, supplied as owned JSON
    /// values rather than the JavaScript adapter's serialized JSON strings.
    /// Calls may nest 1,000 deep. Work is unlimited unless the host sets
    /// [`Runtime::with_step_limit`];
    /// boundary data is limited to 100,000 values and 4 MiB of string bytes.
    pub fn invoke(
        &self,
        module: &str,
        export: &str,
        arguments: &[Json],
    ) -> Result<Json, RuntimeError> {
        self.invoke_bound(module, export, arguments, None)
    }

    pub(crate) fn invoke_bound(
        &self,
        module: &str,
        export: &str,
        arguments: &[Json],
        host: Option<&dyn Fn(crate::analyzer::CapabilityKind) -> Option<Value>>,
    ) -> Result<Json, RuntimeError> {
        use crate::analyzer::ValueType;
        let key = (module.to_owned(), export.to_owned());
        let signature = self
            .analysis
            .signatures
            .get(&key)
            .ok_or_else(|| RuntimeError(format!("unknown export: {module}::{export}")))?;
        let function = self
            .analysis
            .modules
            .get(module)
            .and_then(|m| {
                m.declarations.iter().find_map(|d| match d {
                    crate::parser::Declaration::Function(f) if f.name.name == export => Some(f),
                    _ => None,
                })
            })
            .ok_or_else(|| RuntimeError("unknown export".into()))?;
        if !function.exported
            || (host.is_none() && (signature.asynchronous || !function.effects.is_empty()))
            || !signature.type_parameters.is_empty()
            || arguments.len()
                != signature
                    .parameters
                    .iter()
                    .filter(|ty| host.is_none() || !matches!(ty, ValueType::Capability(_)))
                    .count()
        {
            return Err(RuntimeError("native calls require a concrete exported pure synchronous function and exact argument count".into()));
        }
        let mut budget = BoundaryBudget::default();
        for argument in arguments {
            budget.check(argument, 0)?;
        }
        let mut inputs = arguments.iter();
        let arguments = signature
            .parameters
            .iter()
            .map(|ty| {
                if let (Some(bind), ValueType::Capability(kind)) = (host, ty) {
                    return bind(*kind)
                        .ok_or_else(|| RuntimeError(format!("missing {kind:?} capability")));
                }
                let json = inputs.next().unwrap();
                decode_host_value(json, *ty, &self.analysis, 0)
                    .ok_or_else(|| RuntimeError("invalid native argument type or shape".into()))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let result =
            invoke_limited(&self.analysis, &key, arguments, self.step_limit).map_err(|error| {
                RuntimeError(match error {
                    InvocationError::Runtime(fault) => format!("{}: {}", fault.code, fault.message),
                    other => format!("native invocation rejected: {other:?}"),
                })
            })?;
        let result = encode(&result, &mut BoundaryBudget::default(), 0)?;
        Ok(result)
    }
}

const JSON_LIMIT: usize = 4 * 1024 * 1024;

pub(crate) fn json_encode(value: &Value) -> Option<String> {
    let data = encode(value, &mut BoundaryBudget::default(), 0).ok()?;
    BoundaryBudget::default().check(&data, 0).ok()?;
    let text = serde_json::to_string(&data).ok()?;
    (text.len() <= JSON_LIMIT).then_some(text)
}

pub(crate) fn json_decode(
    text: &str,
    path: &[Value],
    ty: crate::analyzer::ValueType,
    analysis: &Analysis,
) -> Option<Value> {
    if text.len() > JSON_LIMIT {
        return None;
    }
    let mut reader = serde_json::Deserializer::from_str(text);
    let data = Bounded(&mut BoundaryBudget::default(), 0)
        .deserialize(&mut reader)
        .ok()?;
    reader.end().ok()?;
    let mut selected = &data;
    for segment in path {
        let Value::String(key) = segment else {
            return None;
        };
        selected = match selected {
            serde_json::Value::Object(fields) => fields.get(key.as_str())?,
            serde_json::Value::Array(items) => {
                let index = key.parse::<usize>().ok()?;
                if index.to_string() != key.as_str() {
                    return None;
                }
                items.get(index)?
            }
            _ => return None,
        };
    }
    // Reserve one aggregate level for the returned Option.
    decode_host_value(selected, ty, analysis, 1)
}

/// Reads JSON at a depth while counting every value in the text. Repeated object
/// keys keep only the last value, so counting the finished value misses the rest.
struct Bounded<'a>(&'a mut BoundaryBudget, usize);

impl<'de> DeserializeSeed<'de> for Bounded<'_> {
    type Value = Json;
    fn deserialize<D: de::Deserializer<'de>>(self, reader: D) -> Result<Json, D::Error> {
        self.0.consume(0, self.1).map_err(de::Error::custom)?;
        reader.deserialize_any(self)
    }
}

impl<'de> de::Visitor<'de> for Bounded<'_> {
    type Value = Json;
    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a JSON value")
    }
    fn visit_unit<E>(self) -> Result<Json, E> {
        Ok(Json::Null)
    }
    fn visit_bool<E>(self, value: bool) -> Result<Json, E> {
        Ok(json!(value))
    }
    fn visit_i64<E>(self, value: i64) -> Result<Json, E> {
        Ok(json!(value))
    }
    fn visit_u64<E>(self, value: u64) -> Result<Json, E> {
        Ok(json!(value))
    }
    fn visit_f64<E>(self, value: f64) -> Result<Json, E> {
        Ok(json!(value))
    }
    fn visit_str<E>(self, value: &str) -> Result<Json, E> {
        Ok(json!(value))
    }
    fn visit_seq<A: de::SeqAccess<'de>>(self, mut items: A) -> Result<Json, A::Error> {
        let mut list = Vec::new();
        while let Some(item) = items.next_element_seed(Bounded(self.0, self.1 + 1))? {
            list.push(item);
        }
        Ok(Json::Array(list))
    }
    fn visit_map<A: de::MapAccess<'de>>(self, mut fields: A) -> Result<Json, A::Error> {
        let mut object = serde_json::Map::new();
        while let Some(key) = fields.next_key()? {
            object.insert(key, fields.next_value_seed(Bounded(self.0, self.1 + 1))?);
        }
        Ok(Json::Object(object))
    }
}

#[derive(Default)]
struct BoundaryBudget {
    values: usize,
    bytes: usize,
}
impl BoundaryBudget {
    fn consume(&mut self, bytes: usize, depth: usize) -> Result<(), RuntimeError> {
        self.values += 1;
        self.bytes = self.bytes.saturating_add(bytes);
        if depth > 64 || self.values > 100_000 || self.bytes > 4 * 1024 * 1024 {
            Err(RuntimeError(
                "UBI-R0003: native boundary resource limit".into(),
            ))
        } else {
            Ok(())
        }
    }
    fn check(&mut self, value: &Json, depth: usize) -> Result<(), RuntimeError> {
        self.consume(value.as_str().map_or(0, str::len), depth)?;
        match value {
            Json::Array(items) => {
                for item in items {
                    self.check(item, depth + 1)?;
                }
            }
            Json::Object(fields) => {
                for (key, value) in fields {
                    self.bytes = self.bytes.saturating_add(key.len());
                    self.check(value, depth + 1)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

fn encode(value: &Value, budget: &mut BoundaryBudget, depth: usize) -> Result<Json, RuntimeError> {
    budget.consume(
        match value {
            Value::String(s) => s.len(),
            _ => 0,
        },
        depth,
    )?;
    Ok(match value {
        Value::Int(n) => json!(n),
        Value::Float(n) if n.is_nan() => json!("NaN"),
        Value::Float(n) if *n == f64::INFINITY => json!("+Infinity"),
        Value::Float(n) if *n == f64::NEG_INFINITY => json!("-Infinity"),
        Value::Float(n) if *n == 0.0 && n.is_sign_negative() => json!("-0"),
        Value::Float(n) => json!(n),
        Value::Bool(b) => json!(b),
        Value::String(s) => json!(s),
        Value::Unit => Json::Null,
        Value::Record { fields, .. } => Json::Object(
            fields
                .iter()
                .map(|(key, value)| {
                    budget.bytes = budget.bytes.saturating_add(key.len());
                    Ok((key.clone(), encode(value, budget, depth + 1)?))
                })
                .collect::<Result<_, RuntimeError>>()?,
        ),
        Value::List { elements, .. } | Value::Tuple { elements, .. } => Json::Array(
            elements
                .iter()
                .map(|v| encode(v, budget, depth + 1))
                .collect::<Result<_, _>>()?,
        ),
        Value::Enum { tag, values, .. } => json!({"tag": tag.as_str(), "values": values.iter()
            .map(|v| encode(v, budget, depth + 1)).collect::<Result<Vec<_>, _>>()?}),
        Value::Option { value: None, .. } => json!({"tag":"None"}),
        Value::Option { value: Some(v), .. } => {
            json!({"tag":"Some", "value":encode(v, budget, depth + 1)?})
        }
        Value::Map { entries, .. } => Json::Array(
            entries
                .entries()
                .iter()
                .map(|(k, v)| {
                    Ok(json!([
                        encode(k, budget, depth + 1)?,
                        encode(v, budget, depth + 1)?
                    ]))
                })
                .collect::<Result<_, RuntimeError>>()?,
        ),
        _ => {
            return Err(RuntimeError(
                "native exports cannot return functions, ranges or capabilities".into(),
            ))
        }
    })
}
