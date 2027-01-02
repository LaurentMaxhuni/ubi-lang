use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::Arc;

use crate::diagnostics::{sort_diagnostics, Diagnostic, RelatedDiagnostic};
use crate::parse_cache::ParseCache;
use crate::parser::{
    Block, Declaration, Expr, ExprKind, Function, Identifier, MatchArm, Module, Parameter,
    ParseError, Pattern, PatternKind, StatementKind, Type, TypeParameter,
};
use crate::source::{resolve_import_id, SourceSet};
use crate::span::Span;

pub(crate) type FunctionKey = (String, String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum CapabilityKind {
    Console,
    Storage,
    Http,
}

impl CapabilityKind {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Console => "console",
            Self::Storage => "storage",
            Self::Http => "http",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum ValueType {
    Int,
    Float,
    Bool,
    String,
    Unit,
    Tuple(usize),
    Record(usize),
    List(usize),
    Option(usize),
    Map(usize),
    Capability(CapabilityKind),
    Enum(usize),
    Function(usize),
    Parameter(usize),
    Range,
    Never,
    Error,
}

impl ValueType {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Int => "int",
            Self::Float => "float",
            Self::Bool => "bool",
            Self::String => "string",
            Self::Unit => "unit",
            Self::Tuple(_) => "tuple",
            Self::Record(_) => "record",
            Self::List(_) => "List",
            Self::Option(_) => "Option",
            Self::Map(_) => "Map",
            Self::Capability(CapabilityKind::Console) => "Console",
            Self::Capability(CapabilityKind::Storage) => "Storage",
            Self::Capability(CapabilityKind::Http) => "Http",
            Self::Enum(_) => "enum",
            Self::Function(_) => "function",
            Self::Parameter(_) => "type parameter",
            Self::Range => "range",
            Self::Never => "never",
            Self::Error => "<error>",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Constraint {
    Equatable,
    Comparable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TypeInfo {
    Parameter {
        key: FunctionKey,
        name: String,
        bound: Option<Constraint>,
    },
    List(ValueType),
    Tuple(Vec<ValueType>),
    Option(ValueType),
    Map {
        key: ValueType,
        value: ValueType,
    },
    Enum {
        key: FunctionKey,
        exported: bool,
        arguments: Vec<ValueType>,
        variants: BTreeMap<String, Vec<ValueType>>,
    },
    Function {
        parameters: Vec<ValueType>,
        return_type: ValueType,
    },
}

/// Every type in the project. Generic expansion stops once the table is full.
struct TypeTable {
    infos: Vec<TypeInfo>,
    limit: usize,
}

impl TypeTable {
    /// Larger projects declare more types. The ceiling keeps expansion finite.
    fn for_project(modules: &BTreeMap<String, Arc<Module>>) -> Self {
        let declarations: usize = modules.values().map(|m| m.declarations.len()).sum();
        Self {
            infos: Vec::new(),
            limit: (4096 + 4 * declarations).min(65_536),
        }
    }

    fn is_full(&self, records: &[RecordInfo]) -> bool {
        records.len() + self.infos.len() > self.limit
    }
}

impl std::ops::Deref for TypeTable {
    type Target = Vec<TypeInfo>;

    fn deref(&self) -> &Self::Target {
        &self.infos
    }
}

impl std::ops::DerefMut for TypeTable {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.infos
    }
}

fn intern_type(types: &mut TypeTable, info: TypeInfo) -> ValueType {
    let id = types.iter().position(|ty| *ty == info).unwrap_or_else(|| {
        types.push(info.clone());
        types.len() - 1
    });
    match info {
        TypeInfo::Parameter { .. } => ValueType::Parameter(id),
        TypeInfo::List(_) => ValueType::List(id),
        TypeInfo::Tuple(_) => ValueType::Tuple(id),
        TypeInfo::Option(_) => ValueType::Option(id),
        TypeInfo::Map { .. } => ValueType::Map(id),
        TypeInfo::Enum { .. } => ValueType::Enum(id),
        TypeInfo::Function { .. } => ValueType::Function(id),
    }
}

pub const BUILTINS: &[&str] = &[
    "range",
    "mapEmpty",
    "mapSet",
    "mapGet",
    "mapHas",
    "mapRemove",
    "mapKeys",
    "mapValues",
    "consoleLog",
    "storageGet",
    "storageSet",
    "storageRemove",
    "storageGetAsync",
    "storageSetAsync",
    "storageRemoveAsync",
    "httpGet",
    "httpRequest",
    "length",
    "append",
    "set",
    "map",
    "filter",
    "find",
    "anyMatch",
    "allMatch",
    "countWhere",
    "findIndex",
    "sliceList",
    "concatLists",
    "fold",
    "contains",
    "startsWith",
    "endsWith",
    "trim",
    "split",
    "join",
    "replace",
    "slice",
    "abs",
    "min",
    "max",
    "clamp",
    "floor",
    "ceil",
    "round",
    "sqrt",
    "sin",
    "cos",
    "tan",
    "log",
    "exp",
    "pow",
    "toFloat",
    "toInt",
    "parseInt",
    "parseFloat",
    "toString",
    "jsonEncode",
    "jsonDecode",
    "jsonDecodeAt",
    "refine",
    "asciiLower",
    "asciiUpper",
    "reverseString",
    "indexOf",
    "lastIndexOf",
    "reverseList",
    "sortedInts",
    "isLeapYear",
    "daysInMonth",
];
pub(crate) fn builtin_name(name: &str) -> bool {
    BUILTINS.contains(&name)
}

#[derive(Debug, Clone)]
pub(crate) struct Signature {
    pub(crate) asynchronous: bool,
    pub(crate) type_parameters: Vec<ValueType>,
    pub(crate) parameters: Vec<ValueType>,
    pub(crate) return_type: Option<ValueType>,
    effects: Vec<String>,
    name_span: Span,
}

impl Signature {
    /// Whether callers in other modules see the same function.
    fn same_interface(&self, other: &Self) -> bool {
        self.asynchronous == other.asynchronous
            && self.type_parameters == other.type_parameters
            && self.parameters == other.parameters
            && self.return_type == other.return_type
            && self.effects == other.effects
    }
}

#[derive(Debug, Clone)]
struct ModuleEdges {
    from: String,
    to: String,
    span: Span,
}

pub(crate) struct Analysis {
    pub(crate) types: Vec<TypeInfo>,
    pub(crate) diagnostics: Vec<Diagnostic>,
    pub(crate) modules: BTreeMap<String, Arc<Module>>,
    pub(crate) module_symbols: BTreeMap<String, BTreeMap<String, FunctionKey>>,
    pub(crate) signatures: BTreeMap<FunctionKey, Signature>,
    pub(crate) facts: BTreeMap<FunctionKey, Arc<FunctionFacts>>,
    pub(crate) records: Vec<RecordInfo>,
    pub(crate) record_keys: BTreeMap<FunctionKey, usize>,
    field_calls: BTreeSet<Span>,
    calls: BTreeMap<String, Arc<ModuleCalls>>,
}

/// One module before and after its calls were resolved.
struct ModuleCalls {
    parsed: Arc<Module>,
    resolved: Arc<Module>,
    layouts: Arc<BTreeMap<String, Layout>>,
    edges: Vec<(FunctionKey, Vec<FunctionKey>)>,
    dot_calls: BTreeSet<Span>,
}

/// What checking one function body established.
pub(crate) struct FunctionFacts {
    pub(crate) expression_types: BTreeMap<Span, ValueType>,
    pub(crate) reference_targets: BTreeMap<Span, FunctionKey>,
    /// Uses and declarations of local bindings, with the declaration's start.
    pub(crate) locals: BTreeMap<Span, usize>,
    inferred_return: Option<ValueType>,
    /// Sizes of the type and record tables before and after the check.
    before: TableSizes,
    after: TableSizes,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct TableSizes {
    types: usize,
    records: usize,
}

impl TableSizes {
    fn of(types: &[TypeInfo], records: &[RecordInfo]) -> Self {
        Self {
            types: types.len(),
            records: records.len(),
        }
    }
}

/// The last analysis without errors, compared with the one in progress.
///
/// Type ids are positions in tables that only grow. An earlier result means the
/// same thing now if the function sees the same names and both tables start the
/// same way, up to the sizes they had when the function was checked.
struct Reuse<'a> {
    previous: &'a Analysis,
    modules: BTreeSet<String>,
    functions: BTreeSet<FunctionKey>,
    /// How far the tables of both analyses agree.
    shared: TableSizes,
}

impl<'a> Reuse<'a> {
    /// Keep only modules whose own and imported declarations are unchanged.
    fn compare_interfaces(
        &mut self,
        module_symbols: &BTreeMap<String, BTreeMap<String, FunctionKey>>,
        signatures: &BTreeMap<FunctionKey, Signature>,
        record_keys: &BTreeMap<FunctionKey, usize>,
    ) {
        let previous = self.previous;
        self.modules.retain(|id| {
            module_symbols[id].values().all(|key| {
                record_keys.get(key) == previous.record_keys.get(key)
                    && match (signatures.get(key), previous.signatures.get(key)) {
                        (None, None) => true,
                        (Some(new), Some(old)) if new.return_type.is_none() && key.0 == *id => {
                            // The body decides this return type, and it is unchanged.
                            new.same_interface(&Signature {
                                return_type: None,
                                ..old.clone()
                            })
                        }
                        (Some(new), Some(old)) => new.same_interface(old),
                        _ => false,
                    }
            })
        });
    }

    fn compare_tables(&mut self, types: &[TypeInfo], records: &[RecordInfo]) {
        fn extend<T: PartialEq>(shared: &mut usize, new: &[T], old: &[T]) {
            *shared += new[*shared..]
                .iter()
                .zip(&old[*shared..])
                .take_while(|(new, old)| new == old)
                .count();
        }
        extend(&mut self.shared.types, types, &self.previous.types);
        extend(&mut self.shared.records, records, &self.previous.records);
    }

    /// The earlier result for a function, after adding the types it added then.
    fn facts(
        &mut self,
        key: &FunctionKey,
        types: &mut TypeTable,
        records: &mut Vec<RecordInfo>,
    ) -> Option<Arc<FunctionFacts>> {
        if !self.modules.contains(&key.0) {
            return None;
        }
        self.compare_tables(types, records);
        let facts = self.previous.facts.get(key)?;
        let (before, after) = (facts.before, facts.after);
        if before.types > self.shared.types
            || before.records > self.shared.records
            || types.is_full(records)
        {
            return None;
        }
        if before != after {
            if TableSizes::of(types, records) != before || after.types + after.records > types.limit
            {
                return None;
            }
            types.extend_from_slice(&self.previous.types[before.types..after.types]);
            records.extend_from_slice(&self.previous.records[before.records..after.records]);
        }
        self.functions.insert(key.clone());
        Some(Arc::clone(facts))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RecordInfo {
    pub(crate) bounds: Option<crate::parser::Bounds>,
    pub(crate) key: FunctionKey,
    pub(crate) exported: bool,
    pub(crate) arguments: Vec<ValueType>,
    pub(crate) fields: BTreeMap<String, ValueType>,
}

pub(crate) fn contains_function(ty: ValueType, records: &[RecordInfo], types: &[TypeInfo]) -> bool {
    let mut pending = vec![ty];
    let mut visited = BTreeSet::new();
    while let Some(ty) = pending.pop() {
        if !visited.insert(ty) {
            continue;
        }
        match ty {
            ValueType::Tuple(id) => {
                if let TypeInfo::Tuple(elements) = &types[id] {
                    pending.extend(elements.iter().copied());
                }
            }
            ValueType::Function(_) => return true,
            ValueType::Record(id) => {
                pending.extend(records[id].arguments.iter().copied());
                pending.extend(records[id].fields.values().copied());
            }
            ValueType::Enum(id) => {
                if let TypeInfo::Enum {
                    arguments,
                    variants,
                    ..
                } = &types[id]
                {
                    pending.extend(arguments.iter().copied());
                    pending.extend(variants.values().flatten().copied());
                }
            }
            ValueType::List(id) | ValueType::Option(id) => {
                if let TypeInfo::List(inner) | TypeInfo::Option(inner) = types[id] {
                    pending.push(inner);
                }
            }
            ValueType::Map(id) => {
                if let TypeInfo::Map { key, value } = types[id] {
                    pending.extend([key, value]);
                }
            }
            _ => {}
        }
    }
    false
}

fn is_comparable(ty: ValueType, types: &[TypeInfo]) -> bool {
    match ty {
        ValueType::Int | ValueType::Float => true,
        ValueType::Parameter(id) => matches!(
            types[id],
            TypeInfo::Parameter {
                bound: Some(Constraint::Comparable),
                ..
            }
        ),
        _ => false,
    }
}

fn is_equatable(ty: ValueType, records: &[RecordInfo], types: &[TypeInfo]) -> bool {
    let mut pending = vec![ty];
    let mut visited = BTreeSet::new();
    while let Some(ty) = pending.pop() {
        if !visited.insert(ty) {
            continue;
        }
        match ty {
            ValueType::Parameter(id) => {
                if !matches!(types[id], TypeInfo::Parameter { bound: Some(_), .. }) {
                    return false;
                }
            }
            ValueType::Function(_) | ValueType::Range | ValueType::Capability(_) => return false,
            ValueType::Tuple(id) => {
                if let TypeInfo::Tuple(elements) = &types[id] {
                    pending.extend(elements.iter().copied());
                }
            }
            ValueType::List(id) | ValueType::Option(id) => match types[id] {
                TypeInfo::List(inner) | TypeInfo::Option(inner) => pending.push(inner),
                _ => unreachable!(),
            },
            ValueType::Map(id) => {
                if let TypeInfo::Map { key, value } = types[id] {
                    pending.extend([key, value]);
                }
            }
            ValueType::Record(id) => {
                pending.extend(records[id].arguments.iter().copied());
                pending.extend(records[id].fields.values().copied());
            }
            ValueType::Enum(id) => {
                let TypeInfo::Enum {
                    arguments,
                    variants,
                    ..
                } = &types[id]
                else {
                    unreachable!()
                };
                pending.extend(arguments.iter().copied());
                pending.extend(variants.values().flatten().copied());
            }
            ValueType::Error
            | ValueType::Int
            | ValueType::Float
            | ValueType::Bool
            | ValueType::String
            | ValueType::Unit
            | ValueType::Never => {}
        }
    }
    true
}

#[cfg(test)]
pub(crate) fn check(sources: &SourceSet) -> Vec<Diagnostic> {
    analyze(sources).diagnostics
}

/// Dot calls resolve to functions before types are known. The checker reports
/// receivers whose own callback field has that name, then analysis repeats with
/// those calls left as field calls. Each pass must find a new one to continue.
#[cfg(test)]
pub(crate) fn analyze(sources: &SourceSet) -> Analysis {
    analyze_passes(sources, &ParseCache::default(), None, &mut BTreeSet::new())
}

/// Analyze a project, checking again only the functions that an edit since the
/// last analysis without errors can affect. `checked` receives their names.
pub(crate) fn analyze_reusing(
    sources: &SourceSet,
    parses: &ParseCache,
    checked: &mut BTreeSet<FunctionKey>,
) -> Arc<Analysis> {
    let previous = parses.last_valid();
    let analysis = Arc::new(analyze_passes(
        sources,
        parses,
        previous.as_deref(),
        checked,
    ));
    if analysis.diagnostics.is_empty() {
        parses.keep(&analysis);
    }
    analysis
}

fn analyze_passes(
    sources: &SourceSet,
    parses: &ParseCache,
    previous: Option<&Analysis>,
    checked: &mut BTreeSet<FunctionKey>,
) -> Analysis {
    let mut field_calls = BTreeSet::new();
    for _ in 0..MAX_FIELD_CALL_PASSES {
        let known = field_calls.len();
        let analysis = analyze_with(sources, parses, &mut field_calls, previous, checked);
        if field_calls.len() == known {
            return analysis;
        }
    }
    let mut analysis = analyze_with(sources, parses, &mut field_calls, previous, checked);
    if let Some(span) = field_calls.into_iter().next() {
        analysis.diagnostics.push(Diagnostic::error(
            "UBI0090",
            "Too many nested callback field calls",
            span,
        ));
        sort_diagnostics(&mut analysis.diagnostics);
    }
    analysis
}

const MAX_FIELD_CALL_PASSES: usize = 16;
const MAX_GENERIC_INSTANCES: usize = 4096;

fn analyze_with(
    sources: &SourceSet,
    parses: &ParseCache,
    field_calls: &mut BTreeSet<Span>,
    previous: Option<&Analysis>,
    checked: &mut BTreeSet<FunctionKey>,
) -> Analysis {
    let mut diagnostics = Vec::new();
    let mut modules = BTreeMap::<String, Arc<Module>>::new();

    for file in sources.iter() {
        let text = match file.text() {
            Ok(text) => text,
            Err(error) => {
                diagnostics.push(lexical_diagnostic(error));
                continue;
            }
        };
        match parses.module(file, text) {
            Ok(module) => {
                modules.insert(file.id().to_owned(), module);
            }
            Err(error) => diagnostics.push(parse_diagnostic(error)),
        }
    }
    if !diagnostics.is_empty() {
        sort_diagnostics(&mut diagnostics);
        return Analysis {
            types: Vec::new(),
            diagnostics,
            modules,
            module_symbols: BTreeMap::new(),
            signatures: BTreeMap::new(),
            facts: BTreeMap::new(),
            records: Vec::new(),
            record_keys: BTreeMap::new(),
            field_calls: BTreeSet::new(),
            calls: BTreeMap::new(),
        };
    }

    let mut module_symbols = BTreeMap::new();
    let mut module_edges = Vec::new();
    resolve_imports(
        sources,
        &modules,
        &mut module_symbols,
        &mut module_edges,
        &mut diagnostics,
    );
    report_import_cycles(modules.keys(), &module_edges, &mut diagnostics);
    if !diagnostics.is_empty() {
        sort_diagnostics(&mut diagnostics);
        return Analysis {
            types: Vec::new(),
            diagnostics,
            modules,
            module_symbols,
            signatures: BTreeMap::new(),
            facts: BTreeMap::new(),
            records: Vec::new(),
            record_keys: BTreeMap::new(),
            field_calls: BTreeSet::new(),
            calls: BTreeMap::new(),
        };
    }

    let mut types = TypeTable::for_project(&modules);
    let (mut records, record_keys) =
        collect_records(&modules, &mut module_symbols, &mut types, &mut diagnostics);
    let mut reuse = previous.map(|previous| Reuse {
        previous,
        modules: BTreeSet::new(),
        functions: BTreeSet::new(),
        shared: TableSizes::default(),
    });
    let calls = resolve_calls(
        &mut modules,
        &module_symbols,
        field_calls,
        reuse.as_mut(),
        &mut diagnostics,
    );
    let starting_field_calls = field_calls.clone();
    let dot_calls: BTreeSet<Span> = calls
        .values()
        .flat_map(|calls| calls.dot_calls.iter().cloned())
        .collect();
    let mut call_graph: BTreeMap<_, _> = calls
        .values()
        .flat_map(|calls| calls.edges.iter().cloned())
        .collect();
    let (functions, mut signatures) = collect_signatures(
        &modules,
        &module_symbols,
        &mut records,
        &record_keys,
        &mut types,
        &mut diagnostics,
    );
    call_graph.retain(|key, edges| {
        edges.retain(|target| functions.contains_key(target));
        functions.contains_key(key)
    });
    if let Some(reuse) = &mut reuse {
        reuse.compare_interfaces(&module_symbols, &signatures, &record_keys);
    }
    let components = strongly_connected_components(&call_graph);
    let mut facts = BTreeMap::new();

    for component in components.into_iter().rev() {
        let recursive = component.len() > 1
            || component
                .first()
                .is_some_and(|key| call_graph.get(key).is_some_and(|edges| edges.contains(key)));
        for key in component {
            let Some(function) = functions.get(&key).copied() else {
                continue;
            };
            let Some(signature) = signatures.get(&key).cloned() else {
                continue;
            };
            if recursive && signature.return_type.is_none() {
                diagnostics.push(Diagnostic::error(
                    "UBI0021",
                    "Recursive functions require an explicit return annotation",
                    signature.name_span.clone(),
                ));
            }

            let known = reuse
                .as_mut()
                .and_then(|reuse| reuse.facts(&key, &mut types, &mut records));
            let function_facts = known.unwrap_or_else(|| {
                checked.insert(key.clone());
                let (facts, mut function_diagnostics) = check_function(
                    &key,
                    function,
                    &signature,
                    &signatures,
                    &module_symbols,
                    &mut records,
                    &record_keys,
                    &mut types,
                    &dot_calls,
                    field_calls,
                );
                diagnostics.append(&mut function_diagnostics);
                Arc::new(facts)
            });
            if signature.return_type.is_none() {
                if let Some(return_type) = function_facts
                    .inferred_return
                    .filter(|ty| *ty != ValueType::Error)
                {
                    if let Some(signature) = signatures.get_mut(&key) {
                        signature.return_type = Some(return_type);
                    }
                }
            }
            facts.insert(key, function_facts);
        }
    }

    let reused = reuse.map(|reuse| reuse.functions).unwrap_or_default();
    materialize_calls(
        &signatures,
        &facts,
        &reused,
        &mut records,
        &mut types,
        &mut diagnostics,
    );
    if let Some(declaration) = modules
        .values()
        .next()
        .and_then(|module| module.declarations.first())
    {
        let span = match declaration {
            Declaration::Function(v) => &v.span,
            Declaration::Record(v) => &v.span,
            Declaration::Enum(v) => &v.span,
        };
        validate_instantiated_aggregates(&records, &types, &record_keys, &mut diagnostics, span);
    }
    sort_diagnostics(&mut diagnostics);
    let mut analysis = Analysis {
        types: types.infos,
        diagnostics,
        modules,
        module_symbols,
        signatures,
        facts,
        records,
        record_keys,
        field_calls: starting_field_calls,
        calls,
    };
    analysis
        .diagnostics
        .extend(crate::effects::check(&analysis, &reused));
    sort_diagnostics(&mut analysis.diagnostics);
    analysis
}

fn lexical_diagnostic(error: crate::lexer::LexError) -> Diagnostic {
    Diagnostic::error(&error.code, error.message, error.primary)
}

fn parse_diagnostic(error: ParseError) -> Diagnostic {
    Diagnostic::error(&error.code, error.message, error.primary)
}

fn resolve_imports(
    sources: &SourceSet,
    modules: &BTreeMap<String, Arc<Module>>,
    module_symbols: &mut BTreeMap<String, BTreeMap<String, FunctionKey>>,
    edges: &mut Vec<ModuleEdges>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for (source_id, module) in modules {
        let symbols = module_symbols.entry(source_id.clone()).or_default();
        let mut imported_names = BTreeSet::new();
        let mut duplicate_spans = BTreeSet::new();
        for import in &module.imports {
            for imported in &import.names {
                if builtin_name(&imported.name) {
                    diagnostics.push(Diagnostic::error(
                        "UBI0011",
                        "Reserved prelude name",
                        imported.span.clone(),
                    ));
                    continue;
                }
                if !imported_names.insert(imported.name.clone()) {
                    diagnostics.push(Diagnostic::error(
                        "UBI0011",
                        format!("Duplicate imported name: {}", imported.name),
                        imported.span.clone(),
                    ));
                    duplicate_spans.insert((imported.span.start, imported.span.end));
                }
            }
        }
        for import in &module.imports {
            let target_id = match resolve_import_id(source_id, &import.path) {
                Ok(target_id) => target_id,
                Err(()) => {
                    diagnostics.push(Diagnostic::error(
                        "UBI0012",
                        format!("Invalid relative module path: {}", import.path),
                        import.path_span.clone(),
                    ));
                    continue;
                }
            };
            if sources.get(&target_id).is_none() || !modules.contains_key(&target_id) {
                diagnostics.push(Diagnostic::error(
                    "UBI0012",
                    format!("Module not supplied: {target_id}"),
                    import.path_span.clone(),
                ));
                continue;
            }
            edges.push(ModuleEdges {
                from: source_id.clone(),
                to: target_id.clone(),
                span: import.path_span.clone(),
            });

            for imported in &import.names {
                if duplicate_spans.contains(&(imported.span.start, imported.span.end)) {
                    continue;
                }
                match modules[&target_id].declarations.iter().find(
                    |declaration| match declaration {
                        Declaration::Function(value) => {
                            value.name.name == imported.name && value.exported
                        }
                        Declaration::Record(value) => {
                            value.name.name == imported.name && value.exported
                        }
                        Declaration::Enum(value) => {
                            value.name.name == imported.name && value.exported
                        }
                    },
                ) {
                    Some(_) => {
                        symbols.insert(
                            imported.name.clone(),
                            (target_id.clone(), imported.name.clone()),
                        );
                    }
                    _ => diagnostics.push(Diagnostic::error(
                        "UBI0012",
                        format!("Module does not export `{}`", imported.name),
                        imported.span.clone(),
                    )),
                }
            }
        }
    }
}

fn report_import_cycles<'a>(
    source_ids: impl Iterator<Item = &'a String>,
    edges: &[ModuleEdges],
    diagnostics: &mut Vec<Diagnostic>,
) {
    let ids: Vec<String> = source_ids.cloned().collect();
    let positions: BTreeMap<&str, usize> = ids
        .iter()
        .enumerate()
        .map(|(index, id)| (id.as_str(), index))
        .collect();
    let mut reachable = vec![vec![false; ids.len()]; ids.len()];
    let mut self_edges = BTreeSet::new();
    for (index, row) in reachable.iter_mut().enumerate() {
        row[index] = true;
    }
    for edge in edges {
        let (Some(&from), Some(&to)) = (
            positions.get(edge.from.as_str()),
            positions.get(edge.to.as_str()),
        ) else {
            continue;
        };
        reachable[from][to] = true;
        if from == to {
            self_edges.insert(from);
        }
    }
    for pivot in 0..ids.len() {
        let pivot_row = reachable[pivot].clone();
        for row in &mut reachable {
            if !row[pivot] {
                continue;
            }
            for (is_reachable, through_pivot) in row.iter_mut().zip(&pivot_row) {
                *is_reachable |= *through_pivot;
            }
        }
    }

    let mut assigned = BTreeSet::new();
    for (index, reachable_from_index) in reachable.iter().enumerate() {
        if assigned.contains(&index) {
            continue;
        }
        let component: BTreeSet<usize> = reachable_from_index
            .iter()
            .enumerate()
            .filter(|(other, is_reachable)| **is_reachable && reachable[*other][index])
            .map(|(other, _)| other)
            .collect();
        assigned.extend(component.iter().copied());
        let cyclic = component.len() > 1 || self_edges.contains(&index);
        if !cyclic {
            continue;
        }

        let mut cycle_edges: Vec<&ModuleEdges> = edges
            .iter()
            .filter(|edge| {
                let (Some(&from), Some(&to)) = (
                    positions.get(edge.from.as_str()),
                    positions.get(edge.to.as_str()),
                ) else {
                    return false;
                };
                component.contains(&from) && component.contains(&to)
            })
            .collect();
        cycle_edges.sort_by(|left, right| {
            left.from
                .cmp(&right.from)
                .then_with(|| left.span.start.cmp(&right.span.start))
                .then_with(|| left.span.end.cmp(&right.span.end))
        });
        let Some(primary) = cycle_edges.first() else {
            continue;
        };
        let mut diagnostic =
            Diagnostic::error("UBI0012", "Import cycle detected", primary.span.clone());
        diagnostic.related = cycle_edges
            .iter()
            .skip(1)
            .map(|edge| RelatedDiagnostic {
                span: edge.span.clone(),
                message: "Other import edge in this cycle".to_owned(),
            })
            .collect();
        diagnostics.push(diagnostic);
    }
}

fn generic_parameters(
    key: &FunctionKey,
    names: &[TypeParameter],
    types: &mut TypeTable,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<ValueType> {
    let mut seen = BTreeSet::new();
    names
        .iter()
        .map(|parameter| {
            if !seen.insert(parameter.name.clone()) {
                diagnostics.push(Diagnostic::error(
                    "UBI0011",
                    "Duplicate type parameter",
                    parameter.span.clone(),
                ));
            }
            if matches!(
                parameter.name.as_str(),
                "List"
                    | "Option"
                    | "Result"
                    | "Map"
                    | "Console"
                    | "Storage"
                    | "Http"
                    | "HostError"
                    | "int"
                    | "float"
                    | "bool"
                    | "string"
                    | "unit"
            ) {
                diagnostics.push(Diagnostic::error(
                    "UBI0020",
                    "Reserved type parameter name",
                    parameter.span.clone(),
                ));
            }
            let bound = match &parameter.bound {
                Some(bound) if bound.name == "Equatable" => Some(Constraint::Equatable),
                Some(bound) if bound.name == "Comparable" => Some(Constraint::Comparable),
                Some(bound) => {
                    diagnostics.push(Diagnostic::error(
                        "UBI0020",
                        format!("Unknown type parameter constraint: {}", bound.name),
                        bound.span.clone(),
                    ));
                    None
                }
                None => None,
            };
            intern_type(
                types,
                TypeInfo::Parameter {
                    key: key.clone(),
                    name: parameter.name.clone(),
                    bound,
                },
            )
        })
        .collect()
}

fn collect_records(
    modules: &BTreeMap<String, Arc<Module>>,
    module_symbols: &mut BTreeMap<String, BTreeMap<String, FunctionKey>>,
    types: &mut TypeTable,
    diagnostics: &mut Vec<Diagnostic>,
) -> (Vec<RecordInfo>, BTreeMap<FunctionKey, usize>) {
    let mut records = Vec::new();
    let mut keys = BTreeMap::new();
    let result_key = (String::new(), "Result".to_owned());
    let result_t = intern_type(
        types,
        TypeInfo::Parameter {
            key: result_key.clone(),
            name: "T".to_owned(),
            bound: None,
        },
    );
    let result_e = intern_type(
        types,
        TypeInfo::Parameter {
            key: result_key.clone(),
            name: "E".to_owned(),
            bound: None,
        },
    );
    types.push(TypeInfo::Enum {
        key: result_key,
        exported: true,
        arguments: vec![result_t, result_e],
        variants: BTreeMap::from([
            ("Ok".to_owned(), vec![result_t]),
            ("Err".to_owned(), vec![result_e]),
        ]),
    });
    types.push(TypeInfo::Enum {
        key: (String::new(), "HostError".to_owned()),
        exported: true,
        arguments: vec![],
        variants: BTreeMap::from([
            ("Failure".to_owned(), vec![ValueType::String]),
            ("Decode".to_owned(), vec![ValueType::String]),
            ("Cancelled".to_owned(), vec![ValueType::String]),
        ]),
    });
    for (source_id, module) in modules {
        let symbols = module_symbols.entry(source_id.clone()).or_default();
        for declaration in &module.declarations {
            let name = match declaration {
                Declaration::Function(value) => &value.name,
                Declaration::Record(value) => &value.name,
                Declaration::Enum(value) => &value.name,
            };
            if symbols.contains_key(&name.name)
                || builtin_name(&name.name)
                || matches!(
                    name.name.as_str(),
                    "List"
                        | "Option"
                        | "Result"
                        | "Map"
                        | "Console"
                        | "Storage"
                        | "Http"
                        | "HostError"
                )
            {
                diagnostics.push(Diagnostic::error(
                    "UBI0011",
                    format!("Duplicate or reserved declaration: {}", name.name),
                    name.span.clone(),
                ));
                continue;
            }
            let key = (source_id.clone(), name.name.clone());
            symbols.insert(name.name.clone(), key.clone());
            if let Declaration::Record(record) = declaration {
                let arguments =
                    generic_parameters(&key, &record.type_parameters, types, diagnostics);
                keys.insert(key.clone(), records.len());
                records.push(RecordInfo {
                    bounds: record.bounds,
                    key: key.clone(),
                    exported: record.exported,
                    arguments,
                    fields: BTreeMap::new(),
                });
            }
            if let Declaration::Enum(value) = declaration {
                let arguments =
                    generic_parameters(&key, &value.type_parameters, types, diagnostics);
                types.push(TypeInfo::Enum {
                    key,
                    exported: value.exported,
                    arguments,
                    variants: BTreeMap::new(),
                });
            }
        }
    }
    let templates: Vec<_> = records
        .iter()
        .enumerate()
        .map(|(id, r)| (id, r.key.clone()))
        .collect();
    for (id, key) in &templates {
        let declaration = modules[&key.0]
            .declarations
            .iter()
            .find_map(|d| match d {
                Declaration::Record(v) if v.name.name == key.1 => Some(v),
                _ => None,
            })
            .unwrap();
        let parameters = records[*id].arguments.clone();
        let mut fields = BTreeMap::new();
        for field in &declaration.fields {
            let ty = type_from_syntax(
                &field.ty,
                &key.0,
                module_symbols,
                &keys,
                &parameters,
                &mut records,
                types,
                diagnostics,
            );
            if fields.insert(field.name.name.clone(), ty).is_some() {
                diagnostics.push(Diagnostic::error(
                    "UBI0030",
                    "Duplicate record field",
                    field.name.span.clone(),
                ));
            }
        }
        records[*id].fields = fields;
    }
    let enums: Vec<_> = types
        .iter()
        .enumerate()
        .filter_map(|(id, info)| match info {
            TypeInfo::Enum { key, .. } if !key.0.is_empty() => Some((id, key.clone())),
            _ => None,
        })
        .collect();
    for (id, key) in &enums {
        // Only declaration templates are populated from syntax.
        let template = enum_type(types, key).unwrap();
        if *id != template {
            continue;
        }
        let declaration = modules[&key.0]
            .declarations
            .iter()
            .find_map(|d| match d {
                Declaration::Enum(v) if v.name.name == key.1 => Some(v),
                _ => None,
            })
            .unwrap();
        let TypeInfo::Enum { arguments, .. } = &types[*id] else {
            unreachable!()
        };
        let parameters = arguments.clone();
        let mut variants = BTreeMap::new();
        for variant in &declaration.variants {
            let payloads = variant
                .payloads
                .iter()
                .map(|ty| {
                    type_from_syntax(
                        ty,
                        &key.0,
                        module_symbols,
                        &keys,
                        &parameters,
                        &mut records,
                        types,
                        diagnostics,
                    )
                })
                .collect();
            if variants
                .insert(variant.name.name.clone(), payloads)
                .is_some()
            {
                diagnostics.push(Diagnostic::error(
                    "UBI0011",
                    "Duplicate enum variant",
                    variant.name.span.clone(),
                ));
            }
        }
        let TypeInfo::Enum {
            variants: target, ..
        } = &mut types[*id]
        else {
            unreachable!()
        };
        *target = variants;
    }
    if let Err(error) = refresh_nominals(&keys, &mut records, types) {
        if error == SubstitutionError::Limit {
            if let Some(module) = modules.values().next() {
                if let Some(decl) = module.declarations.first() {
                    let span = match decl {
                        Declaration::Function(v) => &v.span,
                        Declaration::Record(v) => &v.span,
                        Declaration::Enum(v) => &v.span,
                    };
                    diagnostics.push(substitution_diagnostic(error, span));
                }
            }
        }
    }
    for (id, key) in templates {
        if !records[id].exported {
            continue;
        }
        let declaration = modules[&key.0]
            .declarations
            .iter()
            .find_map(|d| match d {
                Declaration::Record(v) if v.name.name == key.1 => Some(v),
                _ => None,
            })
            .unwrap();
        for field in &declaration.fields {
            check_public_type(
                records[id].fields[&field.name.name],
                &field.ty,
                &records,
                types,
                diagnostics,
            );
        }
    }
    for (id, key) in enums {
        let TypeInfo::Enum {
            exported: true,
            variants,
            ..
        } = &types[id]
        else {
            continue;
        };
        if id != enum_type(types, &key).unwrap() {
            continue;
        }
        let declaration = modules[&key.0]
            .declarations
            .iter()
            .find_map(|d| match d {
                Declaration::Enum(v) if v.name.name == key.1 => Some(v),
                _ => None,
            })
            .unwrap();
        for variant in &declaration.variants {
            for (ty, syntax) in variants[&variant.name.name].iter().zip(&variant.payloads) {
                check_public_type(*ty, syntax, &records, types, diagnostics);
            }
        }
    }
    (records, keys)
}

/// Where a signature first writes a type's name, without its type arguments.
fn named_type_span(syntax: &Type, name: &str) -> Span {
    fn find<'a>(syntax: &'a Type, name: &str) -> Option<&'a Type> {
        if syntax.name == name {
            return Some(syntax);
        }
        syntax.arguments.iter().find_map(|inner| find(inner, name))
    }
    match find(syntax, name) {
        Some(found) => found.name_span.clone(),
        None => syntax.span.clone(),
    }
}

fn check_public_type(
    ty: ValueType,
    syntax: &Type,
    records: &[RecordInfo],
    types: &[TypeInfo],
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut pending = vec![ty];
    let mut visited = BTreeSet::new();
    while let Some(ty) = pending.pop() {
        if !visited.insert(ty) {
            continue;
        }
        match ty {
            ValueType::Tuple(id) => {
                if let TypeInfo::Tuple(elements) = &types[id] {
                    pending.extend(elements.iter().copied());
                }
            }
            ValueType::Record(id) => {
                if !records[id].exported {
                    diagnostics.push(Diagnostic::error(
                        "UBI0013",
                        "Private record type exposed by exported signature",
                        named_type_span(syntax, &records[id].key.1),
                    ));
                }
                pending.extend(records[id].arguments.iter().copied());
            }
            ValueType::Enum(id) => {
                let TypeInfo::Enum {
                    key,
                    exported,
                    arguments,
                    ..
                } = &types[id]
                else {
                    unreachable!()
                };
                if !exported {
                    diagnostics.push(Diagnostic::error(
                        "UBI0013",
                        "Private enum type exposed by exported signature",
                        named_type_span(syntax, &key.1),
                    ));
                }
                pending.extend(arguments.iter().copied());
            }
            ValueType::List(id) | ValueType::Option(id) => {
                let (TypeInfo::List(inner) | TypeInfo::Option(inner)) = types[id] else {
                    unreachable!()
                };
                pending.push(inner);
            }
            ValueType::Map(id) => {
                if let TypeInfo::Map { key, value } = types[id] {
                    pending.extend([key, value]);
                }
            }
            ValueType::Function(id) => {
                if let TypeInfo::Function {
                    parameters,
                    return_type,
                } = &types[id]
                {
                    pending.extend(parameters.iter().copied());
                    pending.push(*return_type);
                }
            }
            ValueType::Range => diagnostics.push(Diagnostic::error(
                "UBI0020",
                "Range values cannot be exported",
                syntax.span.clone(),
            )),
            _ => {}
        }
    }
}

fn collect_signatures<'a>(
    modules: &'a BTreeMap<String, Arc<Module>>,
    module_symbols: &BTreeMap<String, BTreeMap<String, FunctionKey>>,
    records: &mut Vec<RecordInfo>,
    record_keys: &BTreeMap<FunctionKey, usize>,
    types: &mut TypeTable,
    diagnostics: &mut Vec<Diagnostic>,
) -> (
    BTreeMap<FunctionKey, &'a Function>,
    BTreeMap<FunctionKey, Signature>,
) {
    let mut functions = BTreeMap::new();
    let mut signatures = BTreeMap::new();
    for (source_id, module) in modules {
        for declaration in &module.declarations {
            let Declaration::Function(function) = declaration else {
                continue;
            };
            let key = (source_id.clone(), function.name.name.clone());
            if record_keys.contains_key(&key)
                || functions.contains_key(&key)
                || module_symbols[source_id].get(&function.name.name) != Some(&key)
            {
                continue;
            }
            let type_parameters =
                generic_parameters(&key, &function.type_parameters, types, diagnostics);
            let parameters = function
                .parameters
                .iter()
                .map(|parameter| {
                    let ty = type_from_syntax(
                        &parameter.ty,
                        source_id,
                        module_symbols,
                        record_keys,
                        &type_parameters,
                        records,
                        types,
                        diagnostics,
                    );
                    if function.exported {
                        check_public_type(ty, &parameter.ty, records, types, diagnostics);
                    }
                    ty
                })
                .collect();
            let return_type = function.return_type.as_ref().map(|ty| {
                let value = type_from_syntax(
                    ty,
                    source_id,
                    module_symbols,
                    record_keys,
                    &type_parameters,
                    records,
                    types,
                    diagnostics,
                );
                if function.exported {
                    check_public_type(value, ty, records, types, diagnostics);
                }
                value
            });
            if (function.exported || function.asynchronous || !type_parameters.is_empty())
                && return_type.is_none()
            {
                diagnostics.push(Diagnostic::error(
                    "UBI0021",
                    "Exported, async, and generic functions require an explicit return annotation",
                    function.name.span.clone(),
                ));
            }
            functions.insert(key.clone(), function.as_ref());
            signatures.insert(
                key,
                Signature {
                    asynchronous: function.asynchronous,
                    type_parameters,
                    parameters,
                    return_type,
                    effects: function.effects.iter().map(|e| e.name.clone()).collect(),
                    name_span: function.name.span.clone(),
                },
            );
        }
    }
    (functions, signatures)
}

#[allow(clippy::too_many_arguments)]
fn type_from_syntax(
    ty: &Type,
    module_id: &str,
    symbols: &BTreeMap<String, BTreeMap<String, FunctionKey>>,
    record_keys: &BTreeMap<FunctionKey, usize>,
    parameters: &[ValueType],
    records: &mut Vec<RecordInfo>,
    types: &mut TypeTable,
    diagnostics: &mut Vec<Diagnostic>,
) -> ValueType {
    let result = (|| {
        for parameter in parameters {
            let ValueType::Parameter(id) = parameter else {
                continue;
            };
            if matches!(&types[*id],TypeInfo::Parameter{name,..} if name==&ty.name) {
                return ty.arguments.is_empty().then_some(*parameter);
            }
        }
        let arguments: Vec<_> = ty
            .arguments
            .iter()
            .map(|arg| {
                type_from_syntax(
                    arg,
                    module_id,
                    symbols,
                    record_keys,
                    parameters,
                    records,
                    types,
                    diagnostics,
                )
            })
            .collect();
        if ty.name == "$tuple" {
            return Some(intern_type(types, TypeInfo::Tuple(arguments)));
        }
        if ty.name == "fn" {
            let (return_type, parameters) = arguments.split_last()?;
            return Some(intern_type(
                types,
                TypeInfo::Function {
                    parameters: parameters.to_vec(),
                    return_type: *return_type,
                },
            ));
        }
        if ty.name == "Map" {
            if arguments.len() != 2 {
                return None;
            }
            if !matches!(
                arguments[0],
                ValueType::Int | ValueType::Bool | ValueType::String | ValueType::Error
            ) {
                return None;
            }
            return Some(intern_type(
                types,
                TypeInfo::Map {
                    key: arguments[0],
                    value: arguments[1],
                },
            ));
        }
        if matches!(ty.name.as_str(), "List" | "Option") {
            return (arguments.len() == 1).then(|| {
                intern_type(
                    types,
                    if ty.name == "List" {
                        TypeInfo::List(arguments[0])
                    } else {
                        TypeInfo::Option(arguments[0])
                    },
                )
            });
        }
        let primitive = match ty.name.as_str() {
            "int" => Some(ValueType::Int),
            "float" => Some(ValueType::Float),
            "bool" => Some(ValueType::Bool),
            "string" => Some(ValueType::String),
            "unit" => Some(ValueType::Unit),
            "Console" => Some(ValueType::Capability(CapabilityKind::Console)),
            "Storage" => Some(ValueType::Capability(CapabilityKind::Storage)),
            "Http" => Some(ValueType::Capability(CapabilityKind::Http)),
            _ => None,
        };
        if let Some(primitive) = primitive {
            return arguments.is_empty().then_some(primitive);
        }
        let key = if matches!(ty.name.as_str(), "Result" | "HostError") {
            Some((String::new(), ty.name.clone()))
        } else {
            symbols
                .get(module_id)
                .and_then(|s| s.get(&ty.name))
                .cloned()
        }?;
        let (template, params) = if let Some(id) = record_keys.get(&key) {
            (ValueType::Record(*id), records[*id].arguments.clone())
        } else {
            let id = enum_type(types, &key)?;
            let TypeInfo::Enum { arguments, .. } = &types[id] else {
                unreachable!()
            };
            (ValueType::Enum(id), arguments.clone())
        };
        if params.len() != arguments.len() {
            return None;
        }
        let mapping = parameter_mapping(&params, &arguments);
        match substitute_type(template, &mapping, records, types) {
            Ok(value) => Some(value),
            Err(error) => {
                diagnostics.push(substitution_diagnostic(error, &ty.span));
                Some(ValueType::Error)
            }
        }
    })();
    result.unwrap_or_else(|| {
        diagnostics.push(Diagnostic::error(
            "UBI0020",
            format!("Unknown type or invalid type arguments: {}", ty.name),
            ty.span.clone(),
        ));
        ValueType::Error
    })
}

fn contains_parameters(
    ty: ValueType,
    parameters: &BTreeSet<usize>,
    records: &[RecordInfo],
    types: &[TypeInfo],
) -> bool {
    contains_type(
        ty,
        |ty| matches!(ty, ValueType::Parameter(id) if parameters.contains(&id)),
        records,
        types,
    )
}

/// Whether a hint has parts that inference has not established yet.
fn has_unknown(ty: ValueType, records: &[RecordInfo], types: &[TypeInfo]) -> bool {
    contains_type(ty, |ty| ty == ValueType::Never, records, types)
}

fn contains_type(
    ty: ValueType,
    wanted: impl Fn(ValueType) -> bool,
    records: &[RecordInfo],
    types: &[TypeInfo],
) -> bool {
    let mut pending = vec![ty];
    let mut visited = BTreeSet::new();
    while let Some(ty) = pending.pop() {
        if !visited.insert(ty) {
            continue;
        }
        if wanted(ty) {
            return true;
        }
        match ty {
            ValueType::Tuple(id) => {
                if let TypeInfo::Tuple(elements) = &types[id] {
                    pending.extend(elements.iter().copied());
                }
            }
            ValueType::Record(id) => pending.extend(records[id].arguments.iter().copied()),
            ValueType::Enum(id) => {
                if let TypeInfo::Enum { arguments, .. } = &types[id] {
                    pending.extend(arguments.iter().copied());
                }
            }
            ValueType::List(id) | ValueType::Option(id) => {
                if let TypeInfo::List(inner) | TypeInfo::Option(inner) = types[id] {
                    pending.push(inner);
                }
            }
            ValueType::Map(id) => {
                if let TypeInfo::Map { key, value } = types[id] {
                    pending.extend([key, value]);
                }
            }
            ValueType::Function(id) => {
                if let TypeInfo::Function {
                    parameters,
                    return_type,
                } = &types[id]
                {
                    pending.extend(parameters.iter().copied());
                    pending.push(*return_type);
                }
            }
            _ => {}
        }
    }
    false
}

fn needs_context(expression: &Expr) -> bool {
    match &expression.kind {
        ExprKind::Arrow { parameters, body } => {
            parameters.iter().any(|p| p.ty.name == "$item") || needs_context(body)
        }
        ExprKind::Match { arms, .. } => arms.iter().any(|arm| needs_context(&arm.body)),
        ExprKind::Await(operand) => needs_context(operand),
        ExprKind::List(values) => values.is_empty() || values.iter().any(needs_context),
        ExprKind::Tuple(values) => values.iter().any(needs_context),
        ExprKind::Member { .. }
        | ExprKind::Call { .. }
        | ExprKind::Record { .. }
        | ExprKind::Name(_) => true,
        ExprKind::If {
            then_branch,
            else_branch,
            ..
        } => {
            then_branch
                .tail
                .as_ref()
                .is_some_and(|tail| needs_context(tail))
                || needs_context(else_branch)
        }
        ExprKind::Block(block) => block.tail.as_ref().is_some_and(|tail| needs_context(tail)),
        _ => false,
    }
}

/// A list expression whose elements cannot supply their own type.
fn lacks_element_type(expression: &Expr) -> bool {
    match &expression.kind {
        ExprKind::List(values) => values.iter().all(lacks_element_type),
        ExprKind::If {
            then_branch,
            else_branch,
            ..
        } => {
            let tail = then_branch.tail.as_deref();
            tail.is_some_and(lacks_element_type) || lacks_element_type(else_branch)
        }
        ExprKind::Match { arms, .. } => arms.iter().any(|arm| lacks_element_type(&arm.body)),
        ExprKind::Block(block) => block.tail.as_deref().is_some_and(lacks_element_type),
        _ => false,
    }
}

fn parameter_mapping(
    parameters: &[ValueType],
    arguments: &[ValueType],
) -> BTreeMap<usize, ValueType> {
    parameters
        .iter()
        .zip(arguments)
        .filter_map(|(p, a)| {
            if let ValueType::Parameter(id) = p {
                Some((*id, *a))
            } else {
                None
            }
        })
        .collect()
}

pub(crate) fn infer_type_arguments(
    template: ValueType,
    actual: ValueType,
    mapping: &mut BTreeMap<usize, ValueType>,
    records: &[RecordInfo],
    types: &[TypeInfo],
) -> bool {
    let mut pending = vec![(template, actual)];
    let mut visited = BTreeSet::new();
    while let Some((template, actual)) = pending.pop() {
        if !visited.insert((template, actual)) {
            continue;
        }
        if actual == ValueType::Error || actual == ValueType::Never || template == ValueType::Error
        {
            continue;
        }
        if let ValueType::Parameter(id) = template {
            match mapping.get(&id).copied() {
                None => {
                    mapping.insert(id, actual);
                }
                Some(previous) if previous == actual => {}
                // A partly known type came from an outer hint, which is checked
                // again once this value has its full type.
                Some(previous) if has_unknown(previous, records, types) => {
                    mapping.insert(id, actual);
                }
                Some(_) if has_unknown(actual, records, types) => {}
                Some(_) => return false,
            }
            continue;
        }
        if template == actual {
            continue;
        }
        match (template, actual) {
            (ValueType::Tuple(a), ValueType::Tuple(b)) => {
                let (TypeInfo::Tuple(a), TypeInfo::Tuple(b)) = (&types[a], &types[b]) else {
                    return false;
                };
                if a.len() != b.len() {
                    return false;
                }
                pending.extend(a.iter().copied().zip(b.iter().copied()));
            }
            (ValueType::List(a), ValueType::List(b))
            | (ValueType::Option(a), ValueType::Option(b)) => {
                let (
                    TypeInfo::List(a) | TypeInfo::Option(a),
                    TypeInfo::List(b) | TypeInfo::Option(b),
                ) = (&types[a], &types[b])
                else {
                    return false;
                };
                pending.push((*a, *b));
            }
            (ValueType::Map(a), ValueType::Map(b)) => {
                let (TypeInfo::Map { key: ak, value: av }, TypeInfo::Map { key: bk, value: bv }) =
                    (&types[a], &types[b])
                else {
                    return false;
                };
                pending.extend([(*ak, *bk), (*av, *bv)]);
            }
            (ValueType::Record(a), ValueType::Record(b)) if records[a].key == records[b].key => {
                pending.extend(
                    records[a]
                        .arguments
                        .iter()
                        .copied()
                        .zip(records[b].arguments.iter().copied()),
                )
            }
            (ValueType::Enum(a), ValueType::Enum(b)) => {
                let (
                    TypeInfo::Enum {
                        key: a_key,
                        arguments: a,
                        ..
                    },
                    TypeInfo::Enum {
                        key: b_key,
                        arguments: b,
                        ..
                    },
                ) = (&types[a], &types[b])
                else {
                    return false;
                };
                if a_key != b_key {
                    return false;
                }
                pending.extend(a.iter().copied().zip(b.iter().copied()));
            }
            (ValueType::Function(a), ValueType::Function(b)) => {
                let (
                    TypeInfo::Function {
                        parameters: a,
                        return_type: ar,
                    },
                    TypeInfo::Function {
                        parameters: b,
                        return_type: br,
                    },
                ) = (&types[a], &types[b])
                else {
                    return false;
                };
                if a.len() != b.len() {
                    return false;
                }
                pending.push((*ar, *br));
                pending.extend(a.iter().copied().zip(b.iter().copied()));
            }
            _ => return false,
        }
    }
    true
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SubstitutionError {
    Limit,
    Constraint(Constraint),
}

fn substitution_diagnostic(error: SubstitutionError, span: &Span) -> Diagnostic {
    match error {
        SubstitutionError::Limit => Diagnostic::error(
            "UBI0090",
            "Generic type expansion limit exceeded",
            span.clone(),
        ),
        SubstitutionError::Constraint(bound) => Diagnostic::error(
            "UBI0020",
            format!("Type argument does not satisfy {bound:?} constraint"),
            span.clone(),
        ),
    }
}

fn violated_bound(
    id: usize,
    actual: ValueType,
    records: &[RecordInfo],
    types: &[TypeInfo],
) -> Option<Constraint> {
    let TypeInfo::Parameter {
        bound: Some(bound), ..
    } = types.get(id)?
    else {
        return None;
    };
    let valid = match bound {
        Constraint::Equatable => is_equatable(actual, records, types),
        Constraint::Comparable => is_comparable(actual, types),
    };
    (!valid).then_some(*bound)
}

fn substitute_type(
    ty: ValueType,
    mapping: &BTreeMap<usize, ValueType>,
    records: &mut Vec<RecordInfo>,
    types: &mut TypeTable,
) -> Result<ValueType, SubstitutionError> {
    for (id, actual) in mapping {
        if let Some(bound) = violated_bound(*id, *actual, records, types) {
            return Err(SubstitutionError::Constraint(bound));
        }
    }
    substitute_type_unchecked(ty, mapping, records, types)
}

fn substitute_type_unchecked(
    ty: ValueType,
    mapping: &BTreeMap<usize, ValueType>,
    records: &mut Vec<RecordInfo>,
    types: &mut TypeTable,
) -> Result<ValueType, SubstitutionError> {
    substitute_inner(ty, mapping, records, types, 0, &mut BTreeMap::new())
        .map_err(|()| SubstitutionError::Limit)
}

fn substitute_inner(
    ty: ValueType,
    mapping: &BTreeMap<usize, ValueType>,
    records: &mut Vec<RecordInfo>,
    types: &mut TypeTable,
    depth: usize,
    cache: &mut BTreeMap<(ValueType, usize), ValueType>,
) -> Result<ValueType, ()> {
    if depth > 32 || types.is_full(records) {
        return Err(());
    }
    if let Some(result) = cache.get(&(ty, depth)) {
        return Ok(*result);
    }
    let result = match ty {
        ValueType::Tuple(id) => {
            let TypeInfo::Tuple(elements) = types[id].clone() else {
                return Err(());
            };
            let elements = elements
                .into_iter()
                .map(|element| substitute_inner(element, mapping, records, types, depth + 1, cache))
                .collect::<Result<_, _>>()?;
            intern_type(types, TypeInfo::Tuple(elements))
        }
        ValueType::Parameter(id) => mapping.get(&id).copied().unwrap_or(ty),
        ValueType::Map(id) => {
            let TypeInfo::Map { key, value } = types[id] else {
                return Err(());
            };
            let key = substitute_inner(key, mapping, records, types, depth + 1, cache)?;
            let value = substitute_inner(value, mapping, records, types, depth + 1, cache)?;
            intern_type(types, TypeInfo::Map { key, value })
        }
        ValueType::List(id) | ValueType::Option(id) => {
            let (TypeInfo::List(inner) | TypeInfo::Option(inner)) = types[id] else {
                unreachable!()
            };
            let inner = substitute_inner(inner, mapping, records, types, depth + 1, cache)?;
            intern_type(
                types,
                if matches!(ty, ValueType::List(_)) {
                    TypeInfo::List(inner)
                } else {
                    TypeInfo::Option(inner)
                },
            )
        }
        ValueType::Function(id) => {
            let TypeInfo::Function {
                parameters,
                return_type,
            } = types[id].clone()
            else {
                unreachable!()
            };
            let parameters = parameters
                .into_iter()
                .map(|p| substitute_inner(p, mapping, records, types, depth + 1, cache))
                .collect::<Result<_, _>>()?;
            let return_type =
                substitute_inner(return_type, mapping, records, types, depth + 1, cache)?;
            intern_type(
                types,
                TypeInfo::Function {
                    parameters,
                    return_type,
                },
            )
        }
        ValueType::Record(id) => {
            let record = records[id].clone();
            let arguments = record
                .arguments
                .iter()
                .map(|a| substitute_inner(*a, mapping, records, types, depth + 1, cache))
                .collect::<Result<Vec<_>, _>>()?;
            if arguments == record.arguments {
                return Ok(ty);
            }
            if let Some(id) = records
                .iter()
                .position(|r| r.key == record.key && r.arguments == arguments)
            {
                return Ok(ValueType::Record(id));
            }
            let id = records.len();
            records.push(RecordInfo {
                bounds: record.bounds,
                key: record.key,
                exported: record.exported,
                arguments,
                fields: BTreeMap::new(),
            });
            let fields = record
                .fields
                .into_iter()
                .map(|(name, ty)| {
                    Ok((
                        name,
                        substitute_inner(ty, mapping, records, types, depth + 1, cache)?,
                    ))
                })
                .collect::<Result<_, ()>>()?;
            records[id].fields = fields;
            ValueType::Record(id)
        }
        ValueType::Enum(id) => {
            let TypeInfo::Enum {
                key,
                exported,
                arguments,
                variants,
            } = types[id].clone()
            else {
                unreachable!()
            };
            let args = arguments
                .iter()
                .map(|a| substitute_inner(*a, mapping, records, types, depth + 1, cache))
                .collect::<Result<Vec<_>, _>>()?;
            if args == arguments {
                return Ok(ty);
            }
            if let Some(id) = types.iter().position(
                |t| matches!(t,TypeInfo::Enum{key:k,arguments:a,..} if k==&key && a==&args),
            ) {
                return Ok(ValueType::Enum(id));
            }
            let id = types.len();
            types.push(TypeInfo::Enum {
                key,
                exported,
                arguments: args,
                variants: BTreeMap::new(),
            });
            let variants = variants
                .into_iter()
                .map(|(name, payloads)| {
                    Ok((
                        name,
                        payloads
                            .into_iter()
                            .map(|p| substitute_inner(p, mapping, records, types, depth + 1, cache))
                            .collect::<Result<_, _>>()?,
                    ))
                })
                .collect::<Result<_, ()>>()?;
            let TypeInfo::Enum {
                variants: target, ..
            } = &mut types[id]
            else {
                unreachable!()
            };
            *target = variants;
            ValueType::Enum(id)
        }
        _ => ty,
    };
    if types.is_full(records) {
        return Err(());
    }
    cache.insert((ty, depth), result);
    Ok(result)
}

pub(crate) fn substitute_type_existing(
    ty: ValueType,
    mapping: &BTreeMap<usize, ValueType>,
    records: &[RecordInfo],
    types: &[TypeInfo],
) -> Option<ValueType> {
    substitute_existing_inner(ty, mapping, records, types, &mut BTreeMap::new())
}

fn substitute_existing_inner(
    ty: ValueType,
    mapping: &BTreeMap<usize, ValueType>,
    records: &[RecordInfo],
    types: &[TypeInfo],
    cache: &mut BTreeMap<ValueType, ValueType>,
) -> Option<ValueType> {
    if let Some(result) = cache.get(&ty) {
        return Some(*result);
    }
    let result = match ty {
        ValueType::Tuple(id) => {
            let TypeInfo::Tuple(elements) = &types[id] else {
                return None;
            };
            let elements = elements
                .iter()
                .map(|element| substitute_existing_inner(*element, mapping, records, types, cache))
                .collect::<Option<Vec<_>>>()?;
            let info = TypeInfo::Tuple(elements);
            ValueType::Tuple(types.iter().position(|t| t == &info)?)
        }
        ValueType::Parameter(id) => mapping.get(&id).copied().unwrap_or(ty),
        ValueType::Map(id) => {
            let TypeInfo::Map { key, value } = types[id] else {
                return None;
            };
            let key = substitute_existing_inner(key, mapping, records, types, cache)?;
            let value = substitute_existing_inner(value, mapping, records, types, cache)?;
            ValueType::Map(
                types
                    .iter()
                    .position(|ty| *ty == TypeInfo::Map { key, value })?,
            )
        }
        ValueType::List(id) | ValueType::Option(id) => {
            let (TypeInfo::List(inner) | TypeInfo::Option(inner)) = types[id] else {
                return None;
            };
            let inner = substitute_existing_inner(inner, mapping, records, types, cache)?;
            let info = if matches!(ty, ValueType::List(_)) {
                TypeInfo::List(inner)
            } else {
                TypeInfo::Option(inner)
            };
            let id = types.iter().position(|t| t == &info)?;
            if matches!(ty, ValueType::List(_)) {
                ValueType::List(id)
            } else {
                ValueType::Option(id)
            }
        }
        ValueType::Function(id) => {
            let TypeInfo::Function {
                parameters,
                return_type,
            } = &types[id]
            else {
                return None;
            };
            let parameters: Vec<ValueType> = parameters
                .iter()
                .map(|p| substitute_existing_inner(*p, mapping, records, types, cache))
                .collect::<Option<_>>()?;
            let return_type =
                substitute_existing_inner(*return_type, mapping, records, types, cache)?;
            let concrete = TypeInfo::Function {
                parameters,
                return_type,
            };
            ValueType::Function(types.iter().position(|t| t == &concrete)?)
        }
        ValueType::Record(id) => {
            let record = &records[id];
            let arguments = record
                .arguments
                .iter()
                .map(|p| substitute_existing_inner(*p, mapping, records, types, cache))
                .collect::<Option<Vec<_>>>()?;
            ValueType::Record(
                records
                    .iter()
                    .position(|r| r.key == record.key && r.arguments == arguments)?,
            )
        }
        ValueType::Enum(id) => {
            let TypeInfo::Enum { key, arguments, .. } = &types[id] else {
                return None;
            };
            let arguments = arguments
                .iter()
                .map(|p| substitute_existing_inner(*p, mapping, records, types, cache))
                .collect::<Option<Vec<_>>>()?;
            ValueType::Enum(types.iter().position(
                |t| matches!(t,TypeInfo::Enum{key:k,arguments:a,..} if k==key && a==&arguments),
            )?)
        }
        _ => ty,
    };
    cache.insert(ty, result);
    Some(result)
}

fn substitute_nominal_type(
    ty: ValueType,
    mapping: &BTreeMap<usize, ValueType>,
    records: &mut Vec<RecordInfo>,
    types: &mut TypeTable,
    constraint_failed: &mut Option<Constraint>,
) -> Result<ValueType, SubstitutionError> {
    match substitute_type(ty, mapping, records, types) {
        Err(SubstitutionError::Constraint(bound)) => {
            constraint_failed.get_or_insert(bound);
            substitute_type_unchecked(ty, mapping, records, types)
        }
        result => result,
    }
}

fn refresh_nominals(
    keys: &BTreeMap<FunctionKey, usize>,
    records: &mut Vec<RecordInfo>,
    types: &mut TypeTable,
) -> Result<(), SubstitutionError> {
    let mut record_id = 0;
    let mut enum_id = 0;
    let mut constraint_failed = None;
    while record_id < records.len() || enum_id < types.len() {
        if types.is_full(records) {
            return Err(SubstitutionError::Limit);
        }
        if record_id < records.len() {
            let record = records[record_id].clone();
            let template = keys[&record.key];
            if template != record_id {
                let mapping = parameter_mapping(&records[template].arguments, &record.arguments);
                let fields = records[template]
                    .fields
                    .clone()
                    .into_iter()
                    .map(|(name, ty)| {
                        Ok((
                            name,
                            substitute_nominal_type(
                                ty,
                                &mapping,
                                records,
                                types,
                                &mut constraint_failed,
                            )?,
                        ))
                    })
                    .collect::<Result<_, SubstitutionError>>()?;
                records[record_id].fields = fields;
            }
            record_id += 1;
        }
        if enum_id < types.len() {
            if let TypeInfo::Enum { key, arguments, .. } = types[enum_id].clone() {
                let template = enum_type(types, &key).unwrap();
                if template != enum_id {
                    let TypeInfo::Enum {
                        arguments: params,
                        variants,
                        ..
                    } = types[template].clone()
                    else {
                        unreachable!()
                    };
                    let mapping = parameter_mapping(&params, &arguments);
                    let variants = variants
                        .into_iter()
                        .map(|(name, payloads)| {
                            Ok((
                                name,
                                payloads
                                    .into_iter()
                                    .map(|ty| {
                                        substitute_nominal_type(
                                            ty,
                                            &mapping,
                                            records,
                                            types,
                                            &mut constraint_failed,
                                        )
                                    })
                                    .collect::<Result<_, _>>()?,
                            ))
                        })
                        .collect::<Result<_, SubstitutionError>>()?;
                    let TypeInfo::Enum {
                        variants: target, ..
                    } = &mut types[enum_id]
                    else {
                        unreachable!()
                    };
                    *target = variants;
                }
            }
            enum_id += 1;
        }
    }
    if let Some(bound) = constraint_failed {
        Err(SubstitutionError::Constraint(bound))
    } else {
        Ok(())
    }
}

fn materialize_calls(
    signatures: &BTreeMap<FunctionKey, Signature>,
    facts: &BTreeMap<FunctionKey, Arc<FunctionFacts>>,
    reused: &BTreeSet<FunctionKey>,
    records: &mut Vec<RecordInfo>,
    types: &mut TypeTable,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut pending: Vec<_> = signatures
        .iter()
        .filter(|(_, s)| s.type_parameters.is_empty())
        .map(|(k, _)| (k.clone(), BTreeMap::new(), 0usize))
        .collect();
    let mut visited = BTreeSet::new();
    let mut instances = 0;
    while let Some((key, mapping, depth)) = pending.pop() {
        if !visited.insert((key.clone(), mapping.clone())) {
            continue;
        }
        // Ordinary functions are bounded by the source size.
        if !signatures[&key].type_parameters.is_empty() {
            instances += 1;
        }
        if depth > 32 || instances > MAX_GENERIC_INSTANCES {
            diagnostics.push(Diagnostic::error(
                "UBI0090",
                "Generic call expansion limit exceeded",
                signatures[&key].name_span.clone(),
            ));
            return;
        }
        let Some(function) = facts.get(&key) else {
            continue;
        };
        // Without type arguments the walk below only looks for generic calls,
        // or reports types that are too large. Neither can be new here.
        if mapping.is_empty()
            && !types.is_full(records)
            && reused.contains(&key)
            && function
                .reference_targets
                .values()
                .all(|target| signatures[target].type_parameters.is_empty())
        {
            continue;
        }
        for (span, ty) in &function.expression_types {
            let actual = match substitute_type(*ty, &mapping, records, types) {
                Ok(ty) => ty,
                Err(error) => {
                    diagnostics.push(substitution_diagnostic(error, span));
                    return;
                }
            };
            if let Some(target) = function.reference_targets.get(span) {
                let signature = &signatures[target];
                if signature.type_parameters.is_empty() {
                    continue;
                }
                let TypeInfo::Function {
                    parameters,
                    return_type,
                } = &types[match actual {
                    ValueType::Function(id) => id,
                    _ => continue,
                }]
                else {
                    continue;
                };
                let mut inferred = BTreeMap::new();
                for (template, actual) in signature.parameters.iter().zip(parameters) {
                    infer_type_arguments(*template, *actual, &mut inferred, records, types);
                }
                if let Some(template) = signature.return_type {
                    infer_type_arguments(template, *return_type, &mut inferred, records, types);
                }
                pending.push((target.clone(), inferred, depth + 1));
            }
        }
    }
}

#[derive(PartialEq)]
struct Layout {
    names: BTreeMap<String, usize>,
    defaults: Vec<Option<Expr>>,
}

impl Layout {
    fn arrange(
        &self,
        args: &mut Vec<Expr>,
        labels: Vec<Identifier>,
        remaining: &mut usize,
    ) -> Result<(), String> {
        if labels.is_empty() && args.len() >= self.defaults.len() {
            return Ok(());
        }
        let positional = args.len() - labels.len();
        let mut named = BTreeMap::new();
        for (label, arg) in labels.into_iter().zip(args.split_off(positional)) {
            let Some(&i) = self.names.get(&label.name) else {
                return Err(format!("Unknown argument {}", label.name));
            };
            if i < positional || named.insert(i, arg).is_some() {
                return Err(format!("Repeated argument {}", label.name));
            }
        }
        for (i, default) in self.defaults.iter().enumerate().skip(positional) {
            if let Some(arg) = named.remove(&i) {
                args.push(arg);
            } else if let Some(value) = default {
                let cost = 128 + value.span.end - value.span.start;
                *remaining = remaining
                    .checked_sub(cost)
                    .ok_or("Default argument expansion limit")?;
                args.push(value.clone());
            } else {
                break;
            }
        }
        Ok(())
    }
}

/// Parameters of every function, by module and name.
#[derive(Default)]
struct Layouts(BTreeMap<String, Arc<BTreeMap<String, Layout>>>);

impl Layouts {
    fn get(&self, key: &FunctionKey) -> Option<&Layout> {
        self.0.get(&key.0)?.get(&key.1)
    }

    fn contains_key(&self, key: &FunctionKey) -> bool {
        self.get(key).is_some()
    }
}

struct Calls<'a> {
    edges: Vec<FunctionKey>,
    layouts: &'a Layouts,
    field_calls: &'a BTreeSet<Span>,
    dot_calls: &'a mut BTreeSet<Span>,
    diagnostics: &'a mut Vec<Diagnostic>,
    remaining: &'a mut usize,
}

/// Normalize the calls in every module and record which functions they name.
/// Modules that cannot differ from the previous analysis are taken from it.
fn resolve_calls(
    modules: &mut BTreeMap<String, Arc<Module>>,
    module_symbols: &BTreeMap<String, BTreeMap<String, FunctionKey>>,
    field_calls: &BTreeSet<Span>,
    mut reuse: Option<&mut Reuse<'_>>,
    diagnostics: &mut Vec<Diagnostic>,
) -> BTreeMap<String, Arc<ModuleCalls>> {
    let previous = reuse.as_ref().map(|reuse| reuse.previous);
    let unchanged = |id: &String, module: &Arc<Module>| {
        previous
            .and_then(|previous| previous.calls.get(id))
            .filter(|calls| Arc::ptr_eq(&calls.parsed, module))
    };
    let layouts = Layouts(
        modules
            .iter()
            .map(|(id, module)| {
                let layouts = unchanged(id, module).map_or_else(
                    || Arc::new(module_layouts(module)),
                    |calls| Arc::clone(&calls.layouts),
                );
                (id.clone(), layouts)
            })
            .collect(),
    );
    let same_field_calls = |id: &str| {
        previous.is_some_and(|previous| {
            let within = |calls: &BTreeSet<Span>| -> Vec<Span> {
                let from = |id: &str| Span {
                    source_id: id.to_owned(),
                    start: 0,
                    end: 0,
                };
                calls
                    .range(from(id)..)
                    .take_while(|span| span.source_id == id)
                    .cloned()
                    .collect()
            };
            within(field_calls) == within(&previous.field_calls)
        })
    };
    let mut resolved = BTreeMap::new();
    for (id, module) in modules {
        let symbols = module_symbols.get(id);
        let known = unchanged(id, module).filter(|_| {
            let previous = previous.unwrap();
            // Default arguments are copied from other modules into calls here.
            symbols == previous.module_symbols.get(id)
                && same_field_calls(id)
                && symbols.into_iter().flatten().all(|(_, key)| {
                    let old = previous.calls.get(&key.0);
                    key.0 == *id
                        || layouts.get(key) == old.and_then(|calls| calls.layouts.get(&key.1))
                            && same_field_calls(&key.0)
                })
        });
        if let Some(calls) = known {
            *module = Arc::clone(&calls.resolved);
            resolved.insert(id.clone(), Arc::clone(calls));
            if let Some(reuse) = &mut reuse {
                reuse.modules.insert(id.clone());
            }
            continue;
        }
        let parsed = Arc::clone(module);
        let mut edges = Vec::new();
        let mut dot_calls = BTreeSet::new();
        let mut remaining = crate::source::MAX_SOURCE_BYTES;
        for decl in &mut Arc::make_mut(module).declarations {
            let Declaration::Function(function) = decl else {
                continue;
            };
            let key = (id.clone(), function.name.name.clone());
            let mut calls = Calls {
                edges: vec![],
                layouts: &layouts,
                field_calls,
                dot_calls: &mut dot_calls,
                diagnostics,
                remaining: &mut remaining,
            };
            let mut scopes = vec![function
                .parameters
                .iter()
                .map(|parameter| parameter.name.name.clone())
                .collect::<HashSet<_>>()];
            collect_block_calls(&mut function.body, symbols, &mut scopes, &mut calls);
            calls.edges.sort();
            calls.edges.dedup();
            edges.push((key, calls.edges));
        }
        resolved.insert(
            id.clone(),
            Arc::new(ModuleCalls {
                parsed,
                resolved: Arc::clone(module),
                layouts: Arc::clone(&layouts.0[id]),
                edges,
                dot_calls,
            }),
        );
    }
    resolved
}

fn module_layouts(module: &Module) -> BTreeMap<String, Layout> {
    module
        .declarations
        .iter()
        .filter_map(|declaration| match declaration {
            Declaration::Function(function) => Some((
                function.name.name.clone(),
                Layout {
                    names: function
                        .parameters
                        .iter()
                        .enumerate()
                        .map(|(i, parameter)| (parameter.name.name.clone(), i))
                        .collect(),
                    defaults: function.defaults.clone(),
                },
            )),
            _ => None,
        })
        .collect()
}

fn collect_block_calls(
    block: &mut Block,
    symbols: Option<&BTreeMap<String, FunctionKey>>,
    scopes: &mut Vec<HashSet<String>>,
    calls: &mut Calls<'_>,
) {
    scopes.push(HashSet::new());
    for statement in &mut block.statements {
        match &mut statement.kind {
            StatementKind::Let { name, value, .. } => {
                collect_expression_calls(value, symbols, scopes, calls);
                scopes.last_mut().unwrap().insert(name.name.clone());
            }
            StatementKind::LetPattern { pattern, value, .. } => {
                collect_expression_calls(value, symbols, scopes, calls);
                let mut names = HashSet::new();
                collect_pattern_names(pattern, &mut names);
                scopes.last_mut().unwrap().extend(names);
            }
            StatementKind::Assign { value, .. } => {
                collect_expression_calls(value, symbols, scopes, calls);
            }
            StatementKind::Return(value) => {
                if let Some(value) = value {
                    collect_expression_calls(value, symbols, scopes, calls);
                }
            }
            StatementKind::Expression(expression) => {
                collect_expression_calls(expression, symbols, scopes, calls);
            }
            StatementKind::While { condition, body } => {
                collect_expression_calls(condition, symbols, scopes, calls);
                collect_block_calls(body, symbols, scopes, calls);
            }
            StatementKind::For {
                name,
                iterable,
                body,
            } => {
                collect_expression_calls(iterable, symbols, scopes, calls);
                scopes.push(HashSet::from([name.name.clone()]));
                collect_block_calls(body, symbols, scopes, calls);
                scopes.pop();
            }
            StatementKind::Break | StatementKind::Continue => {}
        }
    }
    if let Some(tail) = &mut block.tail {
        collect_expression_calls(tail, symbols, scopes, calls);
    }
    scopes.pop();
}

fn collect_expression_calls(
    expression: &mut Expr,
    symbols: Option<&BTreeMap<String, FunctionKey>>,
    scopes: &mut Vec<HashSet<String>>,
    calls: &mut Calls<'_>,
) {
    match &mut expression.kind {
        ExprKind::Name(name) => {
            if !scopes.iter().rev().any(|scope| scope.contains(&name.name)) {
                if let Some(key) = symbols.and_then(|map| map.get(&name.name)) {
                    calls.edges.push(key.clone());
                }
            }
        }
        ExprKind::List(values) | ExprKind::Tuple(values) => {
            for value in values {
                collect_expression_calls(value, symbols, scopes, calls);
            }
        }
        ExprKind::Arrow { parameters, body } => {
            scopes.push(parameters.iter().map(|p| p.name.name.clone()).collect());
            collect_expression_calls(body, symbols, scopes, calls);
            scopes.pop();
        }
        ExprKind::Match { subject, arms } => {
            collect_expression_calls(subject, symbols, scopes, calls);
            for arm in arms {
                let mut bindings = HashSet::new();
                collect_pattern_names(&arm.pattern, &mut bindings);
                scopes.push(bindings);
                if let Some(guard) = &mut arm.guard {
                    collect_expression_calls(guard, symbols, scopes, calls);
                }
                collect_expression_calls(&mut arm.body, symbols, scopes, calls);
                scopes.pop();
            }
        }
        ExprKind::Unary { operand, .. }
        | ExprKind::Propagate(operand)
        | ExprKind::Await(operand) => {
            collect_expression_calls(operand, symbols, scopes, calls);
        }
        ExprKind::Binary { left, right, .. } => {
            collect_expression_calls(left, symbols, scopes, calls);
            collect_expression_calls(right, symbols, scopes, calls);
        }
        ExprKind::Call {
            callee,
            arguments,
            labels,
        } => {
            // Normalize before arranging named/default arguments so all backends
            // and the call graph see the same direct call. Grouped fields stay
            // indirect calls, even if their name also resolves to a function.
            if let ExprKind::Member { object, name } = &callee.kind {
                let local = |s: &str| scopes.iter().rev().any(|scope| scope.contains(s));
                let symbol = |s: &str| symbols.and_then(|map| map.get(s));
                let namespace = matches!(&object.kind, ExprKind::Name(id)
                    if !local(&id.name) && (matches!(id.name.as_str(), "Option" | "Result" | "HostError")
                        || symbol(&id.name).is_some_and(|key| !calls.layouts.contains_key(key))));
                if !namespace
                    && callee.span.end == name.span.end
                    && !calls.field_calls.contains(&name.span)
                    && (local(&name.name)
                        || builtin_name(&name.name)
                        || symbol(&name.name).is_some_and(|key| calls.layouts.contains_key(key)))
                {
                    calls.dot_calls.insert(name.span.clone());
                    callee.span = name.span.clone();
                    let direct = ExprKind::Name(name.clone());
                    let ExprKind::Member { object, .. } =
                        std::mem::replace(&mut callee.kind, direct)
                    else {
                        unreachable!()
                    };
                    arguments.insert(0, *object);
                }
            }
            if let ExprKind::Name(name) = &callee.kind {
                let is_local = scopes.iter().rev().any(|scope| scope.contains(&name.name));
                if !is_local {
                    if let Some(key) = symbols.and_then(|map| map.get(&name.name)) {
                        calls.edges.push(key.clone());
                        if let Some(layout) = calls.layouts.get(key) {
                            if let Err(message) =
                                layout.arrange(arguments, std::mem::take(labels), calls.remaining)
                            {
                                calls.diagnostics.push(Diagnostic::error(
                                    "UBI0023",
                                    message,
                                    expression.span.clone(),
                                ));
                            }
                        }
                    }
                }
            } else {
                collect_expression_calls(callee, symbols, scopes, calls);
            }
            if !labels.is_empty() {
                calls.diagnostics.push(Diagnostic::error(
                    "UBI0023",
                    "Named arguments require a direct function call",
                    expression.span.clone(),
                ));
            }
            for argument in arguments {
                collect_expression_calls(argument, symbols, scopes, calls);
            }
        }
        ExprKind::Member { object, .. } => {
            collect_expression_calls(object, symbols, scopes, calls);
        }
        ExprKind::Record { base, fields, .. } => {
            if let Some(base) = base {
                collect_expression_calls(base, symbols, scopes, calls);
            }
            for (_, value) in fields {
                collect_expression_calls(value, symbols, scopes, calls);
            }
        }
        ExprKind::Index { object, index, .. } => {
            collect_expression_calls(object, symbols, scopes, calls);
            collect_expression_calls(index, symbols, scopes, calls);
        }
        ExprKind::Block(block) => collect_block_calls(block, symbols, scopes, calls),
        ExprKind::If {
            condition,
            then_branch,
            else_branch,
        } => {
            collect_expression_calls(condition, symbols, scopes, calls);
            collect_block_calls(then_branch, symbols, scopes, calls);
            collect_expression_calls(else_branch, symbols, scopes, calls);
        }
        ExprKind::Integer { .. }
        | ExprKind::Float { .. }
        | ExprKind::String(_)
        | ExprKind::Bool(_)
        | ExprKind::Unit => {}
    }
}

fn strongly_connected_components<K>(graph: &BTreeMap<K, Vec<K>>) -> Vec<Vec<K>>
where
    K: Clone + Ord,
{
    let mut visited = BTreeSet::new();
    let mut finish_order = Vec::with_capacity(graph.len());
    for root in graph.keys() {
        if !visited.insert(root.clone()) {
            continue;
        }
        let mut stack = vec![(root.clone(), 0usize)];
        while !stack.is_empty() {
            let next = {
                let (node, edge_index) = stack.last_mut().unwrap();
                let neighbors = graph.get(node).map(Vec::as_slice).unwrap_or_default();
                if *edge_index < neighbors.len() {
                    let neighbor = neighbors[*edge_index].clone();
                    *edge_index += 1;
                    Some(neighbor)
                } else {
                    None
                }
            };
            if let Some(neighbor) = next {
                if visited.insert(neighbor.clone()) {
                    stack.push((neighbor, 0));
                }
            } else {
                let (node, _) = stack.pop().unwrap();
                finish_order.push(node);
            }
        }
    }

    let mut reverse = graph
        .keys()
        .cloned()
        .map(|node| (node, Vec::new()))
        .collect::<BTreeMap<K, Vec<K>>>();
    for (node, neighbors) in graph {
        for neighbor in neighbors {
            reverse
                .entry(neighbor.clone())
                .or_default()
                .push(node.clone());
        }
    }
    for neighbors in reverse.values_mut() {
        neighbors.sort();
        neighbors.dedup();
    }

    visited.clear();
    let mut components = Vec::new();
    for root in finish_order.into_iter().rev() {
        if !visited.insert(root.clone()) {
            continue;
        }
        let mut component = Vec::new();
        let mut stack = vec![root];
        while let Some(node) = stack.pop() {
            component.push(node.clone());
            if let Some(neighbors) = reverse.get(&node) {
                for neighbor in neighbors.iter().rev() {
                    if visited.insert(neighbor.clone()) {
                        stack.push(neighbor.clone());
                    }
                }
            }
        }
        component.sort();
        components.push(component);
    }
    components
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn check_function(
    key: &FunctionKey,
    function: &Function,
    signature: &Signature,
    signatures: &BTreeMap<FunctionKey, Signature>,
    module_symbols: &BTreeMap<String, BTreeMap<String, FunctionKey>>,
    records: &mut Vec<RecordInfo>,
    record_keys: &BTreeMap<FunctionKey, usize>,
    types: &mut TypeTable,
    dot_calls: &BTreeSet<Span>,
    field_calls: &mut BTreeSet<Span>,
) -> (FunctionFacts, Vec<Diagnostic>) {
    let before = TableSizes::of(types, records);
    let mut checker = FunctionChecker {
        dot_calls,
        field_calls,
        module_id: &key.0,
        type_parameters: signature.type_parameters.clone(),
        locals: BTreeMap::new(),
        reference_targets: BTreeMap::new(),
        propagation_allowed: function.return_type.is_some(),
        signatures,
        module_symbols,
        records,
        record_keys,
        types,
        expected_expr: None,
        loop_depth: 0,
        skipped: false,
        expected_return: signature.return_type,
        inferred_return: None,
        scopes: vec![BTreeMap::new()],
        expression_types: BTreeMap::new(),
        diagnostics: Vec::new(),
    };
    for (index, parameter) in function.parameters.iter().enumerate() {
        let ty = signature
            .parameters
            .get(index)
            .copied()
            .unwrap_or(ValueType::Error);
        let scope = checker.scopes.last_mut().unwrap();
        if scope.contains_key(&parameter.name.name) {
            checker.diagnostics.push(Diagnostic::error(
                "UBI0011",
                format!("Duplicate parameter: {}", parameter.name.name),
                parameter.name.span.clone(),
            ));
        } else {
            scope.insert(
                parameter.name.name.clone(),
                Binding {
                    start: None,
                    ty,
                    mutable: false,
                },
            );
        }
    }

    checker.expected_expr = signature.return_type;
    if let Some(body_type) = checker.check_block(&function.body) {
        let completion_span = function
            .body
            .tail
            .as_ref()
            .map_or(&function.body.span, |expression| &expression.span)
            .clone();
        checker.record_return(body_type, completion_span);
    }
    (
        FunctionFacts {
            expression_types: checker.expression_types,
            reference_targets: checker.reference_targets,
            locals: checker.locals,
            inferred_return: checker.inferred_return,
            before,
            after: TableSizes::of(checker.types, checker.records),
        },
        checker.diagnostics,
    )
}

#[derive(Clone, Copy)]
struct Binding {
    start: Option<usize>,
    ty: ValueType,
    mutable: bool,
}

struct FunctionChecker<'a> {
    dot_calls: &'a BTreeSet<Span>,
    field_calls: &'a mut BTreeSet<Span>,
    propagation_allowed: bool,
    type_parameters: Vec<ValueType>,
    locals: BTreeMap<Span, usize>,
    reference_targets: BTreeMap<Span, FunctionKey>,
    types: &'a mut TypeTable,
    expected_expr: Option<ValueType>,
    loop_depth: usize,
    /// Set while checking code that a return, break or continue skips. It is
    /// checked in full, but its returns do not affect the function's type.
    skipped: bool,
    module_id: &'a str,
    signatures: &'a BTreeMap<FunctionKey, Signature>,
    module_symbols: &'a BTreeMap<String, BTreeMap<String, FunctionKey>>,
    records: &'a mut Vec<RecordInfo>,
    record_keys: &'a BTreeMap<FunctionKey, usize>,
    expected_return: Option<ValueType>,
    inferred_return: Option<ValueType>,
    scopes: Vec<BTreeMap<String, Binding>>,
    expression_types: BTreeMap<Span, ValueType>,
    diagnostics: Vec<Diagnostic>,
}

/// The last index in this expression whose bracket starts a new line.
fn new_line_index(expression: &Expr) -> Option<(&Span, &Expr)> {
    match &expression.kind {
        ExprKind::Index {
            index,
            new_line: Some(bracket),
            ..
        } => Some((bracket, index)),
        ExprKind::Index { object, .. } | ExprKind::Member { object, .. } => new_line_index(object),
        ExprKind::Propagate(operand) | ExprKind::Unary { operand, .. } => new_line_index(operand),
        ExprKind::Binary { right, .. } => new_line_index(right),
        _ => None,
    }
}

impl FunctionChecker<'_> {
    fn check_block(&mut self, block: &Block) -> Option<ValueType> {
        let expected = self.expected_expr.take();
        self.scopes.push(BTreeMap::new());
        let outer_skipped = self.skipped;
        let mut completes = true;
        let mut took_tail = false;
        for statement in &block.statements {
            self.skipped = outer_skipped || !completes;
            took_tail = false;
            match &statement.kind {
                StatementKind::Let {
                    name,
                    mutable,
                    annotation,
                    value,
                } => {
                    let bound_type = annotation.as_ref().map(|ty| {
                        type_from_syntax(
                            ty,
                            self.module_id,
                            self.module_symbols,
                            self.record_keys,
                            &self.type_parameters,
                            self.records,
                            self.types,
                            &mut self.diagnostics,
                        )
                    });
                    let count = self.diagnostics.len();
                    let mut value_type = self.check_expr_expected(value, bound_type);
                    if self.list_as_index(&name.name, value, count) {
                        took_tail = true;
                        value_type = value_type.map(|_| ValueType::Error);
                    }
                    // Later code can still name a binding that is never created.
                    completes &= value_type.is_some();
                    let value_type = value_type.unwrap_or(ValueType::Error);
                    if let Some(bound_type) = bound_type {
                        self.require_same_type(
                            bound_type,
                            value_type,
                            &value.span,
                            "Binding initializer has the wrong type",
                        );
                    }
                    let scope = self.scopes.last_mut().unwrap();
                    if scope.contains_key(&name.name) {
                        self.diagnostics.push(Diagnostic::error(
                            "UBI0011",
                            format!("Duplicate binding: {}", name.name),
                            name.span.clone(),
                        ));
                    } else {
                        self.locals.insert(name.span.clone(), name.span.start);
                        scope.insert(
                            name.name.clone(),
                            Binding {
                                start: Some(name.span.start),
                                ty: bound_type.unwrap_or(value_type),
                                mutable: *mutable,
                            },
                        );
                    }
                }
                StatementKind::LetPattern {
                    pattern,
                    annotation,
                    value,
                } => {
                    let expected = annotation.as_ref().map(|ty| {
                        type_from_syntax(
                            ty,
                            self.module_id,
                            self.module_symbols,
                            self.record_keys,
                            &self.type_parameters,
                            self.records,
                            self.types,
                            &mut self.diagnostics,
                        )
                    });
                    let actual = self.check_expr_expected(value, expected);
                    completes &= actual.is_some();
                    let actual = actual.unwrap_or(ValueType::Error);
                    if let Some(expected) = expected {
                        self.require_same_type(
                            expected,
                            actual,
                            &value.span,
                            "Binding initializer has the wrong type",
                        );
                    }
                    self.check_let_pattern(pattern, expected.unwrap_or(actual));
                }
                StatementKind::Assign { target, value } => {
                    let target_type = self.check_assignment_target(target);
                    let value_type = self.check_expr_expected(value, target_type);
                    match (target_type, value_type) {
                        (Some(target_type), Some(value_type)) => self.require_same_type(
                            target_type,
                            value_type,
                            &value.span,
                            "Assignment value has the wrong type",
                        ),
                        (_, None) => completes = false,
                        _ => {}
                    }
                }
                StatementKind::Return(value) => {
                    if let Some(value) = value {
                        if let Some(return_type) =
                            self.check_expr_expected(value, self.expected_return)
                        {
                            self.record_return(return_type, value.span.clone());
                        }
                    } else {
                        self.record_return(ValueType::Unit, statement.span.clone());
                    }
                    completes = false;
                }
                StatementKind::Expression(expression) => {
                    completes &= self.check_expr(expression).is_some();
                }
                StatementKind::While { condition, body } => {
                    let ty = self.check_expr_expected(condition, Some(ValueType::Bool));
                    if let Some(ty) = ty {
                        self.require_same_type(
                            ValueType::Bool,
                            ty,
                            &condition.span,
                            "While condition must be bool",
                        );
                    }
                    self.loop_depth += 1;
                    if let Some(ty) = self.check_block(body) {
                        self.require_same_type(
                            ValueType::Unit,
                            ty,
                            &body.span,
                            "Loop body must be unit",
                        );
                    }
                    self.loop_depth -= 1;
                    completes &= ty.is_some();
                }
                StatementKind::For {
                    name,
                    iterable,
                    body,
                } => {
                    let ty = self.check_expr(iterable);
                    let item = match ty {
                        Some(ValueType::List(id)) => match self.types[id] {
                            TypeInfo::List(inner) => inner,
                            _ => unreachable!(),
                        },
                        Some(ValueType::String) => ValueType::String,
                        Some(ValueType::Range) => ValueType::Int,
                        None | Some(ValueType::Error) => ValueType::Error,
                        _ => {
                            self.error(&iterable.span, "For requires List, string, or range");
                            ValueType::Error
                        }
                    };
                    self.scopes.push(BTreeMap::from([(
                        name.name.clone(),
                        Binding {
                            start: None,
                            ty: item,
                            mutable: false,
                        },
                    )]));
                    self.loop_depth += 1;
                    if let Some(ty) = self.check_block(body) {
                        self.require_same_type(
                            ValueType::Unit,
                            ty,
                            &body.span,
                            "Loop body must be unit",
                        );
                    }
                    self.loop_depth -= 1;
                    self.scopes.pop();
                    completes &= ty.is_some();
                }
                StatementKind::Break | StatementKind::Continue => {
                    if self.loop_depth == 0 {
                        self.error(
                            &statement.span,
                            "Break and continue require an enclosing loop in this function",
                        );
                    }
                    completes = false;
                }
            }
        }

        self.skipped = outer_skipped || !completes;
        let result = match &block.tail {
            Some(tail) if self.skipped && !outer_skipped => {
                self.check_skipped_tail(tail, expected);
                None
            }
            Some(tail) => self.check_expr_expected(tail, expected),
            None if took_tail => Some(ValueType::Error),
            None => Some(ValueType::Unit),
        }
        .filter(|_| completes);
        self.skipped = outer_skipped;
        self.scopes.pop();
        result
    }

    /// A tail that never runs may have any type. Use the expected type only if
    /// the tail needs it, as `[]` does. Nested blocks do not repeat this.
    fn check_skipped_tail(&mut self, tail: &Expr, expected: Option<ValueType>) {
        let count = self.diagnostics.len();
        self.check_expr(tail);
        if expected.is_some() && self.diagnostics.len() > count {
            self.diagnostics.truncate(count);
            self.check_expr_expected(tail, expected);
        }
    }

    fn check_expr(&mut self, expression: &Expr) -> Option<ValueType> {
        let result = self.check_expr_inner(expression);
        self.expression_types
            .insert(expression.span.clone(), result.unwrap_or(ValueType::Never));
        result
    }

    fn check_expr_expected(
        &mut self,
        expression: &Expr,
        expected: Option<ValueType>,
    ) -> Option<ValueType> {
        let previous = self.expected_expr;
        self.expected_expr = expected.filter(|ty| *ty != ValueType::Never);
        let result = self.check_expr(expression);
        self.expected_expr = previous;
        result
    }

    fn error(&mut self, span: &Span, message: &str) {
        self.diagnostics
            .push(Diagnostic::error("UBI0020", message, span.clone()));
    }

    /// Replaces the errors from a list that was read as an index on the `let`
    /// above it. Returns true if it did.
    fn list_as_index(&mut self, name: &str, value: &Expr, count: usize) -> bool {
        let Some((bracket, index)) = new_line_index(value) else {
            return false;
        };
        let unknown = format!("Unknown name: {name}");
        let names_binding = self.diagnostics[count..].iter().any(|d| {
            // The message can end with a hint.
            let found = d.message.split(". ").next();
            d.code == "UBI0010" && found == Some(&unknown) && index.span.start <= d.primary.start
        });
        let other_type = self
            .expression_types
            .get(&index.span)
            .is_some_and(|ty| !matches!(ty, ValueType::Int | ValueType::Error | ValueType::Never));
        if !names_binding && !other_type {
            return false;
        }
        // Unknown names on the line above are separate mistakes.
        let mut position = 0;
        self.diagnostics.retain(|d| {
            position += 1;
            position <= count || (d.code == "UBI0010" && d.primary.end <= bracket.start)
        });
        self.error(bracket, crate::parser::LIST_AS_INDEX);
        true
    }

    fn propagate(&mut self, expression: &Expr, operand: &Expr, ty: ValueType) -> Option<ValueType> {
        if ty == ValueType::Error {
            return Some(ty);
        }
        if self.propagation_allowed && matches!(self.expected_return, Some(ValueType::Option(_))) {
            if let Some(inner) = self.option_inner(ty) {
                return Some(inner);
            }
        }
        let result_args = |ty: ValueType, types: &[TypeInfo]| {
            if let ValueType::Enum(id) = ty {
                if let TypeInfo::Enum { key, arguments, .. } = &types[id] {
                    (key.0.is_empty() && key.1 == "Result").then(|| arguments.clone())
                } else {
                    None
                }
            } else {
                None
            }
        };
        let operand_args = result_args(ty, self.types);
        let return_args = self
            .expected_return
            .and_then(|ty| result_args(ty, self.types));
        if let (Some(operand_args), Some(return_args)) = (operand_args, return_args) {
            if self.propagation_allowed && operand_args[1] == return_args[1] {
                return Some(operand_args[0]);
            }
        }
        self.diagnostics.push(Diagnostic::error(
            "UBI0033",
            if matches!(ty, ValueType::Option(_)) {
                "Option propagation requires a named function explicitly returning Option"
            } else {
                "Propagation requires a named Result-returning function with identical error type"
            },
            if expression.span.start < operand.span.start && expression.span.end == operand.span.end
            {
                Span {
                    end: expression.span.start + 3,
                    ..expression.span.clone()
                }
            } else {
                Span {
                    start: expression.span.end - 1,
                    ..expression.span.clone()
                }
            },
        ));
        Some(ValueType::Error)
    }
    fn check_expr_inner(&mut self, expression: &Expr) -> Option<ValueType> {
        let expected = self.expected_expr.take();
        match &expression.kind {
            ExprKind::List(values) => self.check_list(expression, values, expected),
            ExprKind::Tuple(values) => self.check_tuple(values, expected),
            ExprKind::Await(operand) => self.check_expr_expected(operand, expected),
            ExprKind::Arrow { parameters, body } => self.check_arrow(parameters, body, expected),
            ExprKind::Match { subject, arms } => {
                self.check_match(expression, subject, arms, expected)
            }
            ExprKind::Integer {
                value,
                literal_span,
            } => Some(self.check_integer(value, literal_span, false, literal_span)),
            ExprKind::Float {
                value,
                literal_span,
            } => Some(self.check_float(value, literal_span)),
            ExprKind::String(_) => Some(ValueType::String),
            ExprKind::Bool(_) => Some(ValueType::Bool),
            ExprKind::Unit => Some(ValueType::Unit),
            ExprKind::Name(name) => {
                let ty = self.check_name(name, expected);
                if let Some(target) = self.reference_targets.get(&name.span).cloned() {
                    self.reference_targets
                        .insert(expression.span.clone(), target);
                }
                Some(ty)
            }
            ExprKind::Unary { operator, operand } => {
                if *operator == crate::lexer::Symbol::Minus {
                    if let ExprKind::Integer {
                        value,
                        literal_span,
                    } = &operand.kind
                    {
                        if operand.span == *literal_span {
                            let magnitude = value.parse::<u64>().unwrap_or(u64::MAX);
                            if magnitude > i32::MAX as u64 {
                                let ty =
                                    self.check_integer(value, literal_span, true, &expression.span);
                                self.expression_types.insert(operand.span.clone(), ty);
                                return Some(ty);
                            }
                        }
                    }
                    if let ExprKind::Float {
                        value,
                        literal_span,
                    } = &operand.kind
                    {
                        let span = if operand.span == *literal_span {
                            &expression.span
                        } else {
                            literal_span
                        };
                        let ty = self.check_float(value, span);
                        self.expression_types.insert(operand.span.clone(), ty);
                        return Some(ty);
                    }
                }
                let operand_type = self.check_expr(operand)?;
                match (operator, operand_type) {
                    (_, ValueType::Error) => Some(ValueType::Error),
                    (crate::lexer::Symbol::Minus, ty @ (ValueType::Int | ValueType::Float)) => {
                        Some(ty)
                    }
                    (crate::lexer::Symbol::Bang, ValueType::Bool) => Some(ValueType::Bool),
                    (_, ty) => {
                        self.diagnostics.push(Diagnostic::error(
                            "UBI0020",
                            format!("Invalid operand for unary operator: {}", ty.name()),
                            operand.span.clone(),
                        ));
                        Some(ValueType::Error)
                    }
                }
            }
            ExprKind::Binary {
                left,
                operator,
                right,
            } => {
                let left_type = self.check_expr(left);
                let right_expected = if matches!(
                    operator,
                    crate::lexer::Symbol::EqualEqual | crate::lexer::Symbol::BangEqual
                ) {
                    left_type
                } else {
                    None
                };
                let right_type = self.check_expr_expected(right, right_expected);
                let left_type = left_type?;
                let Some(right_type) = right_type else {
                    // The left operand still runs, so check it alone.
                    let ty = self.binary_type(*operator, left_type, left_type, left, left);
                    // Skipping the right operand completes the expression.
                    return matches!(
                        operator,
                        crate::lexer::Symbol::AndAnd | crate::lexer::Symbol::OrOr
                    )
                    .then_some(ty);
                };
                Some(self.binary_type(*operator, left_type, right_type, left, right))
            }
            ExprKind::Call {
                callee, arguments, ..
            } => self.check_call(expression, callee, arguments, expected),
            ExprKind::Member { object, name } => {
                if let Some(id) = self.enum_namespace(object) {
                    let TypeInfo::Enum {
                        arguments: parameters,
                        variants,
                        ..
                    } = &self.types[id]
                    else {
                        unreachable!()
                    };
                    let parameters = parameters.clone();
                    match variants.get(&name.name) {
                        Some(payloads) if payloads.is_empty() => {
                            let mut mapping = BTreeMap::new();
                            if let Some(expected) = expected {
                                if !infer_type_arguments(
                                    ValueType::Enum(id),
                                    expected,
                                    &mut mapping,
                                    self.records,
                                    self.types,
                                ) {
                                    self.error(&expression.span, "Enum has the wrong nominal type");
                                }
                            }
                            if !self.resolved(&parameters, &mapping) {
                                self.error(
                                    &expression.span,
                                    "Payload-free enum variant requires an expected type",
                                );
                                return Some(ValueType::Error);
                            }
                            return Some(self.substitute(
                                ValueType::Enum(id),
                                &mapping,
                                &expression.span,
                            ));
                        }
                        Some(_) => {
                            self.error(&name.span, "Enum payload variant requires arguments")
                        }
                        None => {
                            self.error(&name.span, &format!("Unknown enum variant {}", name.name))
                        }
                    }
                    return Some(ValueType::Error);
                }
                if self.option_namespace(object) && name.name == "None" {
                    if let Some(ty @ ValueType::Option(_)) = self.known(expected) {
                        return Some(ty);
                    }
                    self.error(
                        &expression.span,
                        "Option.None requires an expected Option type",
                    );
                    return Some(ValueType::Error);
                }
                let (ty, optional) = if let ExprKind::Propagate(inner) = &object.kind {
                    let Some(input) = self.check_expr(inner) else {
                        self.expression_types
                            .insert(object.span.clone(), ValueType::Never);
                        return None;
                    };
                    if let Some(item) = self.option_inner(input) {
                        self.expression_types.insert(object.span.clone(), input);
                        (item, true)
                    } else {
                        let record = self.propagate(object, inner, input)?;
                        self.expression_types.insert(object.span.clone(), record);
                        (record, false)
                    }
                } else {
                    (self.check_expr(object)?, false)
                };
                if ty == ValueType::Error {
                    return Some(ty);
                }
                if let ValueType::Record(id) = ty {
                    if let Some(&field) = self.records[id].fields.get(&name.name) {
                        return Some(if optional {
                            intern_type(self.types, TypeInfo::Option(field))
                        } else {
                            field
                        });
                    }
                }
                self.diagnostics.push(Diagnostic::error(
                    "UBI0030",
                    if matches!(ty, ValueType::Record(_)) {
                        let ValueType::Record(id) = ty else {
                            unreachable!()
                        };
                        let fields = self.records[id].fields.keys().map(String::as_str);
                        format!(
                            "Record has no field named {}{}",
                            name.name,
                            self.did_you_mean(&name.name, fields)
                        )
                    } else if matches!(ty, ValueType::List(_)) && name.name == "push" {
                        "Lists don't change. `append(items, value)` returns a new list".to_owned()
                    } else {
                        format!("Field {} requires a record receiver", name.name)
                    },
                    name.span.clone(),
                ));
                Some(ValueType::Error)
            }
            ExprKind::Record { name, base, fields } => {
                self.check_record(expression, name, base.as_deref(), fields, expected)
            }
            ExprKind::Index { object, index, .. } => {
                let object_ty = self.check_expr(object);
                let index_ty = self.check_expr(index);
                let object_ty = object_ty?;
                if let Some(ty) = index_ty {
                    self.require_same_type(ValueType::Int, ty, &index.span, "Index must be int");
                }
                let item = match object_ty {
                    ValueType::List(id) => match self.types[id] {
                        TypeInfo::List(inner) => inner,
                        _ => unreachable!(),
                    },
                    ValueType::String => ValueType::String,
                    _ => {
                        self.error(&object.span, "Indexing requires List or string");
                        ValueType::Error
                    }
                };
                index_ty?;
                Some(intern_type(self.types, TypeInfo::Option(item)))
            }
            ExprKind::Propagate(operand) => {
                // `let task: Task = jsonDecode(body)?` decodes an Option<Task>.
                let wanted = match self.known(expected) {
                    Some(ty)
                        if ty != ValueType::Error
                            && self.propagation_allowed
                            && matches!(self.expected_return, Some(ValueType::Option(_))) =>
                    {
                        Some(intern_type(self.types, TypeInfo::Option(ty)))
                    }
                    _ => None,
                };
                let ty = self.check_expr_expected(operand, wanted)?;
                self.propagate(expression, operand, ty)
            }
            ExprKind::Block(block) => {
                self.expected_expr = expected;
                self.check_block(block)
            }
            ExprKind::If {
                condition,
                then_branch,
                else_branch,
            } => {
                let condition_type = self.check_expr(condition);
                if let Some(condition_type) = condition_type {
                    self.require_same_type(
                        ValueType::Bool,
                        condition_type,
                        &condition.span,
                        "If condition must be bool",
                    );
                }
                self.expected_expr = expected;
                let then_type = self.check_block(then_branch);
                let else_type = self.check_expr_expected(
                    else_branch,
                    self.known(expected).or(then_type).or(expected),
                );
                condition_type?;
                match (then_type, else_type) {
                    (None, None) => None,
                    (Some(ty), None) | (None, Some(ty)) => Some(ty),
                    (Some(left), Some(right)) => {
                        if left != ValueType::Error && right != ValueType::Error && left != right {
                            self.diagnostics.push(Diagnostic::error(
                                "UBI0020",
                                format!(
                                    "If branches have different types: {} and {}",
                                    left.name(),
                                    right.name()
                                ),
                                else_branch.span.clone(),
                            ));
                            Some(ValueType::Error)
                        } else if left == ValueType::Error || right == ValueType::Error {
                            Some(ValueType::Error)
                        } else {
                            Some(left)
                        }
                    }
                }
            }
        }
    }

    fn check_name(&mut self, name: &Identifier, expected: Option<ValueType>) -> ValueType {
        if let Some(ty) = self.lookup_local(&name.name) {
            if let Some(start) = self
                .scopes
                .iter()
                .rev()
                .find_map(|scope| scope.get(&name.name))
                .and_then(|b| b.start)
            {
                self.locals.insert(name.span.clone(), start);
            }
            return ty;
        }
        let target = self
            .module_symbols
            .get(self.module_id)
            .and_then(|s| s.get(&name.name))
            .cloned();
        if let Some((target, signature)) = target.and_then(|key| {
            self.signatures
                .get(&key)
                .cloned()
                .map(|signature| (key, signature))
        }) {
            let template = intern_type(
                self.types,
                TypeInfo::Function {
                    parameters: signature.parameters.clone(),
                    return_type: signature.return_type.unwrap_or(ValueType::Error),
                },
            );
            let mut mapping = BTreeMap::new();
            if let Some(expected) = expected {
                if !infer_type_arguments(template, expected, &mut mapping, self.records, self.types)
                {
                    self.error(&name.span, "Function reference has the wrong type");
                }
            }
            if !signature.type_parameters.is_empty()
                && !self.resolved(&signature.type_parameters, &mapping)
            {
                self.error(
                    &name.span,
                    "Generic function requires an established function type",
                );
                return ValueType::Error;
            }
            let result = self.substitute(template, &mapping, &name.span);
            self.reference_targets.insert(name.span.clone(), target);
            return result;
        }
        self.diagnostics.push(Diagnostic::error(
            "UBI0010",
            self.unknown_name(&name.name),
            name.span.clone(),
        ));
        ValueType::Error
    }

    fn substitute(
        &mut self,
        ty: ValueType,
        mapping: &BTreeMap<usize, ValueType>,
        span: &Span,
    ) -> ValueType {
        match substitute_type(ty, mapping, self.records, self.types) {
            Ok(value) => value,
            Err(error) => {
                self.diagnostics.push(substitution_diagnostic(error, span));
                ValueType::Error
            }
        }
    }

    fn substitute_for_hint(
        &mut self,
        ty: ValueType,
        mapping: &BTreeMap<usize, ValueType>,
        span: &Span,
    ) -> ValueType {
        match substitute_type_unchecked(ty, mapping, self.records, self.types) {
            Ok(value) => value,
            Err(error) => {
                self.diagnostics.push(substitution_diagnostic(error, span));
                ValueType::Error
            }
        }
    }

    /// Type arguments fixed by the surrounding type, and whether the template can
    /// have that type at all. A mismatch only matters if the value is produced.
    fn expected_mapping(
        &self,
        template: ValueType,
        expected: Option<ValueType>,
    ) -> (BTreeMap<usize, ValueType>, bool) {
        let mut mapping = BTreeMap::new();
        let fits = expected.is_none_or(|expected| {
            infer_type_arguments(template, expected, &mut mapping, self.records, self.types)
        });
        if !fits {
            mapping.clear();
        }
        (mapping, fits)
    }

    fn resolved(&self, parameters: &[ValueType], mapping: &BTreeMap<usize, ValueType>) -> bool {
        parameters
            .iter()
            .all(|p| matches!(p, ValueType::Parameter(id) if self.known(mapping.get(id).copied()).is_some()))
    }

    fn hint(
        &mut self,
        ty: ValueType,
        parameters: &[ValueType],
        mapping: &BTreeMap<usize, ValueType>,
        expr: &Expr,
    ) -> ValueType {
        let mut mapping = mapping.clone();
        for parameter in parameters {
            if let ValueType::Parameter(id) = parameter {
                mapping.entry(*id).or_insert(ValueType::Never);
            }
        }
        self.substitute_for_hint(ty, &mapping, &expr.span)
    }

    /// The expected type if every part of it is known. A hint marks the parts
    /// that inference has not established yet with `Never`. They may guide
    /// nested expressions but must not become the type of a value.
    fn known(&self, expected: Option<ValueType>) -> Option<ValueType> {
        expected.filter(|ty| !has_unknown(*ty, self.records, self.types))
    }

    fn generic_values(
        &mut self,
        values: &[&Expr],
        templates: &[ValueType],
        parameters: &[ValueType],
        mapping: &mut BTreeMap<usize, ValueType>,
    ) -> bool {
        let mut completes = true;
        let mut pending: Vec<usize> = (0..values.len()).collect();
        loop {
            let mut deferred = Vec::new();
            for index in &pending {
                let value = values[*index];
                let hint = templates
                    .get(*index)
                    .map(|ty| self.hint(*ty, parameters, mapping, value));
                // Retrying only helps if another value can supply more types.
                let speculative =
                    pending.len() > 1 && self.known(hint).is_none() && needs_context(value);
                let diagnostic_count = self.diagnostics.len();
                let old_types = speculative.then(|| self.expression_types.clone());
                let old_references = speculative.then(|| self.reference_targets.clone());
                let actual = self.check_expr_expected(value, hint);
                if speculative && self.diagnostics.len() > diagnostic_count {
                    self.diagnostics.truncate(diagnostic_count);
                    self.expression_types = old_types.unwrap();
                    self.reference_targets = old_references.unwrap();
                    deferred.push(*index);
                    continue;
                }
                if let (Some(template), Some(actual)) = (templates.get(*index), actual) {
                    if !infer_type_arguments(*template, actual, mapping, self.records, self.types) {
                        self.error(&value.span, "Conflicting generic type arguments");
                    }
                }
                completes &= actual.is_some();
            }
            if deferred.is_empty() {
                break;
            }
            if deferred.len() == pending.len() {
                for index in deferred {
                    let value = values[index];
                    let hint = templates
                        .get(index)
                        .map(|ty| self.hint(*ty, parameters, mapping, value));
                    let actual = self.check_expr_expected(value, hint);
                    if let (Some(template), Some(actual)) = (templates.get(index), actual) {
                        if !infer_type_arguments(
                            *template,
                            actual,
                            mapping,
                            self.records,
                            self.types,
                        ) {
                            self.error(&value.span, "Conflicting generic type arguments");
                        }
                    }
                    completes &= actual.is_some();
                }
                break;
            }
            pending = deferred;
        }
        completes
    }

    fn check_record(
        &mut self,
        expression: &Expr,
        name: &Identifier,
        base: Option<&Expr>,
        fields: &[(Identifier, Expr)],
        expected: Option<ValueType>,
    ) -> Option<ValueType> {
        let id = if self.lookup_local(&name.name).is_none() {
            self.module_symbols
                .get(self.module_id)
                .and_then(|s| s.get(&name.name))
                .and_then(|k| self.record_keys.get(k))
                .copied()
        } else {
            None
        };
        let Some(id) = id else {
            self.diagnostics.push(Diagnostic::error(
                "UBI0010",
                format!("Unknown record: {}", name.name),
                name.span.clone(),
            ));
            return Some(ValueType::Error);
        };
        let record = self.records[id].clone();
        if let Some(bounds) = record.bounds {
            for (_, value) in fields {
                let measure = if record.fields["value"] == ValueType::String {
                    "length"
                } else {
                    "value"
                };
                match bounds.literal(value) {
                    Some(true) => {}
                    Some(false) => self.error(&value.span, &format!(
                        "{} {measure} must be between {} and {}", name.name, bounds.min, bounds.max
                    )),
                    None => self.error(&value.span, &format!(
                        "Expected a literal for {}. For runtime input use let checked: Option<{}> = refine(input)", name.name, name.name
                    )),
                }
            }
        }
        let (mut mapping, fits) = self.expected_mapping(ValueType::Record(id), expected);
        let mut completes = true;
        if let Some(base) = base {
            let hint = self.hint(ValueType::Record(id), &record.arguments, &mapping, base);
            let actual = self.check_expr_expected(base, Some(hint));
            if let Some(actual) = actual {
                if !infer_type_arguments(
                    ValueType::Record(id),
                    actual,
                    &mut mapping,
                    self.records,
                    self.types,
                ) {
                    self.error(&base.span, "Record update base has the wrong type");
                }
            }
            completes &= actual.is_some();
        }
        let mut seen = BTreeSet::new();
        let mut values = Vec::new();
        let mut templates = Vec::new();
        for (field, value) in fields {
            let duplicate = !seen.insert(field.name.clone());
            if duplicate || !record.fields.contains_key(&field.name) {
                let issue = if duplicate { "Duplicate" } else { "Unknown" };
                let hint = if duplicate {
                    String::new()
                } else {
                    // A field this literal already sets is not the one meant.
                    let unset = record.fields.keys().map(String::as_str);
                    let unset = unset.filter(|known| !fields.iter().any(|(f, _)| f.name == *known));
                    self.did_you_mean(&field.name, unset)
                };
                self.diagnostics.push(Diagnostic::error(
                    "UBI0030",
                    format!("{issue} field {} in record {}{hint}", field.name, name.name),
                    field.span.clone(),
                ));
            }
            values.push(value);
            templates.push(
                record
                    .fields
                    .get(&field.name)
                    .copied()
                    .unwrap_or(ValueType::Error),
            );
        }
        completes &= self.generic_values(&values, &templates, &record.arguments, &mut mapping);
        if base.is_none() {
            let missing: Vec<_> = record
                .fields
                .keys()
                .filter(|field| !seen.contains(*field))
                .map(String::as_str)
                .collect();
            if !missing.is_empty() {
                self.diagnostics.push(Diagnostic::error(
                    "UBI0030",
                    format!("Missing fields in {}: {}", name.name, missing.join(", ")),
                    expression.span.clone(),
                ));
            }
        }
        if !completes {
            return None;
        }
        if !fits {
            self.error(&expression.span, "Record has the wrong nominal type");
        }
        if !self.resolved(&record.arguments, &mapping) {
            self.error(&expression.span, "Unresolved record type arguments");
            return Some(ValueType::Error);
        }
        Some(self.substitute(ValueType::Record(id), &mapping, &expression.span))
    }

    fn check_call(
        &mut self,
        call: &Expr,
        callee: &Expr,
        arguments: &[Expr],
        expected: Option<ValueType>,
    ) -> Option<ValueType> {
        let result = self.check_direct_call(call, callee, arguments, expected);
        let (ExprKind::Name(name), Some(receiver)) = (&callee.kind, arguments.first()) else {
            return result;
        };
        if !self.dot_calls.contains(&name.span) {
            return result;
        }
        // Reuse the receiver type found above. Checking it again would make
        // long chains exponential.
        let ty = match self.expression_types.get(&receiver.span) {
            Some(ty) => *ty,
            None => return result,
        };
        let ValueType::Record(id) = ty else {
            return result;
        };
        let Some(ValueType::Function(field)) = self.records[id].fields.get(&name.name) else {
            return result;
        };
        let TypeInfo::Function { return_type, .. } = self.types[*field] else {
            unreachable!()
        };
        // This pass is discarded. Continue with the field's result so later
        // calls in the chain resolve now.
        self.field_calls.insert(name.span.clone());
        Some(return_type)
    }

    fn check_direct_call(
        &mut self,
        call: &Expr,
        callee: &Expr,
        arguments: &[Expr],
        expected: Option<ValueType>,
    ) -> Option<ValueType> {
        if let ExprKind::Name(name) = &callee.kind {
            if self.lookup_local(&name.name).is_none() {
                if let Some((target, signature)) = self
                    .module_symbols
                    .get(self.module_id)
                    .and_then(|s| s.get(&name.name))
                    .and_then(|key| self.signatures.get(key).map(|s| (key.clone(), s.clone())))
                {
                    if !signature.type_parameters.is_empty() {
                        self.arity(call, arguments, signature.parameters.len());
                        let (mut mapping, fits) = self.expected_mapping(
                            signature.return_type.unwrap_or(ValueType::Error),
                            expected,
                        );
                        let completes = self.generic_values(
                            &arguments.iter().collect::<Vec<_>>(),
                            &signature.parameters,
                            &signature.type_parameters,
                            &mut mapping,
                        );
                        let template = intern_type(
                            self.types,
                            TypeInfo::Function {
                                parameters: signature.parameters.clone(),
                                return_type: signature.return_type.unwrap_or(ValueType::Error),
                            },
                        );
                        if !completes {
                            // The interpreter still evaluates the callee first.
                            let ty = self.substitute_for_hint(template, &mapping, &callee.span);
                            self.expression_types.insert(callee.span.clone(), ty);
                            self.reference_targets.insert(callee.span.clone(), target);
                            return None;
                        }
                        if !fits {
                            self.error(&call.span, "Generic result has the wrong type");
                        }
                        if !self.resolved(&signature.type_parameters, &mapping) {
                            self.error(&call.span, "Unresolved function type arguments");
                            return Some(ValueType::Error);
                        }
                        let function_type = self.substitute(template, &mapping, &callee.span);
                        self.expression_types
                            .insert(callee.span.clone(), function_type);
                        self.reference_targets.insert(callee.span.clone(), target);
                        let return_type = match function_type {
                            ValueType::Function(id) => match self.types[id] {
                                TypeInfo::Function { return_type, .. } => return_type,
                                _ => unreachable!(),
                            },
                            _ => ValueType::Error,
                        };
                        return Some(return_type);
                    }
                }
            }
        }
        if let ExprKind::Member { object, name } = &callee.kind {
            if let Some(id) = self.enum_namespace(object) {
                let TypeInfo::Enum {
                    arguments: parameters,
                    variants,
                    ..
                } = self.types[id].clone()
                else {
                    unreachable!()
                };
                let Some(payloads) = variants.get(&name.name) else {
                    self.error(&name.span, &format!("Unknown enum variant {}", name.name));
                    for value in arguments {
                        self.check_expr(value);
                    }
                    return Some(ValueType::Error);
                };
                if payloads.is_empty() {
                    self.error(&callee.span, "Payload-free enum variant cannot be called");
                }
                self.arity(call, arguments, payloads.len());
                let (mut mapping, fits) = self.expected_mapping(ValueType::Enum(id), expected);
                let completes = self.generic_values(
                    &arguments.iter().collect::<Vec<_>>(),
                    payloads,
                    &parameters,
                    &mut mapping,
                );
                if !completes {
                    return None;
                }
                if !fits {
                    self.error(&call.span, "Enum result has the wrong type");
                }
                if !self.resolved(&parameters, &mapping) {
                    self.error(&call.span, "Unresolved enum type arguments");
                    return Some(ValueType::Error);
                }
                return Some(self.substitute(ValueType::Enum(id), &mapping, &call.span));
            }
            if self.option_namespace(object) && name.name == "Some" {
                self.arity(call, arguments, 1);
                let inner_expected = expected.and_then(|ty| self.option_inner(ty));
                let Some(value) = arguments.first() else {
                    return Some(ValueType::Error);
                };
                let inner = self.check_expr_expected(value, inner_expected)?;
                if !self.aggregate_allowed(inner, &value.span) {
                    return Some(ValueType::Error);
                }
                for value in arguments.iter().skip(1) {
                    self.check_expr(value);
                }
                return Some(intern_type(self.types, TypeInfo::Option(inner)));
            }
        }
        if let ExprKind::Name(name) = &callee.kind {
            if self.lookup_local(&name.name).is_none() && builtin_name(&name.name) {
                return self.check_builtin(call, &name.name, arguments, expected);
            }
        }
        let callee_ty = self.check_expr(callee);
        let Some(callee_ty) = callee_ty else {
            for argument in arguments {
                self.check_expr(argument);
            }
            return None;
        };
        let ValueType::Function(id) = callee_ty else {
            for argument in arguments {
                self.check_expr(argument);
            }
            if callee_ty != ValueType::Error {
                self.error(&callee.span, "Call requires a function value");
            }
            return Some(ValueType::Error);
        };
        let TypeInfo::Function {
            parameters,
            return_type,
        } = self.types[id].clone()
        else {
            unreachable!()
        };
        self.arity(call, arguments, parameters.len());
        let mut completes = true;
        for (index, argument) in arguments.iter().enumerate() {
            let expected = parameters.get(index).copied();
            let actual = self.check_expr_expected(argument, expected);
            if let (Some(expected), Some(actual)) = (expected, actual) {
                self.require_same_type(
                    expected,
                    actual,
                    &argument.span,
                    "Function argument has the wrong type",
                );
            }
            completes &= actual.is_some();
        }
        completes.then_some(return_type)
    }

    fn arity(&mut self, call: &Expr, arguments: &[Expr], count: usize) {
        if arguments.len() != count {
            let target = match &call.kind {
                ExprKind::Call { callee, .. } => match &callee.kind {
                    ExprKind::Name(name) | ExprKind::Member { name, .. } => name.name.as_str(),
                    _ => "Function",
                },
                _ => "Function",
            };
            let noun = if count == 1 { "argument" } else { "arguments" };
            self.diagnostics.push(Diagnostic::error(
                "UBI0023",
                format!("{target} expects {count} {noun}, found {}", arguments.len()),
                call.span.clone(),
            ));
        }
    }

    fn enum_namespace(&self, object: &Expr) -> Option<usize> {
        let ExprKind::Name(name) = &object.kind else {
            return None;
        };
        if self.lookup_local(&name.name).is_some() {
            return None;
        }
        self.enum_id(&name.name)
    }

    fn option_namespace(&self, object: &Expr) -> bool {
        matches!(&object.kind, ExprKind::Name(name)
            if name.name == "Option" && self.lookup_local("Option").is_none())
    }

    fn enum_id(&self, name: &str) -> Option<usize> {
        if matches!(name, "Result" | "HostError") {
            return enum_type(self.types, &(String::new(), name.to_owned()));
        }
        if name == "Result" {
            return enum_type(self.types, &(String::new(), "Result".to_owned()));
        }
        self.module_symbols
            .get(self.module_id)
            .and_then(|symbols| symbols.get(name))
            .and_then(|key| enum_type(self.types, key))
    }

    fn option_inner(&self, ty: ValueType) -> Option<ValueType> {
        if let ValueType::Option(id) = ty {
            if let TypeInfo::Option(inner) = self.types[id] {
                return Some(inner);
            }
        }
        None
    }

    fn list_inner(&self, ty: ValueType) -> Option<ValueType> {
        if let ValueType::List(id) = ty {
            if let TypeInfo::List(inner) = self.types[id] {
                return Some(inner);
            }
        }
        None
    }

    fn aggregate_allowed(&mut self, ty: ValueType, span: &Span) -> bool {
        if ty == ValueType::Range {
            self.error(span, "Range values cannot be stored in aggregates");
            false
        } else {
            true
        }
    }

    fn check_tuple(&mut self, values: &[Expr], expected: Option<ValueType>) -> Option<ValueType> {
        let expected_elements = expected.and_then(|ty| {
            if let ValueType::Tuple(id) = ty {
                if let TypeInfo::Tuple(elements) = &self.types[id] {
                    return Some(elements.clone());
                }
            }
            None
        });
        let mut elements = Vec::new();
        let mut completes = true;
        for (index, value) in values.iter().enumerate() {
            let expected = expected_elements
                .as_ref()
                .and_then(|elements| elements.get(index))
                .copied();
            if let Some(actual) = self.check_expr_expected(value, expected) {
                self.aggregate_allowed(actual, &value.span);
                if let Some(expected) = self.known(expected) {
                    self.require_same_type(
                        expected,
                        actual,
                        &value.span,
                        "Tuple element has the wrong type",
                    );
                }
                elements.push(actual);
            } else {
                completes = false;
            }
        }
        completes.then(|| intern_type(self.types, TypeInfo::Tuple(elements)))
    }

    fn check_list(
        &mut self,
        expression: &Expr,
        values: &[Expr],
        expected: Option<ValueType>,
    ) -> Option<ValueType> {
        let hint = expected.and_then(|ty| self.list_inner(ty));
        let mut inner = self.known(hint);
        let mut completes = true;
        // Delay only elements that cannot supply their own type. The AST
        // stays in source order for evaluation and code generation.
        let first = if inner.is_some() {
            0
        } else {
            values
                .iter()
                .position(|value| match &value.kind {
                    ExprKind::List(items) => !items.is_empty(),
                    ExprKind::Arrow { .. } => !needs_context(value),
                    _ => true,
                })
                .unwrap_or(0)
        };
        let (deferred, rest) = values.split_at(first);
        for value in rest.iter().chain(deferred) {
            let actual = self.check_expr_expected(value, inner.or(hint));
            if let Some(actual) = actual {
                self.aggregate_allowed(actual, &value.span);
                if let Some(expected) = inner {
                    self.require_same_type(
                        expected,
                        actual,
                        &value.span,
                        "List elements must have the same type",
                    );
                } else {
                    inner = Some(actual);
                }
            } else {
                completes = false;
            }
        }
        if !completes {
            return None;
        }
        let Some(inner) = inner else {
            self.error(
                &expression.span,
                "Empty list requires an expected List type",
            );
            return Some(ValueType::Error);
        };
        Some(intern_type(self.types, TypeInfo::List(inner)))
    }

    fn check_arrow(
        &mut self,
        parameters: &[Parameter],
        body: &Expr,
        expected: Option<ValueType>,
    ) -> Option<ValueType> {
        let previous_scopes = self.scopes.clone();
        for scope in &mut self.scopes {
            for binding in scope.values_mut() {
                binding.mutable = false;
            }
        }
        self.scopes.push(BTreeMap::new());
        let mut parameter_types = Vec::new();
        for (index, parameter) in parameters.iter().enumerate() {
            let ty = if parameter.ty.name == "$item" {
                expected
                    .and_then(|t| match t {
                        ValueType::Function(i) => match &self.types[i] {
                            TypeInfo::Function { parameters, .. } => parameters.get(index).copied(),
                            _ => None,
                        },
                        _ => None,
                    })
                    .filter(|ty| self.known(Some(*ty)).is_some())
                    .unwrap_or_else(|| {
                        self.error(&parameter.name.span, &format!(
                            "Cannot infer type of closure parameter {}. Add a type annotation, for example ({}: int) => ...",
                            parameter.name.name, parameter.name.name
                        ));
                        ValueType::Error
                    })
            } else {
                type_from_syntax(
                    &parameter.ty,
                    self.module_id,
                    self.module_symbols,
                    self.record_keys,
                    &self.type_parameters,
                    self.records,
                    self.types,
                    &mut self.diagnostics,
                )
            };
            parameter_types.push(ty);
            if self
                .scopes
                .last_mut()
                .unwrap()
                .insert(
                    parameter.name.name.clone(),
                    Binding {
                        start: None,
                        ty,
                        mutable: false,
                    },
                )
                .is_some()
            {
                self.diagnostics.push(Diagnostic::error(
                    "UBI0011",
                    format!("Duplicate parameter: {}", parameter.name.name),
                    parameter.name.span.clone(),
                ));
            }
        }
        let previous_propagation = std::mem::replace(&mut self.propagation_allowed, false);
        let previous_return = self.expected_return.take();
        let previous_inferred = self.inferred_return.take();
        let previous_loop = std::mem::replace(&mut self.loop_depth, 0);
        let previous_skipped = std::mem::replace(&mut self.skipped, false);
        let return_hint = expected.and_then(|ty| match ty {
            ValueType::Function(id) => match self.types[id] {
                TypeInfo::Function { return_type, .. } if return_type != ValueType::Error => {
                    Some(return_type)
                }
                _ => None,
            },
            _ => None,
        });
        let expected_return = self.known(return_hint);
        self.expected_return = expected_return;
        if let Some(ty) = self.check_expr_expected(body, return_hint) {
            self.record_return(ty, body.span.clone());
        }
        let return_type = expected_return
            .or(self.inferred_return)
            .unwrap_or(ValueType::Error);
        self.propagation_allowed = previous_propagation;
        self.expected_return = previous_return;
        self.inferred_return = previous_inferred;
        self.loop_depth = previous_loop;
        self.skipped = previous_skipped;
        self.scopes = previous_scopes;
        Some(intern_type(
            self.types,
            TypeInfo::Function {
                parameters: parameter_types,
                return_type,
            },
        ))
    }

    /// Writes an uncovered case as the pattern that would cover it.
    fn missing_case<'c>(
        &self,
        ty: ValueType,
        choices: &mut impl Iterator<Item = &'c String>,
    ) -> String {
        let Some(choice) = choices.next().filter(|choice| *choice != "_") else {
            return "_".into();
        };
        let (name, payloads) = match ty {
            ValueType::Tuple(id) => match &self.types[id] {
                TypeInfo::Tuple(elements) => (String::new(), elements.clone()),
                _ => unreachable!(),
            },
            ValueType::Unit => return "()".into(),
            ValueType::Option(id) => match self.types[id] {
                TypeInfo::Option(inner) if choice == "Some" => {
                    ("Option.Some".to_owned(), vec![inner])
                }
                _ => return "Option.None".into(),
            },
            ValueType::Enum(id) => match &self.types[id] {
                TypeInfo::Enum { key, variants, .. } => {
                    (format!("{}.{choice}", key.1), variants[choice].clone())
                }
                _ => unreachable!(),
            },
            _ => return choice.clone(),
        };
        if payloads.is_empty() {
            return name;
        }
        let payloads: Vec<_> = payloads
            .into_iter()
            .map(|payload| self.missing_case(payload, choices))
            .collect();
        format!("{name}({})", payloads.join(", "))
    }

    fn check_match(
        &mut self,
        expression: &Expr,
        subject: &Expr,
        arms: &[MatchArm],
        expected: Option<ValueType>,
    ) -> Option<ValueType> {
        let subject_type = self.check_expr(subject);
        let mut subject_ty = subject_type.unwrap_or(ValueType::Error);
        if let Some(message) = self.shorthand_mismatch(arms, subject_ty) {
            self.error(&subject.span, message);
            subject_ty = ValueType::Error;
        }
        let mut result = self.known(expected);
        let mut completes = false;
        let mut patterns_fit = true;
        for arm in arms {
            self.scopes.push(BTreeMap::new());
            let errors = self.diagnostics.len();
            self.check_pattern(&arm.pattern, subject_ty);
            patterns_fit &= self.diagnostics.len() == errors;
            if let Some(guard) = &arm.guard {
                if let Some(ty) = self.check_expr(guard) {
                    self.require_same_type(
                        ValueType::Bool,
                        ty,
                        &guard.span,
                        "Match guard must be bool",
                    );
                }
            }
            if let Some(ty) = self.check_expr_expected(&arm.body, result.or(expected)) {
                if let Some(expected) = result {
                    self.require_same_type(
                        expected,
                        ty,
                        &arm.body.span,
                        "Match arms must have the same type",
                    );
                } else {
                    result = Some(ty);
                }
                completes = true;
            }
            self.scopes.pop();
        }
        let patterns: Vec<&Pattern> = arms
            .iter()
            .filter(|arm| arm.guard.is_none())
            .map(|arm| &arm.pattern)
            .collect();
        if subject_ty != ValueType::Error && patterns_fit {
            match missing_cases(subject_ty, &patterns, self.types) {
                Ok(missing) if missing.is_empty() => {}
                Ok(missing) => {
                    let missing: Vec<_> = missing
                        .iter()
                        .map(|case| self.missing_case(subject_ty, &mut case.iter()))
                        .collect();
                    let hint = if missing == ["_"] {
                        "Add a `_` case".to_owned()
                    } else if missing.len() > MAX_MISSING_CASES {
                        let shown = missing[..MAX_MISSING_CASES].join(", ");
                        format!("Missing: {shown} and more")
                    } else {
                        format!("Missing: {}", missing.join(", "))
                    };
                    self.error(
                        &expression.span,
                        &format!("Match patterns are not exhaustive. {hint}"),
                    );
                }
                Err(()) => self.diagnostics.push(Diagnostic::error(
                    "UBI0090",
                    "Match coverage resource limit exceeded",
                    expression.span.clone(),
                )),
            }
        }
        if completes && subject_type.is_some() {
            result
        } else {
            None
        }
    }

    fn check_let_pattern(&mut self, pattern: &Pattern, expected: ValueType) {
        match &pattern.kind {
            PatternKind::Wildcard => {}
            PatternKind::Binding(name) => {
                let scope = self.scopes.last_mut().unwrap();
                if scope.contains_key(&name.name) {
                    self.diagnostics.push(Diagnostic::error(
                        "UBI0011",
                        "Duplicate pattern binding",
                        name.span.clone(),
                    ));
                } else {
                    scope.insert(
                        name.name.clone(),
                        Binding {
                            start: None,
                            ty: expected,
                            mutable: false,
                        },
                    );
                }
            }
            PatternKind::Tuple(patterns) => {
                let elements = match expected {
                    ValueType::Unit if patterns.is_empty() => Some(Vec::new()),
                    ValueType::Error => Some(vec![ValueType::Error; patterns.len()]),
                    ValueType::Tuple(id) => match &self.types[id] {
                        TypeInfo::Tuple(elements) if elements.len() == patterns.len() => {
                            Some(elements.clone())
                        }
                        _ => None,
                    },
                    _ => None,
                };
                if let Some(elements) = elements {
                    for (pattern, ty) in patterns.iter().zip(elements) {
                        self.check_let_pattern(pattern, ty);
                    }
                } else {
                    self.diagnostics.push(Diagnostic::error(
                        "UBI0031",
                        "Tuple pattern requires a tuple of the same arity",
                        pattern.span.clone(),
                    ));
                }
            }
            _ => self.diagnostics.push(Diagnostic::error(
                "UBI0031",
                "Let patterns must be irrefutable names, wildcards or tuples",
                pattern.span.clone(),
            )),
        }
    }

    /// `??` and `try ... catch` become a match, so a wrong subject is reported once
    /// in the words of the source instead of once for each hidden arm.
    fn shorthand_mismatch(&self, arms: &[MatchArm], subject: ValueType) -> Option<&'static str> {
        let hidden = |pattern: &Pattern, hidden: &str| matches!(&pattern.kind, PatternKind::Binding(name) if name.name == hidden);
        match &arms.first()?.pattern.kind {
            _ if subject == ValueType::Error => None,
            PatternKind::Some(inner) if hidden(inner, "$present") => self
                .option_inner(subject)
                .is_none()
                .then_some("The left side of `??` must be an Option"),
            PatternKind::Variant { payloads, .. }
                if payloads.first().is_some_and(|inner| hidden(inner, "$ok")) =>
            {
                let result = matches!(subject, ValueType::Enum(id)
                    if matches!(&self.types[id], TypeInfo::Enum { key, .. } if key.0.is_empty() && key.1 == "Result"));
                (!result).then_some("`try ... catch` requires a Result")
            }
            _ => None,
        }
    }

    /// A pattern that does not fit still binds its names, so later uses are not
    /// reported as unknown.
    fn check_pattern(&mut self, pattern: &Pattern, expected: ValueType) {
        match &pattern.kind {
            PatternKind::Tuple(patterns) => {
                let elements = match expected {
                    ValueType::Unit if patterns.is_empty() => Some(Vec::new()),
                    ValueType::Error => Some(vec![ValueType::Error; patterns.len()]),
                    ValueType::Tuple(id) => match &self.types[id] {
                        TypeInfo::Tuple(elements) if elements.len() == patterns.len() => {
                            Some(elements.clone())
                        }
                        _ => None,
                    },
                    _ => None,
                };
                let fits = elements.is_some();
                let elements = elements.unwrap_or_else(|| vec![ValueType::Error; patterns.len()]);
                for (pattern, ty) in patterns.iter().zip(elements) {
                    self.check_pattern(pattern, ty);
                }
                if !fits {
                    self.diagnostics.push(Diagnostic::error(
                        "UBI0031",
                        "Tuple pattern requires a tuple of the same arity",
                        pattern.span.clone(),
                    ));
                }
            }
            PatternKind::Wildcard => {}
            PatternKind::Binding(name) => {
                if self
                    .scopes
                    .last_mut()
                    .unwrap()
                    .insert(
                        name.name.clone(),
                        Binding {
                            start: None,
                            ty: expected,
                            mutable: false,
                        },
                    )
                    .is_some()
                {
                    self.error(&name.span, "Duplicate pattern binding");
                }
            }
            PatternKind::Integer(raw) => {
                let valid = raw.parse::<i32>().is_ok();
                if !valid {
                    self.error(
                        &pattern.span,
                        "Pattern integer is outside signed 32-bit range",
                    );
                }
                self.require_same_type(
                    ValueType::Int,
                    expected,
                    &pattern.span,
                    "Pattern has the wrong type",
                );
            }
            PatternKind::String(_) => self.require_same_type(
                ValueType::String,
                expected,
                &pattern.span,
                "Pattern has the wrong type",
            ),
            PatternKind::Bool(_) => self.require_same_type(
                ValueType::Bool,
                expected,
                &pattern.span,
                "Pattern has the wrong type",
            ),
            PatternKind::Some(inner) => {
                let ty = self.option_inner(expected);
                if ty.is_none() && expected != ValueType::Error {
                    self.error(&pattern.span, "Option pattern requires Option subject");
                }
                self.check_pattern(inner, ty.unwrap_or(ValueType::Error));
            }
            PatternKind::None => {
                if self.option_inner(expected).is_none() && expected != ValueType::Error {
                    self.error(&pattern.span, "Option pattern requires Option subject");
                }
            }
            PatternKind::Variant {
                qualifier,
                name,
                payloads,
                called,
            } => {
                let template = self.enum_id(&qualifier.name);
                let id = if let (Some(template), ValueType::Enum(actual)) = (template, expected) {
                    let (TypeInfo::Enum { key: a, .. }, TypeInfo::Enum { key: b, .. }) =
                        (&self.types[template], &self.types[actual])
                    else {
                        unreachable!()
                    };
                    (a == b).then_some(actual)
                } else {
                    None
                };
                // An unknown subject was already reported.
                if id.is_none() && (template.is_none() || expected != ValueType::Error) {
                    self.error(&qualifier.span, "Enum pattern has the wrong nominal type");
                }
                let declared = id.and_then(|id| {
                    if let TypeInfo::Enum { variants, .. } = &self.types[id] {
                        variants.get(&name.name).cloned()
                    } else {
                        None
                    }
                });
                match &declared {
                    Some(types)
                        if types.len() == payloads.len() && *called == !types.is_empty() => {}
                    Some(_) => {
                        self.error(&pattern.span, "Enum pattern has the wrong payload arity")
                    }
                    None if id.is_some() => self.error(
                        &name.span,
                        &format!("Unknown enum pattern variant {}", name.name),
                    ),
                    None => {}
                }
                for (index, payload) in payloads.iter().enumerate() {
                    let ty = declared
                        .as_ref()
                        .and_then(|types| types.get(index))
                        .copied()
                        .unwrap_or(ValueType::Error);
                    self.check_pattern(payload, ty);
                }
            }
        }
    }

    fn check_builtin(
        &mut self,
        call: &Expr,
        name: &str,
        arguments: &[Expr],
        expected: Option<ValueType>,
    ) -> Option<ValueType> {
        use ValueType::{Bool, Error, Float, Int, Range, String};
        if name.starts_with("map") && name != "map" {
            return self.check_map_builtin(call, name, arguments, expected);
        }
        if crate::effects::host_effect(name).is_some() {
            return self.check_host_builtin(call, name, arguments);
        }
        let count = match name {
            "range" | "append" | "map" | "filter" | "find" | "contains" | "startsWith"
            | "endsWith" | "split" | "join" | "min" | "max" | "pow" | "indexOf" | "lastIndexOf"
            | "daysInMonth" | "anyMatch" | "allMatch" | "countWhere" | "findIndex"
            | "concatLists" | "jsonDecodeAt" => 2,
            "set" | "fold" | "replace" | "slice" | "sliceList" | "clamp" => 3,
            _ => 1,
        };
        self.arity(call, arguments, count);
        if arguments.len() != count {
            for arg in arguments {
                self.check_expr(arg);
            }
            return Some(Error);
        }
        let list_expected = if matches!(
            name,
            "append" | "filter" | "reverseList" | "sliceList" | "concatLists"
        ) {
            expected
        } else if name == "set" {
            expected.and_then(|ty| self.option_inner(ty))
        } else if name == "find" {
            let item = expected.and_then(|ty| self.option_inner(ty));
            item.map(|item| intern_type(self.types, TypeInfo::List(item)))
        } else if name == "sortedInts" {
            Some(intern_type(self.types, TypeInfo::List(Int)))
        } else if name == "join" {
            Some(intern_type(self.types, TypeInfo::List(String)))
        } else {
            None
        };
        // Without a list type, a later argument may establish the element type.
        // Check that argument first, and only once. Evaluation order is unchanged.
        let mut early = None;
        let mut list_hint = list_expected;
        if self.known(list_expected).is_none() && lacks_element_type(&arguments[0]) {
            let callback = |parameters: usize, return_type| TypeInfo::Function {
                parameters: vec![ValueType::Never; parameters],
                return_type,
            };
            let source = match name {
                "append" => Some((1, None)),
                "set" => Some((2, None)),
                "concatLists" if !lacks_element_type(&arguments[1]) => Some((1, None)),
                "map" => {
                    let item = expected.and_then(|ty| self.list_inner(ty));
                    Some((1, Some(callback(1, item.unwrap_or(ValueType::Never)))))
                }
                "filter" | "find" | "anyMatch" | "allMatch" | "countWhere" | "findIndex" => {
                    Some((1, Some(callback(1, Bool))))
                }
                "fold" => Some((2, Some(callback(2, expected.unwrap_or(ValueType::Never))))),
                _ => None,
            };
            if let Some((index, hint)) = source {
                let hint = hint.map(|hint| intern_type(self.types, hint));
                let ty = self.check_expr_expected(&arguments[index], hint);
                early = Some((index, ty));
                let item = match ty {
                    Some(ValueType::Function(id)) if hint.is_some() => match &self.types[id] {
                        TypeInfo::Function { parameters, .. } => parameters.last().copied(),
                        _ => None,
                    },
                    Some(list) if name == "concatLists" => self.list_inner(list),
                    ty => ty,
                };
                if let Some(item) = item.filter(|ty| *ty != Error) {
                    list_hint = Some(intern_type(self.types, TypeInfo::List(item)));
                }
            }
        }
        let mut checked = Vec::new();
        let mut completes = true;
        for (index, arg) in arguments.iter().enumerate() {
            let hint = if index == 0 {
                list_hint
            } else if name == "jsonDecodeAt" {
                Some(intern_type(self.types, TypeInfo::List(String)))
            } else if name == "concatLists" {
                checked.first().copied()
            } else if name == "append" || (name == "set" && index == 2) {
                checked.first().copied().and_then(|ty| self.list_inner(ty))
            } else if name == "fold" && index == 1 {
                expected
            } else if (matches!(
                name,
                "map" | "filter" | "find" | "anyMatch" | "allMatch" | "countWhere" | "findIndex"
            ) && index == 1)
                || (name == "fold" && index == 2)
            {
                let item = checked.first().copied().and_then(|ty| self.list_inner(ty));
                let callback_return = if name == "map" {
                    expected.and_then(|ty| self.list_inner(ty)).or_else(|| {
                        // A named generic callback can infer its output from its
                        // established inputs. Error means no output constraint.
                        matches!(&arg.kind, ExprKind::Name(_) | ExprKind::Arrow { .. })
                            .then_some(Error)
                    })
                } else if name == "fold" {
                    checked.get(1).copied()
                } else {
                    Some(Bool)
                };
                match (item, callback_return) {
                    (Some(item), Some(return_type)) => {
                        let parameters = if name == "fold" {
                            vec![checked[1], item]
                        } else {
                            vec![item]
                        };
                        Some(intern_type(
                            self.types,
                            TypeInfo::Function {
                                parameters,
                                return_type,
                            },
                        ))
                    }
                    _ => None,
                }
            } else {
                None
            };
            let ty = match early {
                Some((checked, ty)) if checked == index => ty,
                _ => self.check_expr_expected(arg, hint),
            };
            completes &= ty.is_some();
            checked.push(ty.unwrap_or(Error));
        }
        // An argument that never completes has type Error here, so the checks
        // below still cover the others.
        let a = checked[0];
        let item = self.list_inner(a);
        let check = |this: &mut Self, index: usize, ty: ValueType| {
            this.require_same_type(
                ty,
                checked[index],
                &arguments[index].span,
                "Prelude argument has the wrong type",
            )
        };
        let result = match name {
            "range" => {
                check(self, 0, Int);
                check(self, 1, Int);
                Range
            }
            "length" => {
                if a != String && item.is_none() && !matches!(a, ValueType::Map(_)) && a != Error {
                    self.error(&arguments[0].span, "Length requires string, List, or Map");
                }
                Int
            }
            "append" | "set" => {
                let Some(item) = item else {
                    if a != Error {
                        self.error(&arguments[0].span, "Collection helper requires List");
                    }
                    return completes.then_some(Error);
                };
                if name == "append" {
                    check(self, 1, item);
                    a
                } else {
                    check(self, 1, Int);
                    check(self, 2, item);
                    intern_type(self.types, TypeInfo::Option(a))
                }
            }
            "sliceList" | "concatLists" => {
                if item.is_none() {
                    if a != Error {
                        self.error(&arguments[0].span, "Collection helper requires List");
                    }
                    return completes.then_some(Error);
                }
                if name == "concatLists" {
                    check(self, 1, a);
                } else {
                    check(self, 1, Int);
                    check(self, 2, Int);
                }
                a
            }
            "map" | "filter" | "find" | "fold" | "anyMatch" | "allMatch" | "countWhere"
            | "findIndex" => {
                let Some(item) = item else {
                    if a != Error {
                        self.error(&arguments[0].span, "Collection helper requires List");
                    }
                    return completes.then_some(Error);
                };
                let index = if name == "fold" { 2 } else { 1 };
                let ValueType::Function(id) = checked[index] else {
                    if checked[index] != Error {
                        self.error(&arguments[index].span, "Callback must be a function");
                    }
                    return completes.then_some(Error);
                };
                let TypeInfo::Function {
                    parameters,
                    return_type,
                } = self.types[id].clone()
                else {
                    unreachable!()
                };
                let required = if name == "fold" {
                    vec![checked[1], item]
                } else {
                    vec![item]
                };
                let fits = |(a, b): (&ValueType, &ValueType)| a == b || *b == Error;
                if parameters.len() != required.len() || !parameters.iter().zip(&required).all(fits)
                {
                    self.error(
                        &arguments[index].span,
                        "Callback parameters have the wrong types",
                    );
                }
                if !matches!(name, "map" | "fold") {
                    self.require_same_type(
                        Bool,
                        return_type,
                        &arguments[index].span,
                        "Predicate must return bool",
                    );
                }
                if name == "fold" {
                    self.require_same_type(
                        checked[1],
                        return_type,
                        &arguments[index].span,
                        "Fold callback must return accumulator type",
                    );
                    checked[1]
                } else if matches!(name, "anyMatch" | "allMatch") {
                    Bool
                } else if matches!(name, "countWhere" | "findIndex") {
                    Int
                } else if name == "filter" {
                    a
                } else if name == "find" {
                    intern_type(self.types, TypeInfo::Option(item))
                } else {
                    self.aggregate_allowed(return_type, &arguments[index].span);
                    intern_type(self.types, TypeInfo::List(return_type))
                }
            }
            "contains" | "startsWith" | "endsWith" => {
                check(self, 0, String);
                check(self, 1, String);
                Bool
            }
            "refine" => match expected.and_then(|ty| self.option_inner(ty)) {
                Some(ValueType::Record(id)) if self.records[id].bounds.is_some() => {
                    check(self, 0, self.records[id].fields["value"]);
                    expected.unwrap()
                }
                _ if !completes => Error,
                _ => {
                    self.error(
                        &call.span,
                        "refine requires an expected Option<T> where T is a refined type",
                    );
                    Error
                }
            },
            "jsonEncode" => {
                if !is_equatable(a, self.records, self.types) {
                    self.error(&arguments[0].span, "JSON requires a data value");
                }
                intern_type(self.types, TypeInfo::Option(String))
            }
            "jsonDecode" | "jsonDecodeAt" => {
                check(self, 0, String);
                if name == "jsonDecodeAt" {
                    let path = intern_type(self.types, TypeInfo::List(String));
                    check(self, 1, path);
                }
                // The JS backend erases generic parameters, even with Equatable.
                let parameters = self
                    .type_parameters
                    .iter()
                    .filter_map(|p| match p {
                        ValueType::Parameter(id) => Some(*id),
                        _ => None,
                    })
                    .collect();
                if let Some(ty) = self.known(expected).filter(|ty| {
                    self.option_inner(*ty).is_some()
                        && is_equatable(*ty, self.records, self.types)
                        && !contains_parameters(*ty, &parameters, self.records, self.types)
                }) {
                    ty
                } else if !completes {
                    Error
                } else {
                    self.error(
                        &call.span,
                        &format!("{name} requires an expected Option<T> with a concrete data type"),
                    );
                    Error
                }
            }
            "indexOf" | "lastIndexOf" => {
                check(self, 0, String);
                check(self, 1, String);
                Int
            }
            "isLeapYear" => {
                check(self, 0, Int);
                Bool
            }
            "daysInMonth" => {
                check(self, 0, Int);
                check(self, 1, Int);
                Int
            }
            "sortedInts" => {
                let ty = intern_type(self.types, TypeInfo::List(Int));
                check(self, 0, ty);
                ty
            }
            "reverseList" => {
                if item.is_none() && a != Error {
                    self.error(&arguments[0].span, "reverseList requires List");
                }
                a
            }
            "asciiLower" | "asciiUpper" | "reverseString" | "trim" => {
                check(self, 0, String);
                String
            }
            "split" => {
                check(self, 0, String);
                check(self, 1, String);
                intern_type(self.types, TypeInfo::List(String))
            }
            "join" => {
                let ty = intern_type(self.types, TypeInfo::List(String));
                check(self, 0, ty);
                check(self, 1, String);
                String
            }
            "replace" => {
                for i in 0..3 {
                    check(self, i, String);
                }
                String
            }
            "slice" => {
                check(self, 0, String);
                check(self, 1, Int);
                check(self, 2, Int);
                String
            }
            "abs" | "min" | "max" | "clamp" => {
                if !matches!(a, Int | Float | Error) {
                    self.error(&arguments[0].span, "Math requires int or float");
                }
                for i in 1..count {
                    check(self, i, a);
                }
                a
            }
            "floor" | "ceil" | "round" | "sqrt" | "sin" | "cos" | "tan" | "log" | "exp" | "pow" => {
                for i in 0..count {
                    check(self, i, Float);
                }
                Float
            }
            "toFloat" => {
                check(self, 0, Int);
                Float
            }
            "toInt" => {
                check(self, 0, Float);
                intern_type(self.types, TypeInfo::Option(Int))
            }
            "parseInt" => {
                check(self, 0, String);
                intern_type(self.types, TypeInfo::Option(Int))
            }
            "parseFloat" => {
                check(self, 0, String);
                intern_type(self.types, TypeInfo::Option(Float))
            }
            "toString" => {
                if !matches!(a, Int | Bool | String | Error) {
                    self.error(&arguments[0].span, "ToString accepts int, bool, or string");
                }
                String
            }
            _ => unreachable!(),
        };
        completes.then_some(result)
    }
    fn check_assignment_target(&mut self, target: &Expr) -> Option<ValueType> {
        let ExprKind::Name(name) = &target.kind else {
            return Some(ValueType::Error);
        };
        if let Some(ty) = self.lookup_local(&name.name) {
            if let Some(start) = self
                .scopes
                .iter()
                .rev()
                .find_map(|scope| scope.get(&name.name))
                .and_then(|b| b.start)
            {
                self.locals.insert(name.span.clone(), start);
            }
            if !self
                .scopes
                .iter()
                .rev()
                .find_map(|scope| scope.get(&name.name))
                .unwrap()
                .mutable
            {
                self.diagnostics.push(Diagnostic::error(
                    "UBI0022",
                    format!("Cannot assign to immutable binding: {}", name.name),
                    name.span.clone(),
                ));
            }
            return Some(ty);
        }
        if self
            .module_symbols
            .get(self.module_id)
            .is_some_and(|symbols| symbols.contains_key(&name.name))
        {
            self.diagnostics.push(Diagnostic::error(
                "UBI0022",
                format!("Cannot assign to immutable declaration: {}", name.name),
                name.span.clone(),
            ));
            return Some(ValueType::Error);
        }
        self.diagnostics.push(Diagnostic::error(
            "UBI0010",
            self.unknown_name(&name.name),
            name.span.clone(),
        ));
        None
    }

    fn unknown_name(&self, name: &str) -> String {
        // Names people bring from other languages. The editor and
        // `list_as_index` read the name up to the first ". ".
        if let Some(case) = crate::parser::full_case_name(name) {
            return format!("Unknown name: {name}. Write `{case}`");
        }
        if matches!(name, "print" | "println") {
            return format!(
                "Unknown name: {name}. Return the text from `main`, or use `consoleLog(console, text)?` in a native build"
            );
        }
        let locals = self.scopes.iter().rev().flat_map(BTreeMap::keys);
        let symbols = self.module_symbols.get(self.module_id);
        let known = locals
            .chain(symbols.into_iter().flat_map(BTreeMap::keys))
            .map(String::as_str)
            .chain(BUILTINS.iter().copied());
        format!("Unknown name: {name}{}", self.did_you_mean(name, known))
    }

    /// Ends a message with the closest known name, or adds nothing.
    fn did_you_mean<'n>(&self, name: &str, known: impl Iterator<Item = &'n str>) -> String {
        // A file with this many mistakes gains little from more comparisons.
        if self.diagnostics.len() >= 50 {
            return String::new();
        }
        closest_name(name, known)
            .map(|close| format!("{DID_YOU_MEAN}`{close}`?"))
            .unwrap_or_default()
    }

    fn lookup_local(&self, name: &str) -> Option<ValueType> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name).map(|binding| binding.ty))
    }

    fn binary_type(
        &mut self,
        operator: crate::lexer::Symbol,
        left_type: ValueType,
        right_type: ValueType,
        left: &Expr,
        right: &Expr,
    ) -> ValueType {
        use crate::lexer::Symbol;
        use ValueType::{Bool, Error, Float, Int, String};

        if left_type == Error || right_type == Error {
            return Error;
        }
        match operator {
            Symbol::AndAnd | Symbol::OrOr => {
                self.require_same_type(Bool, left_type, &left.span, "Boolean operator needs bool");
                if left.span != right.span {
                    self.require_same_type(
                        Bool,
                        right_type,
                        &right.span,
                        "Boolean operator needs bool",
                    );
                }
                if left_type == Bool && right_type == Bool {
                    Bool
                } else {
                    Error
                }
            }
            Symbol::EqualEqual | Symbol::BangEqual => {
                if !is_equatable(left_type, self.records, self.types)
                    || !is_equatable(right_type, self.records, self.types)
                {
                    self.error(&right.span, "Operands must have equatable types");
                    Error
                } else if left_type != right_type {
                    self.mismatch(
                        right,
                        left_type,
                        right_type,
                        "Equality operands must have the same type",
                    );
                    Error
                } else {
                    Bool
                }
            }
            Symbol::Less | Symbol::LessEqual | Symbol::Greater | Symbol::GreaterEqual => {
                if left_type != right_type {
                    self.mismatch(
                        right,
                        left_type,
                        right_type,
                        "Ordering operands must have the same numeric type",
                    );
                    Error
                } else if is_comparable(left_type, self.types) {
                    Bool
                } else {
                    self.mismatch(
                        right,
                        left_type,
                        right_type,
                        "Ordering requires numeric operands",
                    );
                    Error
                }
            }
            Symbol::Plus if left_type == String && right_type == String => String,
            Symbol::Plus | Symbol::Minus | Symbol::Star | Symbol::Slash | Symbol::Percent => {
                if left_type != right_type {
                    self.mismatch(
                        right,
                        left_type,
                        right_type,
                        "Arithmetic operands must have the same type",
                    );
                    return Error;
                }
                let valid = match operator {
                    Symbol::Percent => left_type == Int,
                    Symbol::Plus | Symbol::Minus | Symbol::Star | Symbol::Slash => {
                        matches!(left_type, Int | Float)
                    }
                    _ => false,
                };
                if valid {
                    left_type
                } else {
                    self.mismatch(right, left_type, right_type, "Invalid arithmetic operand");
                    Error
                }
            }
            _ => Error,
        }
    }

    fn require_same_type(
        &mut self,
        expected: ValueType,
        actual: ValueType,
        span: &Span,
        message: &str,
    ) {
        if expected != ValueType::Error && actual != ValueType::Error && expected != actual {
            self.diagnostics.push(Diagnostic::error(
                "UBI0020",
                format!(
                    "{message}: expected {}, found {}",
                    expected.name(),
                    actual.name()
                ),
                span.clone(),
            ));
        }
    }

    fn check_map_builtin(
        &mut self,
        call: &Expr,
        name: &str,
        arguments: &[Expr],
        expected: Option<ValueType>,
    ) -> Option<ValueType> {
        let count = match name {
            "mapEmpty" => 0,
            "mapSet" => 3,
            "mapGet" | "mapHas" | "mapRemove" => 2,
            _ => 1,
        };
        self.arity(call, arguments, count);
        if arguments.len() != count {
            for argument in arguments {
                self.check_expr(argument);
            }
            return Some(ValueType::Error);
        }
        if name == "mapEmpty" {
            if let Some(ty @ ValueType::Map(_)) = self.known(expected) {
                return Some(ty);
            }
            self.error(&call.span, "Empty map requires an expected Map type");
            return Some(ValueType::Error);
        }
        let key = intern_type(
            self.types,
            TypeInfo::Parameter {
                key: (String::new(), "$map".to_owned()),
                name: "K".to_owned(),
                bound: None,
            },
        );
        let value = intern_type(
            self.types,
            TypeInfo::Parameter {
                key: (String::new(), "$map".to_owned()),
                name: "V".to_owned(),
                bound: None,
            },
        );
        let parameters = [key, value];
        let map = intern_type(self.types, TypeInfo::Map { key, value });
        let result = match name {
            "mapGet" => intern_type(self.types, TypeInfo::Option(value)),
            "mapHas" => ValueType::Bool,
            "mapKeys" => intern_type(self.types, TypeInfo::List(key)),
            "mapValues" => intern_type(self.types, TypeInfo::List(value)),
            _ => map,
        };
        let (mut mapping, fits) = self.expected_mapping(result, expected);
        let templates = [map, key, value];
        let values: Vec<_> = arguments.iter().collect();
        let completes =
            self.generic_values(&values, &templates[..count], &parameters, &mut mapping);
        if !completes {
            return None;
        }
        if !fits {
            self.error(&call.span, "Map result has the wrong type");
        }
        if !self.resolved(&parameters, &mapping) {
            self.error(&call.span, "Cannot infer map key/value types");
            return Some(ValueType::Error);
        }
        let concrete_key = self.substitute(key, &mapping, &call.span);
        let concrete_value = self.substitute(value, &mapping, &call.span);
        if !matches!(
            concrete_key,
            ValueType::Int | ValueType::Bool | ValueType::String | ValueType::Error
        ) {
            self.error(&call.span, "Map keys must be int, bool, or string");
        }
        self.aggregate_allowed(concrete_value, &call.span);
        Some(self.substitute(result, &mapping, &call.span))
    }

    fn check_host_builtin(
        &mut self,
        call: &Expr,
        name: &str,
        arguments: &[Expr],
    ) -> Option<ValueType> {
        let count = if name == "httpRequest" {
            5
        } else if matches!(name, "storageSet" | "storageSetAsync") {
            3
        } else {
            2
        };
        let kind = if name == "consoleLog" {
            CapabilityKind::Console
        } else if matches!(name, "httpGet" | "httpRequest") {
            CapabilityKind::Http
        } else {
            CapabilityKind::Storage
        };
        if arguments.len() != count {
            self.diagnostics.push(Diagnostic::error(
                "UBI0040",
                "Host operation requires its capability and typed arguments",
                call.span.clone(),
            ));
            self.arity(call, arguments, count);
        }
        let mut completes = true;
        for (index, argument) in arguments.iter().enumerate() {
            let expected = if index == 0 {
                ValueType::Capability(kind)
            } else {
                ValueType::String
            };
            let ty = self.check_expr_expected(argument, Some(expected));
            completes &= ty.is_some();
            if index == 0 && ty.is_some_and(|ty| ty != expected && ty != ValueType::Error) {
                self.diagnostics.push(Diagnostic::error(
                    "UBI0040",
                    "Host operation requires the matching capability",
                    argument.span.clone(),
                ));
            } else if let Some(ty) = ty {
                self.require_same_type(
                    expected,
                    ty,
                    &argument.span,
                    "Host argument has the wrong type",
                );
            }
        }
        let ok = if matches!(name, "storageGet" | "storageGetAsync") {
            intern_type(self.types, TypeInfo::Option(ValueType::String))
        } else if name == "httpRequest" {
            intern_type(
                self.types,
                TypeInfo::Tuple(vec![ValueType::Int, ValueType::String, ValueType::String]),
            )
        } else if name == "httpGet" {
            ValueType::String
        } else {
            ValueType::Unit
        };
        let error = ValueType::Enum(
            enum_type(self.types, &(String::new(), "HostError".to_owned())).unwrap(),
        );
        let id = enum_type(self.types, &(String::new(), "Result".to_owned())).unwrap();
        let TypeInfo::Enum {
            arguments: parameters,
            ..
        } = &self.types[id]
        else {
            unreachable!()
        };
        let mapping = parameter_mapping(parameters, &[ok, error]);
        completes.then(|| self.substitute(ValueType::Enum(id), &mapping, &call.span))
    }

    fn mismatch(&mut self, expression: &Expr, left: ValueType, right: ValueType, message: &str) {
        self.diagnostics.push(Diagnostic::error(
            "UBI0020",
            format!("{message}: {} and {}", left.name(), right.name()),
            expression.span.clone(),
        ));
    }

    fn record_return(&mut self, ty: ValueType, span: Span) {
        if ty == ValueType::Error || self.skipped {
            return;
        }
        if let Some(expected) = self.expected_return {
            self.require_same_type(expected, ty, &span, "Function return has the wrong type");
            return;
        }
        match self.inferred_return {
            None => self.inferred_return = Some(ty),
            Some(inferred) if inferred != ty => self.diagnostics.push(Diagnostic::error(
                "UBI0020",
                format!(
                    "Function returns both {} and {}",
                    inferred.name(),
                    ty.name()
                ),
                span,
            )),
            _ => {}
        }
    }

    fn check_integer(
        &mut self,
        raw: &str,
        literal_span: &Span,
        negative: bool,
        error_span: &Span,
    ) -> ValueType {
        let Ok(value) = raw.parse::<u64>() else {
            self.diagnostics.push(Diagnostic::error(
                "UBI0004",
                "Integer literal is outside the signed 32-bit range",
                error_span.clone(),
            ));
            return ValueType::Error;
        };
        let max = if negative {
            2_147_483_648
        } else {
            2_147_483_647
        };
        if value > max {
            self.diagnostics.push(Diagnostic::error(
                "UBI0004",
                "Integer literal is outside the signed 32-bit range",
                if negative {
                    error_span.clone()
                } else {
                    literal_span.clone()
                },
            ));
            ValueType::Error
        } else {
            ValueType::Int
        }
    }

    fn check_float(&mut self, raw: &str, error_span: &Span) -> ValueType {
        match raw.parse::<f64>() {
            Ok(value) if value.is_finite() => ValueType::Float,
            _ => {
                self.diagnostics.push(Diagnostic::error(
                    "UBI0004",
                    "Float literal is outside the representable range",
                    error_span.clone(),
                ));
                ValueType::Error
            }
        }
    }
}

