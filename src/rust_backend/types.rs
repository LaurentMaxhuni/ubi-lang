use super::*;
use crate::analyzer::{contains_function, Constraint, TypeInfo as T, ValueType as V};
use crate::parser::{Pattern, PatternKind as P};
use std::collections::{BTreeMap, BTreeSet};

/// Rust implements equality and formatting for tuples of at most 12 items.
/// Longer ones use a generated struct. Its name goes before the parentheses.
pub(super) fn tuple_name(length: usize) -> String {
    if length > 12 {
        format!("Tuple{length}")
    } else {
        String::new()
    }
}

/// Type parameters that no field stores, by the declaration that names them.
/// Rust rejects them, and also those that only reach the declaration itself.
pub(super) fn phantom_parameters(program: &Program) -> BTreeMap<&FunctionKey, Vec<V>> {
    let mut declarations: BTreeMap<&FunctionKey, (&[V], Vec<V>)> = BTreeMap::new();
    for record in &program.records {
        declarations
            .entry(&record.key)
            .or_insert_with(|| (&record.arguments, record.fields.values().copied().collect()));
    }
    for ty in &program.types {
        if let T::Enum {
            key,
            arguments,
            variants,
            ..
        } = ty
        {
            declarations
                .entry(key)
                .or_insert_with(|| (arguments, variants.values().flatten().copied().collect()));
        }
    }
    let mut stored: BTreeSet<V> = BTreeSet::new();
    loop {
        let before = stored.len();
        for (_, fields) in declarations.values() {
            let mut pending = fields.clone();
            while let Some(ty) = pending.pop() {
                let (key, arguments) = match ty {
                    V::Parameter(_) => {
                        stored.insert(ty);
                        continue;
                    }
                    V::Record(id) => (&program.records[id].key, &program.records[id].arguments),
                    V::List(id)
                    | V::Map(id)
                    | V::Option(id)
                    | V::Tuple(id)
                    | V::Function(id)
                    | V::Enum(id) => match &program.types[id] {
                        T::Enum { key, arguments, .. } => (key, arguments),
                        T::List(t) | T::Option(t) => {
                            pending.push(*t);
                            continue;
                        }
                        T::Map { key, value } => {
                            pending.extend([*key, *value]);
                            continue;
                        }
                        T::Tuple(ts) => {
                            pending.extend(ts);
                            continue;
                        }
                        T::Function {
                            parameters,
                            return_type,
                        } => {
                            pending.extend(parameters);
                            pending.push(*return_type);
                            continue;
                        }
                        T::Parameter { .. } => continue,
                    },
                    _ => continue,
                };
                // Only follow arguments that the named type stores itself.
                let names = declarations[key].0;
                pending.extend(
                    arguments
                        .iter()
                        .zip(names)
                        .filter(|(_, name)| key.0.is_empty() || stored.contains(name))
                        .map(|(argument, _)| *argument),
                );
            }
        }
        if stored.len() == before {
            break;
        }
    }
    declarations
        .into_iter()
        .filter(|(key, _)| !key.0.is_empty())
        .filter_map(|(key, (names, _))| {
            let unused: Vec<_> = names
                .iter()
                .filter(|name| matches!(name, V::Parameter(_)) && !stored.contains(name))
                .copied()
                .collect();
            (!unused.is_empty()).then_some((key, unused))
        })
        .collect()
}

// Decide layout once per declaration, before substituting generic arguments.
// Lists, maps and functions already store their contents indirectly.
pub(super) fn recursive_payloads(program: &Program) -> BTreeSet<(&FunctionKey, &str, usize)> {
    let mut boxed = BTreeSet::new();
    let mut declarations = BTreeSet::new();
    for ty in &program.types {
        let T::Enum { key, variants, .. } = ty else {
            continue;
        };
        if key.0.is_empty() || !declarations.insert(key) {
            continue;
        }
        for (tag, fields) in variants {
            for (index, field) in fields.iter().enumerate() {
                let mut pending = vec![*field];
                let mut seen = BTreeSet::new();
                while let Some(t) = pending.pop() {
                    if !seen.insert(t) {
                        continue;
                    }
                    match t {
                        V::Record(i) => pending.extend(program.records[i].fields.values().copied()),
                        V::Enum(i) | V::Tuple(i) | V::Option(i) => match &program.types[i] {
                            T::Enum { key: other, .. } if other == key => {
                                boxed.insert((key, tag.as_str(), index));
                                break;
                            }
                            T::Enum { variants, .. } => {
                                pending.extend(variants.values().flatten().copied())
                            }
                            T::Tuple(ts) => pending.extend(ts),
                            T::Option(t) => pending.push(*t),
                            _ => unreachable!(),
                        },
                        _ => {}
                    }
                }
            }
        }
    }
    boxed
}

