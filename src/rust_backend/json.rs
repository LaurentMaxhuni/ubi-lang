use super::*;
use TypeInfo as T;
use ValueType as V;

impl Emitter<'_> {
    // Assign one helper per concrete Ubi type. Lists of pairs and maps have
    // identical Rust representations but different key validation rules.
    pub(super) fn codec(&self, ty: V, span: &Span) -> String {
        let mut codecs = self.codecs.borrow_mut();
        let id = codecs.len();
        let id = codecs.entry(ty).or_insert_with(|| (id, span.clone())).0;
        format!("json{id}")
    }

    pub(super) fn emit_codecs(&self, out: &mut String) -> Result<(), Diagnostic> {
        if self.codecs.borrow().is_empty() {
            return Ok(());
        }
        out.push_str(include_str!("json.rs.in"));
        let mut done = std::collections::BTreeSet::new();
        loop {
            let pending = self
                .codecs
                .borrow()
                .iter()
                .filter(|(ty, _)| !done.contains(*ty))
                .map(|(t, (_, s))| (*t, s.clone()))
                .collect::<Vec<_>>();
            if pending.is_empty() {
                break;
            }
            for (ty, span) in pending {
                done.insert(ty);
                self.emit_codec(ty, &span, out)?;
            }
        }
        Ok(())
    }

    fn emit_codec(&self, ty: V, span: &Span, out: &mut String) -> Result<(), Diagnostic> {
        let codec = |t| self.codec(t, span);
        let name = codec(ty);
        let rust = self.ty(ty);
        let mut enc = String::new();
        let mut dec = String::new();
        let mut aggregate = true;
        match ty {
            V::Int | V::Float | V::String | V::Bool | V::Unit => {
                aggregate = false;
                let (e, d) = match ty {
                    V::Int => ("w.s.push_str(&v.to_string());", "j.int()?"),
                    V::Float => ("w.float(*v);", "j.float()?"),
                    V::String => ("w.text(v)?;", "j.text()?.to_owned()"),
                    V::Bool => (
                        "w.s.push_str(if *v{\"true\"}else{\"false\"});",
                        "if let J::Bool(b)=j{*b}else{return None}",
                    ),
                    _ => (
                        "w.s.push_str(\"null\");",
                        "if !matches!(j,J::Null){return None}",
                    ),
                };
                enc.push_str(e);
                dec.push_str(d);
            }
            V::Record(id) => {
                let r = &self.program.records[id];
                enc.push_str("w.s.push('{');");
                write!(
                    dec,
                    "let o=j.object()?;if o.len()!={}{{return None}} {}{{",
                    r.fields.len(),
                    rust.split('<').next().unwrap()
                )
                .unwrap();
                for (i, (k, t)) in r.fields.iter().enumerate() {
                    let f = codec(*t);
                    if i > 0 {
                        enc.push_str("w.s.push(',');")
                    }
                    write!(
                        enc,
                        "w.text({k:?})?;w.s.push(':');{f}_write(&v.v_{k},w,d+1)?;"
                    )
                    .unwrap();
                    write!(dec, "v_{k}:{f}_read(o.get({k:?})?,d+1)?,").unwrap();
                }
                enc.push_str("w.s.push('}');");
                dec.push('}');
            }
            V::List(id) | V::Map(id) | V::Option(id) | V::Tuple(id) | V::Enum(id) => {
                match &self.program.types[id] {
                    T::List(t) => {
                        let f = codec(*t);
                        enc=format!("w.s.push('[');for (i,x) in v.iter().enumerate(){{if i>0{{w.s.push(',')}}{f}_write(x,w,d+1)?;}}w.s.push(']');");
                        dec=format!("j.array()?.iter().map(|x|{f}_read(x,d+1)).collect::<Option<Vec<_>>>()?");
                    }
                    T::Map { key, value } => {
                        let k = codec(*key);
                        let v = codec(*value);
                        enc=format!("w.s.push('[');for (i,(key,val)) in v.0.iter().enumerate(){{w.add(1)?;if i>0{{w.s.push(',')}} w.s.push('[');{k}_write(key,w,d+1)?;w.s.push(',');{v}_write(val,w,d+1)?;w.s.push(']');}}w.s.push(']');");
                        dec=format!("let mut seen=std::collections::BTreeSet::new();let mut entries=Vec::new();for pair in j.array()?{{let [a,b]=pair.array()? else{{return None}};let key={k}_read(a,d+1)?;if !seen.insert(key.clone()){{return None}}entries.push((key,{v}_read(b,d+1)?));}} UbiMap(entries)");
                    }
                    T::Option(t) => {
                        let f = codec(*t);
                        enc = format!(
                            r#"w.add(1)?;if let Some(x)=v{{w.s.push_str("{{\"tag\":\"Some\",\"value\":");{f}_write(x,w,d+1)?;w.s.push('}}')}}else{{w.s.push_str("{{\"tag\":\"None\"}}")}}"#
                        );
                        dec = format!(
                            r#"let o=j.object()?;match (o.get("tag")?.text()?,o.len()){{("None",1)=>None,("Some",2)=>Some({f}_read(o.get("value")?,d+1)?),_=>return None}}"#
                        );
                    }
                    T::Tuple(ts) => {
                        enc.push_str("w.s.push('[');");
                        write!(
                            dec,
                            "let a=j.array()?;if a.len()!={}{{return None}}(",
                            ts.len()
                        )
                        .unwrap();
                        for (i, t) in ts.iter().enumerate() {
                            let f = codec(*t);
                            if i > 0 {
                                enc.push_str("w.s.push(',');")
                            }
                            write!(enc, "{f}_write(&v.{i},w,d+1)?;").unwrap();
                            write!(dec, "{f}_read(&a[{i}],d+1)?,").unwrap();
                        }
                        enc.push_str("w.s.push(']');");
                        dec.push(')');
                    }
                    T::Enum { variants, .. } => {
                        enc.push_str("w.add(2)?;match v{");
                        dec.push_str(r#"let o=j.object()?;if o.len()!=2{return None}let a=o.get("values")?.array()?;match (o.get("tag")?.text()?,a.len()){"#);
                        for (tag, ts) in variants {
                            let variant = self.variant(ty, tag);
                            let bindings = (0..ts.len())
                                .map(|i| format!("x{i}"))
                                .collect::<Vec<_>>()
                                .join(",");
                            write!(enc,r#"{variant}({bindings})=>{{w.s.push_str("{{\"tag\":");w.text({tag:?})?;w.s.push_str(",\"values\":[");"#).unwrap();
                            write!(dec, "({tag:?},{})=>{variant}(", ts.len()).unwrap();
                            for (i, t) in ts.iter().enumerate() {
                                let f = codec(*t);
                                if i > 0 {
                                    enc.push_str("w.s.push(',');")
                                }
                                write!(enc, "{f}_write(x{i},w,d+1)?;").unwrap();
                                let field =
                                    self.payload(ty, tag, i, format!("{f}_read(&a[{i}],d+1)?"));
                                write!(dec, "{field},").unwrap();
                            }
                            enc.push_str("w.s.push_str(\"]}\");},");
                            dec.push_str("),");
                        }
                        enc.push('}');
                        dec.push_str("_=>return None}");
                    }
                    _ => unreachable!(),
                }
            }
            _ => return Err(unsupported(span, "JSON for an unresolved or non-data type")),
        }
        let guard = if aggregate {
            "if d>=32{return None}"
        } else {
            ""
        };
        writeln!(out,"fn {name}_write(v:&{rust},w:&mut Writer,d:usize)->Option<()>{{{guard}w.add(1)?;{enc} Some(())}}").unwrap();
        writeln!(
            out,
            "fn {name}_read(j:&J,d:usize)->Option<{rust}>{{{guard}Some({{{dec}}})}}"
        )
        .unwrap();
        Ok(())
    }
}