pub(crate) fn enum_type(types: &[TypeInfo], target: &FunctionKey) -> Option<usize> {
    types
        .iter()
        .position(|info| matches!(info, TypeInfo::Enum { key, .. } if key == target))
}

fn collect_pattern_names(pattern: &Pattern, names: &mut HashSet<String>) {
    match &pattern.kind {
        PatternKind::Binding(name) => {
            names.insert(name.name.clone());
        }
        PatternKind::Some(inner) => collect_pattern_names(inner, names),
        PatternKind::Tuple(payloads) | PatternKind::Variant { payloads, .. } => {
            for payload in payloads {
                collect_pattern_names(payload, names);
            }
        }
        _ => {}
    }
}

const DID_YOU_MEAN: &str = ". Did you mean ";

/// How many missing cases an error names before it says "and more".
const MAX_MISSING_CASES: usize = 10;

/// The known name that is most likely meant, if one is close enough.
fn closest_name<'n>(name: &str, known: impl Iterator<Item = &'n str>) -> Option<&'n str> {
    let length = name.len();
    if !(3..=64).contains(&length) {
        return None;
    }
    known
        // Compiler-made names contain `$`.
        .filter(|other| other.len() > 1 && !other.contains('$'))
        .filter_map(|other| {
            let allowed = length.max(other.len()) / 3;
            if length.abs_diff(other.len()) > allowed {
                return None;
            }
            let distance = if name.eq_ignore_ascii_case(other) {
                0
            } else {
                edit_distance(name.as_bytes(), other.as_bytes())
            };
            (distance <= allowed).then_some((distance, other))
        })
        .min_by_key(|(distance, _)| *distance)
        .map(|(_, other)| other)
}