impl Emitter<'_> {
    pub(super) fn generics(&self, key: &FunctionKey) -> String {
        self.generic_bounds(key, false)
    }

    fn generic_bounds(&self, key: &FunctionKey, encoder: bool) -> String {
        let bounds = self
            .program
            .types
            .iter()
            .enumerate()
            .filter_map(|(i, t)| match t {
                T::Parameter { key: k, bound, .. } if k == key => Some(format!(
                    "T{i}: Aggregate + Clone + 'static{}{}",
                    match bound {
                        Some(Constraint::Comparable) => " + PartialOrd",
                        Some(Constraint::Equatable) => " + PartialEq",
                        None => "",
                    },
                    if encoder || (bound.is_some() && self.writes_json.get()) {
                        " + JsonWrite"
                    } else {
                        ""
                    }
                )),
                _ => None,
            })
            .collect::<Vec<_>>();
        if bounds.is_empty() {
            String::new()
        } else {
            format!("<{}>", bounds.join(","))
        }
    }

    fn phantom_type(&self, key: &FunctionKey) -> Option<String> {
        let names = self.phantoms.get(key)?;
        Some(format!(
            "std::marker::PhantomData<({},)>",
            self.types(names)
        ))
    }

    /// The extra field a record literal needs when it has unused type parameters.
    pub(super) fn phantom_value(&self, ty: V) -> &'static str {
        match ty {
            V::Record(id) if self.phantoms.contains_key(&self.program.records[id].key) => {
                "phantom:std::marker::PhantomData,"
            }
            _ => "",
        }
    }

    fn nominal(&self, key: &FunctionKey) -> String {
        if key.0.is_empty() {
            return key.1.clone();
        }
        let module = self
            .program
            .modules
            .keys()
            .position(|k| k == &key.0)
            .unwrap();
        format!("U{module}_{}", key.1)
    }

    fn applied(&self, key: &FunctionKey, args: &[V]) -> String {
        let name = self.nominal(key);
        if args.is_empty() {
            name
        } else {
            format!("{name}<{}>", self.types(args))
        }
    }

    fn types(&self, types: &[V]) -> String {
        types
            .iter()
            .map(|t| self.ty(*t))
            .collect::<Vec<_>>()
            .join(",")
    }

    pub(super) fn ty(&self, ty: V) -> String {
        match ty {
            V::Int => "i32".into(),
            V::Float => "f64".into(),
            V::Bool => "bool".into(),
            V::String => "String".into(),
            V::Unit => "()".into(),
            V::Parameter(id) => format!("T{id}"),
            V::Capability(CapabilityKind::Console) => "Console".into(),
            V::Capability(CapabilityKind::Storage) if self.native => {
                "std::rc::Rc<file_grants::Files>".into()
            }
            V::Capability(_) => "Host".into(),
            V::Range => "std::ops::Range<i32>".into(),
            V::Record(id) => {
                let r = &self.program.records[id];
                self.applied(&r.key, &r.arguments)
            }
            V::List(id)
            | V::Map(id)
            | V::Option(id)
            | V::Tuple(id)
            | V::Function(id)
            | V::Enum(id) => match &self.program.types[id] {
                T::List(t) => format!("Vec<{}>", self.ty(*t)),
                T::Option(t) => format!("Option<{}>", self.ty(*t)),
                T::Map { key, value } => format!("UbiMap<{},{}>", self.ty(*key), self.ty(*value)),
                T::Tuple(ts) if ts.len() > 12 => {
                    format!("{}<{}>", tuple_name(ts.len()), self.types(ts))
                }
                T::Tuple(ts) => format!("({},)", self.types(ts)),
                T::Enum { key, arguments, .. } => self.applied(key, arguments),
                T::Function {
                    parameters,
                    return_type,
                } => {
                    let mut args = parameters.iter().map(|t| self.ty(*t)).collect::<Vec<_>>();
                    args.push("u32".into());
                    format!(
                        "std::rc::Rc<dyn Fn({})->Result<{},Fault>>",
                        args.join(","),
                        self.ty(*return_type)
                    )
                }
                T::Parameter { .. } => unreachable!(),
            },
            V::Never | V::Error => "_".into(),
        }
    }

    /// Whether no value of this type can pass the 32-level limit, even with `extra`
    /// levels around it. Recursive and generic types have no fixed depth.
    pub(super) fn fits_inside(&self, ty: V, extra: usize) -> bool {
        self.levels(ty).is_some_and(|levels| levels + extra <= 32)
    }

    fn levels(&self, ty: V) -> Option<usize> {
        if let Some(known) = self.levels.borrow().get(&ty) {
            return *known;
        }
        // A recursive type finds this entry and has no fixed depth.
        self.levels.borrow_mut().insert(ty, None);
        let around = |inner: Vec<V>| {
            inner
                .into_iter()
                .try_fold(1, |most: usize, t| Some(most.max(1 + self.levels(t)?)))
        };
        let levels = match ty {
            V::Record(id) => around(self.program.records[id].fields.values().copied().collect()),
            V::List(id)
            | V::Map(id)
            | V::Option(id)
            | V::Tuple(id)
            | V::Function(id)
            | V::Enum(id) => match &self.program.types[id] {
                T::List(t) | T::Option(t) => around(vec![*t]),
                T::Map { key, value } => around(vec![*key, *value]),
                T::Tuple(ts) => around(ts.clone()),
                T::Enum { variants, .. } => around(variants.values().flatten().copied().collect()),
                T::Function { .. } => Some(0),
                T::Parameter { .. } => None,
            },
            V::Parameter(_) | V::Never | V::Error => None,
            _ => Some(0),
        };
        self.levels.borrow_mut().insert(ty, levels);
        levels
    }

    pub(super) fn declarations(&self, out: &mut String) {
        let mut seen = std::collections::BTreeSet::new();
        let serde = "#[derive(serde::Serialize, serde::Deserialize)]";
        if self.desktop {
            // Same format as the list of entries.
            out.push_str(
                "impl<K:serde::Serialize,V:serde::Serialize> serde::Serialize for UbiMap<K,V> {
                    fn serialize<S:serde::Serializer>(&self,s:S)->Result<S::Ok,S::Error> { self.entries().serialize(s) }
                }
                impl<'de,K:serde::Deserialize<'de>,V:serde::Deserialize<'de>> serde::Deserialize<'de> for UbiMap<K,V> {
                    fn deserialize<D:serde::Deserializer<'de>>(d:D)->Result<Self,D::Error> { Vec::deserialize(d).map(Self::from) }
                }\n",
            );
        }
        let mut arities = std::collections::BTreeSet::new();
        if self.writes_json.get() {
            // Map entries use the JSON representation of a pair.
            out.push_str("tuple_json!((A0,A1); A0:0,A1:1);\n");
        }
        for t in &self.program.types {
            if let T::Tuple(ts) = t {
                if arities.insert(ts.len()) {
                    let params = (0..ts.len())
                        .map(|i| format!("A{i}:{i}"))
                        .collect::<Vec<_>>();
                    let names = (0..ts.len()).map(|i| format!("A{i},")).collect::<String>();
                    let target = if ts.len() > 12 {
                        if self.desktop {
                            writeln!(out, "{serde}").unwrap();
                        }
                        let fields = names.replace('A', "pub A");
                        let name = tuple_name(ts.len());
                        writeln!(
                            out,
                            "#[derive(Clone,Debug,PartialEq)] pub struct {name}<{names}>({fields});"
                        )
                        .unwrap();
                        format!("{name}<{names}>")
                    } else {
                        format!("({names})")
                    };
                    writeln!(out, "tuple_depth!({target}; {});", params.join(",")).unwrap();
                    if self.writes_json.get() && ts.len() != 2 {
                        writeln!(out, "tuple_json!({target}; {});", params.join(",")).unwrap();
                    }
                }
            }
        }
        let derives = |ty| {
            if contains_function(ty, &self.program.records, &self.program.types) {
                "#[derive(Clone)]"
            } else {
                "#[derive(Clone,Debug,PartialEq)]"
            }
        };
        for (id, r) in self.program.records.iter().enumerate() {
            if !seen.insert(&r.key) {
                continue;
            }
            if self.desktop {
                writeln!(out, "{serde}").unwrap();
            }
            writeln!(
                out,
                "{} pub struct {}{} {{",
                derives(V::Record(id)),
                self.nominal(&r.key),
                self.generics(&r.key)
            )
            .unwrap();
            for (name, t) in &r.fields {
                if self.desktop {
                    writeln!(out, "#[serde(rename={name:?})]").unwrap();
                    if r.bounds.is_some() {
                        writeln!(out, "#[serde(deserialize_with=\"read_refined_{id}\")]").unwrap();
                    }
                }
                let visibility = if r.bounds.is_some() { "" } else { "pub " };
                writeln!(out, "{visibility}v_{name}: {},", self.ty(*t)).unwrap();
            }
            if let Some(marker) = self.phantom_type(&r.key) {
                if self.desktop {
                    out.push_str("#[serde(skip)]");
                }
                writeln!(out, "pub phantom: {marker},").unwrap();
            }
            out.push_str("}\n");
            if let Some(bounds) = r.bounds {
                let ty = self.ty(V::Record(id));
                let base = r.fields["value"];
                let inner = self.ty(base);
                let measure = if base == V::String {
                    "i32::try_from(value.chars().count()).ok()?"
                } else {
                    "value"
                };
                writeln!(
                    out,
                    "impl {ty} {{
                    pub fn try_new(value: {inner}) -> Option<Self> {{
                        let n = {measure};
                        ({}..={}).contains(&n).then_some(Self {{ v_value: value }})
                    }}
                    pub fn value(&self) -> &{inner} {{ &self.v_value }}
                }}",
                    bounds.min, bounds.max
                )
                .unwrap();
                if self.desktop {
                    writeln!(out, "fn read_refined_{id}<'de,D:serde::Deserializer<'de>>(d:D)->Result<{inner},D::Error> {{
                        {ty}::try_new(serde::Deserialize::deserialize(d)?).map(|v|v.v_value)
                            .ok_or_else(||serde::de::Error::custom(\"Refinement out of bounds\"))
                    }}").unwrap();
                }
            }
            write!(
                out,
                "impl{} Aggregate for {} {{ fn fits(&self,n:u8)->bool {{ n>0",
                self.generics(&r.key),
                self.ty(V::Record(id))
            )
            .unwrap();
            for name in r.fields.keys() {
                write!(out, " && self.v_{name}.fits(n-1)").unwrap();
            }
            out.push_str(" } }\n");
            if self.writes_json.get()
                && !contains_function(V::Record(id), &self.program.records, &self.program.types)
            {
                writeln!(out,"impl{} JsonWrite for {} {{ fn write_json(&self,w:&mut Writer)->Option<()> {{ w.add(1)?;w.s.push('{{');",self.generic_bounds(&r.key,true),self.ty(V::Record(id))).unwrap();
                for (i, name) in r.fields.keys().enumerate() {
                    if i > 0 {
                        out.push_str("w.s.push(',');");
                    }
                    writeln!(
                        out,
                        "w.text({name:?})?;w.s.push(':');self.v_{name}.write_json(w)?;"
                    )
                    .unwrap();
                }
                out.push_str("w.s.push('}');Some(()) } }\n");
            }
        }
        for (id, t) in self.program.types.iter().enumerate() {
            let T::Enum {
                key,
                variants,
                arguments,
                ..
            } = t
            else {
                continue;
            };
            if key.0.is_empty() || !seen.insert(key) {
                continue;
            }
            if self.desktop {
                writeln!(out, "{serde} #[serde(tag=\"tag\",content=\"values\")]").unwrap();
                // The single-payload adapter prevents serde inferring these bounds.
                if !arguments.is_empty() {
                    let bounds = |bound: &str| {
                        arguments
                            .iter()
                            .map(|ty| format!("{}: {bound}", self.ty(*ty)))
                            .collect::<Vec<_>>()
                            .join(", ")
                    };
                    writeln!(
                        out,
                        "#[serde(bound(serialize={:?},deserialize={:?}))]",
                        bounds("serde::Serialize"),
                        bounds("serde::Deserialize<'de>")
                    )
                    .unwrap();
                }
            }
            writeln!(
                out,
                "{} pub enum {}{} {{",
                derives(V::Enum(id)),
                self.nominal(key),
                self.generics(key)
            )
            .unwrap();
            for (tag, ts) in variants {
                if self.desktop {
                    writeln!(out, "#[serde(rename={tag:?})]").unwrap();
                }
                let single = if self.desktop && ts.len() == 1 {
                    "#[serde(with=\"crate::single\")]"
                } else {
                    ""
                };
                let fields = ts
                    .iter()
                    .enumerate()
                    .map(|(i, t)| {
                        let field = self.ty(*t);
                        if self.boxed.contains(&(key, tag.as_str(), i)) {
                            format!("Box<{field}>")
                        } else {
                            field
                        }
                    })
                    .collect::<Vec<_>>();
                writeln!(out, "V_{tag}({single}{}),", fields.join(",")).unwrap();
            }
            // No value of this variant can exist.
            let phantom = self.phantom_type(key);
            if let Some(marker) = &phantom {
                if self.desktop {
                    out.push_str("#[serde(skip)]");
                }
                writeln!(out, "Phantom({marker},std::convert::Infallible),").unwrap();
            }
            let phantom_arm = if phantom.is_some() {
                "Self::Phantom(_,never)=>match *never {},"
            } else {
                ""
            };
            out.push_str("}\n");
            writeln!(
                out,
                "impl{} Aggregate for {} {{ fn fits(&self,n:u8)->bool {{ n>0 && match self {{",
                self.generics(key),
                self.ty(V::Enum(id))
            )
            .unwrap();
            for (tag, ts) in variants {
                let fields = (0..ts.len()).map(|i| format!("a{i}")).collect::<Vec<_>>();
                write!(out, "Self::V_{tag}({})=>true", fields.join(",")).unwrap();
                for field in fields {
                    write!(out, " && {field}.fits(n-1)").unwrap();
                }
                out.push_str(",\n");
            }
            out.push_str(phantom_arm);
            out.push_str("} } }\n");
            if self.writes_json.get()
                && !contains_function(V::Enum(id), &self.program.records, &self.program.types)
            {
                writeln!(out,"impl{} JsonWrite for {} {{ fn write_json(&self,w:&mut Writer)->Option<()> {{ match self {{",self.generic_bounds(key,true),self.ty(V::Enum(id))).unwrap();
                for (tag, ts) in variants {
                    let fields = (0..ts.len()).map(|i| format!("a{i}")).collect::<Vec<_>>();
                    writeln!(
                        out,
                        "Self::V_{tag}({})=>{{w.variant({tag:?})?;",
                        fields.join(",")
                    )
                    .unwrap();
                    for (i, field) in fields.iter().enumerate() {
                        if i > 0 {
                            out.push_str("w.s.push(',');");
                        }
                        writeln!(out, "{field}.write_json(w)?;").unwrap();
                    }
                    out.push_str("},");
                }
                out.push_str(phantom_arm);
                out.push_str("} w.s.push_str(\"]}\");Some(()) } }\n");
            }
        }
    }

    pub(super) fn payload(&self, ty: V, tag: &str, index: usize, value: String) -> String {
        let V::Enum(id) = ty else { unreachable!() };
        let T::Enum { key, .. } = &self.program.types[id] else {
            unreachable!()
        };
        if self.boxed.contains(&(key, tag, index)) {
            format!("Box::new({value})")
        } else {
            value
        }
    }

    pub(super) fn variant(&self, ty: V, tag: &str) -> String {
        let V::Enum(id) = ty else { unreachable!() };
        let T::Enum { key, .. } = &self.program.types[id] else {
            unreachable!()
        };
        let prefix = if key.0.is_empty() { "" } else { "V_" };
        format!("{}::{prefix}{tag}", self.nominal(key))
    }

    pub(super) fn pattern(
        &self,
        p: &Pattern,
        ty: V,
        guards: &mut Vec<String>,
        nested: &mut Vec<String>,
    ) -> Result<String, Diagnostic> {
        Ok(match (&p.kind, ty) {
            (P::Wildcard, _) => "_".into(),
            (P::Binding(name), _) => local_name(&name.name),
            (P::Bool(b), _) => b.to_string(),
            (P::Integer(n), _) => n.clone(),
            (P::String(s), _) => {
                let v = format!("lit{}", guards.len());
                guards.push(format!("{v} == {s:?}"));
                v
            }
            (P::None, _) => "None".into(),
            (P::Some(p), V::Option(id)) => {
                let T::Option(t) = self.program.types[id] else {
                    unreachable!()
                };
                format!("Some({})", self.pattern(p, t, guards, nested)?)
            }
            (P::Tuple(ps), V::Tuple(id)) => {
                let T::Tuple(ts) = &self.program.types[id] else {
                    unreachable!()
                };
                let parts = ps
                    .iter()
                    .zip(ts)
                    .map(|(p, t)| self.pattern(p, *t, guards, nested))
                    .collect::<Result<Vec<_>, _>>()?;
                format!("{}({},)", tuple_name(ts.len()), parts.join(","))
            }
            (P::Variant { name, payloads, .. }, V::Enum(id)) => {
                let T::Enum { key, variants, .. } = &self.program.types[id] else {
                    unreachable!()
                };
                let mut parts = Vec::new();
                for (i, (p, t)) in payloads.iter().zip(&variants[&name.name]).enumerate() {
                    if self.boxed.contains(&(key, name.name.as_str(), i)) {
                        let index = nested.len();
                        nested.push(String::new());
                        nested[index] = self.pattern(p, *t, guards, nested)?;
                        parts.push(format!("boxed{index}"));
                    } else {
                        parts.push(self.pattern(p, *t, guards, nested)?);
                    }
                }
                format!("{}({})", self.variant(ty, &name.name), parts.join(","))
            }
            _ => return Err(unsupported(&p.span, "this pattern")),
        })
    }
}