/// Counts added, removed, changed and swapped neighboring letters.
fn edit_distance(from: &[u8], to: &[u8]) -> usize {
    let mut before = vec![0; to.len() + 1];
    let mut previous: Vec<usize> = (0..=to.len()).collect();
    for (i, a) in from.iter().enumerate() {
        let mut row = vec![i + 1];
        for (j, b) in to.iter().enumerate() {
            let mut cost = (previous[j] + usize::from(a != b))
                .min(previous[j + 1] + 1)
                .min(row[j] + 1);
            if i > 0 && j > 0 && *a == to[j - 1] && from[i - 1] == *b {
                cost = cost.min(before[j - 1] + 1);
            }
            row.push(cost);
        }
        before = std::mem::replace(&mut previous, row);
    }
    previous[to.len()]
}

/// The cases no pattern covers, or none if the patterns are exhaustive.
/// Each is the list of constructors chosen on the way, in reading order.
/// Everything after the last one can be `_`.
fn missing_cases(
    ty: ValueType,
    patterns: &[&Pattern],
    types: &[TypeInfo],
) -> Result<Vec<Vec<String>>, ()> {
    // Specialize whole rows: checking payload columns separately loses correlations.
    // An explicit stack also bounds compiler stack usage for wide enum payloads.
    let rows = patterns
        .iter()
        .map(|pattern| vec![Some(*pattern)])
        .collect::<Vec<_>>();
    let mut pending = vec![(vec![ty], rows, Vec::new())];
    let mut missing = Vec::new();
    let mut budget = 100_000usize;
    while let Some((columns, rows, choices)) = pending.pop() {
        let work = 1 + rows.iter().map(|row| 1 + row.len()).sum::<usize>();
        let Some(left) = budget.checked_sub(work) else {
            return if missing.is_empty() {
                Err(())
            } else {
                Ok(missing)
            };
        };
        budget = left;
        if rows.is_empty() {
            missing.push(choices);
            if missing.len() > MAX_MISSING_CASES {
                break;
            }
            continue;
        }
        if columns.is_empty()
            || rows
                .iter()
                .any(|row| row.iter().all(|pattern| catch_all(*pattern)))
        {
            continue;
        }
        let constructors = match columns[0] {
            ValueType::Unit => vec![("tuple", vec![])],
            ValueType::Tuple(id) => {
                let TypeInfo::Tuple(elements) = &types[id] else {
                    unreachable!()
                };
                vec![("tuple", elements.clone())]
            }
            ValueType::Bool => vec![("true", vec![]), ("false", vec![])],
            ValueType::Option(id) => {
                let TypeInfo::Option(inner) = types[id] else {
                    unreachable!()
                };
                vec![("Some", vec![inner]), ("None", vec![])]
            }
            ValueType::Enum(id) => {
                let TypeInfo::Enum { variants, .. } = &types[id] else {
                    unreachable!()
                };
                variants
                    .iter()
                    .map(|(tag, payloads)| (tag.as_str(), payloads.clone()))
                    .collect()
            }
            _ => vec![],
        };
        if constructors.is_empty() {
            let defaults = rows
                .into_iter()
                .filter(|row| catch_all(row[0]))
                .map(|row| row.into_iter().skip(1).collect())
                .collect();
            let mut choices = choices;
            choices.push("_".to_owned());
            pending.push((columns.into_iter().skip(1).collect(), defaults, choices));
        } else {
            // The last one pushed is checked first.
            for (tag, payload_types) in constructors.into_iter().rev() {
                let mut specialized = Vec::new();
                for row in &rows {
                    let Some(left) = budget.checked_sub(1 + row.len() + payload_types.len()) else {
                        return if missing.is_empty() {
                            Err(())
                        } else {
                            Ok(missing)
                        };
                    };
                    budget = left;
                    let mut payloads = if catch_all(row[0]) {
                        vec![None; payload_types.len()]
                    } else {
                        match &row[0].unwrap().kind {
                            PatternKind::Tuple(elements) if tag == "tuple" => {
                                elements.iter().map(Some).collect()
                            }
                            PatternKind::Bool(value)
                                if tag == if *value { "true" } else { "false" } =>
                            {
                                vec![]
                            }
                            PatternKind::None if tag == "None" => vec![],
                            PatternKind::Some(inner) if tag == "Some" => vec![Some(inner.as_ref())],
                            PatternKind::Variant { name, payloads, .. }
                                if name.name == tag && payloads.len() == payload_types.len() =>
                            {
                                payloads.iter().map(Some).collect()
                            }
                            _ => continue,
                        }
                    };
                    payloads.extend_from_slice(&row[1..]);
                    specialized.push(payloads);
                }
                let mut next_types = payload_types;
                next_types.extend_from_slice(&columns[1..]);
                let mut next_choices = choices.clone();
                next_choices.push(tag.to_owned());
                pending.push((next_types, specialized, next_choices));
            }
        }
    }
    Ok(missing)
}

fn catch_all(pattern: Option<&Pattern>) -> bool {
    pattern.is_none_or(|pattern| {
        matches!(
            pattern.kind,
            PatternKind::Wildcard | PatternKind::Binding(_)
        )
    })
}
pub(crate) fn validate_instantiated_aggregates(
    records: &[RecordInfo],
    types: &[TypeInfo],
    record_keys: &BTreeMap<FunctionKey, usize>,
    diagnostics: &mut Vec<Diagnostic>,
    span: &Span,
) {
    let check = |(parameter, actual): (&ValueType, &ValueType)| {
        let ValueType::Parameter(id) = parameter else {
            return None;
        };
        violated_bound(*id, *actual, records, types)
    };
    let invalid_record = records.iter().find_map(|record| {
        let template = &records[*record_keys.get(&record.key)?];
        template
            .arguments
            .iter()
            .zip(&record.arguments)
            .find_map(check)
    });
    let invalid_enum = types.iter().enumerate().find_map(|(id, info)| {
        let TypeInfo::Enum { key, arguments, .. } = info else {
            return None;
        };
        let template_id = enum_type(types, key)?;
        if id == template_id {
            return None;
        }
        let TypeInfo::Enum {
            arguments: parameters,
            ..
        } = &types[template_id]
        else {
            unreachable!()
        };
        parameters.iter().zip(arguments).find_map(check)
    });
    if let Some(bound) = invalid_record.or(invalid_enum) {
        diagnostics.push(substitution_diagnostic(
            SubstitutionError::Constraint(bound),
            span,
        ));
    }

    let mut pending = Vec::new();
    for record in records {
        pending.extend(record.fields.values().copied());
    }
    for info in types {
        match info {
            TypeInfo::Tuple(elements) => pending.extend(elements.iter().copied()),
            TypeInfo::List(inner) | TypeInfo::Option(inner) => pending.push(*inner),
            TypeInfo::Enum { variants, .. } => {
                pending.extend(variants.values().flatten().copied());
            }
            TypeInfo::Map { key, value } => {
                pending.extend([*key, *value]);
            }
            _ => {}
        }
    }
    let mut visited = BTreeSet::new();
    let mut forbidden_function = false;
    let mut forbidden_capability = false;
    while let Some(ty) = pending.pop() {
        if !visited.insert(ty) {
            continue;
        }
        match ty {
            ValueType::Range => forbidden_function = true,
            ValueType::Tuple(id) => {
                if let TypeInfo::Tuple(elements) = &types[id] {
                    pending.extend(elements.iter().copied());
                }
            }
            ValueType::Function(id) => {
                if let TypeInfo::Function {
                    parameters,
                    return_type,
                } = &types[id]
                {
                    pending.extend(parameters.iter().copied());
                    pending.push(*return_type);
                }
            }
            ValueType::Capability(_) => forbidden_capability = true,
            ValueType::Record(id) => {
                pending.extend(records[id].fields.values().copied());
            }
            ValueType::Enum(id) => {
                if let TypeInfo::Enum { variants, .. } = &types[id] {
                    pending.extend(variants.values().flatten().copied());
                }
            }
            ValueType::List(id) | ValueType::Option(id) => {
                if let TypeInfo::List(inner) | TypeInfo::Option(inner) = types[id] {
                    pending.push(inner);
                }
            }
            ValueType::Map(id) => {
                if let TypeInfo::Map { key, value } = types[id] {
                    pending.extend([key, value]);
                }
            }
            _ => {}
        }
    }
    if forbidden_function {
        diagnostics.push(Diagnostic::error(
            "UBI0020",
            "Range values cannot be stored in instantiated aggregates",
            span.clone(),
        ));
    }
    if forbidden_capability {
        diagnostics.push(Diagnostic::error(
            "UBI0040",
            "Capabilities cannot be stored in instantiated aggregates",
            span.clone(),
        ));
    }
}
