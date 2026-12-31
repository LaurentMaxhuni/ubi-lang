use super::*;
use ValueType as V;

/// Built-ins that look at their arguments and return something new. They borrow a
/// local instead of copying it.
fn only_reads(name: &str) -> bool {
    matches!(
        name,
        "length"
            | "mapHas"
            | "mapGet"
            | "mapKeys"
            | "mapValues"
            | "join"
            | "split"
            | "trim"
            | "contains"
            | "startsWith"
            | "endsWith"
            | "indexOf"
            | "lastIndexOf"
            | "replace"
            | "slice"
            | "reverseString"
            | "parseInt"
            | "parseFloat"
            | "jsonEncode"
            | "jsonDecode"
            | "jsonDecodeAt"
    )
}

impl Emitter<'_> {
    pub(super) fn builtin(
        &self,
        expr: &ExprIr,
        name: &str,
        args: &[ExprIr],
        last_use: LastUse<'_>,
    ) -> Result<String, Diagnostic> {
        // Evaluate all arguments once, in source order, before the operation.
        let mut out = String::new();
        let collection = matches!(
            name,
            "map"
                | "filter"
                | "find"
                | "fold"
                | "anyMatch"
                | "allMatch"
                | "countWhere"
                | "findIndex"
        );
        // Reading a local has no effect, so moving or borrowing one can wait until the
        // other arguments are done, unless one of them assigns it.
        let mut late = String::new();
        let assigned_later =
            |i: usize, name: &str| args[i + 1..].iter().any(|a| a.may_assign(name));
        let repeated = |i: usize, name: &str| {
            let same = |a: &ExprIr| matches!(&a.kind, E::Local(other) if other == name);
            args[i + 1..].iter().any(same)
        };
        // A returned or overwritten local can move after its last use.
        let consumed = |i: usize| match &args.get(i)?.kind {
            E::Local(local)
                if match last_use {
                    LastUse::None => false,
                    LastUse::Replaced(name) => local == name,
                    LastUse::FunctionTail => true,
                } && !repeated(i, local)
                    && !assigned_later(i, local) =>
            {
                Some(local_name(local))
            }
            _ => None,
        };
        let moves_entries = matches!(name, "mapKeys" | "mapValues") && consumed(0).is_some();
        let borrows = !moves_entries && only_reads(name);
        for (i, arg) in args.iter().enumerate() {
            if borrows && !matches!(arg.ty, V::Int | V::Float | V::Bool | V::Unit) {
                match self.place(arg) {
                    Some((root, path)) if !assigned_later(i, root) => {
                        write!(late, "let a{i}=&{path};").unwrap();
                    }
                    _ => {
                        write!(
                            out,
                            "let a{i}: &{} = &{};",
                            self.ty(arg.ty),
                            self.expr(arg)?
                        )
                        .unwrap();
                    }
                }
                continue;
            }
            if let Some(local) = consumed(i) {
                write!(late, "let a{i}={local};").unwrap();
                continue;
            }
            if collection && i + 1 == args.len() && matches!(arg.kind, E::Arrow { .. }) {
                write!(out, "let a{i}={{{}}};", self.arrow(arg, false)?).unwrap();
                continue;
            }
            // A computed seed may reassign the input before iteration starts.
            if let (true, 0, E::Local(local)) = (collection, i, &arg.kind) {
                if !repeated(i, local) && !assigned_later(i, local) {
                    write!(late, "let a0={}.iter().cloned();", local_name(local)).unwrap();
                    continue;
                }
            }
            write!(out, "let a{i}: {} = {};", self.ty(arg.ty), self.expr(arg)?).unwrap();
        }
        out.push_str(&late);
        let first = args.first().map(|a| a.ty);
        let body = match name {
            "refine" => {
                let V::Option(id)=expr.ty else{unreachable!()};
                let TypeInfo::Option(t)=self.program.types[id] else{unreachable!()};
                return Ok(format!("{out}{}::try_new(a0)", self.ty(t)))
            }
            "jsonEncode" => {
                self.writes_json.set(true);
                if matches!(first,Some(V::List(id)) if matches!(self.program.types[id], TypeInfo::List(V::Int))) {
                    return Ok(format!("{out}Writer::integers(&a0)"));
                }
                "let mut w=Writer::default();a0.write_json(&mut w).and_then(|_|w.finish())"
            }
            "jsonDecode" | "jsonDecodeAt" => {
                let V::Option(id)=expr.ty else{unreachable!()};
                let TypeInfo::Option(t)=self.program.types[id] else{unreachable!()};
                let f=self.codec(t,&expr.span);
                if name == "jsonDecodeAt" {
                    return Ok(format!("{out}J::parse(&a0).and_then(|j|{f}_read(j.at(&a1)?,1))"))
                }
                if matches!(t,V::List(id) if matches!(self.program.types[id], TypeInfo::List(V::Int))) {
                    return Ok(format!("{out}J::integers(&a0).or_else(||J::parse(&a0).and_then(|j|{f}_read(&j,1)))"))
                }
                return Ok(format!("{out}J::parse(&a0).and_then(|j|{f}_read(&j,1))"))
            }
            "httpRequest" => {
                let V::Enum(id)=expr.ty else{unreachable!()};
                let TypeInfo::Enum{variants,..}=&self.program.types[id] else{unreachable!()};
                let f=self.codec(variants["Ok"][0],&expr.span);
                return Ok(format!(r#"{out}a0("httpRequest",vec![a1,a2,a3,a4]).await.and_then(|reply|reply.and_then(|s|J::parse(&s)).and_then(|j|{f}_read(&j,1)).ok_or_else(||HostError::Decode("Invalid HTTP response".into())))"#))
            }
            "range" => "a0..a1",
            "length" => {
                let count = if first == Some(V::String) { "a0.chars().count()" } else { "a0.len()" };
                return Ok(format!("{out}i32::try_from({count}).map_err(|_|Fault{{code:\"UBI-R0003\",message:\"Length exceeds int range\"}})?"))
            }
            "mapEmpty" => "UbiMap::default()",
            "mapSet" => "check_item(&a2)?;let mut map=a0;map.insert(a1,a2);map",
            "mapRemove" => "let mut map=a0;map.remove(&a1);map",
            "mapHas" => "a0.get(&a1).is_some()",
            "mapGet" => "a0.get(&a1).cloned()",
            "mapKeys" => if moves_entries {
                "a0.into_entries().into_iter().map(|e|e.0).collect::<Vec<_>>()"
            } else {
                "a0.entries().iter().map(|e|e.0.clone()).collect::<Vec<_>>()"
            },
            "mapValues" => if moves_entries {
                "a0.into_entries().into_iter().map(|e|e.1).collect::<Vec<_>>()"
            } else {
                "a0.entries().iter().map(|e|e.1.clone()).collect::<Vec<_>>()"
            },
            "append" => "check_item(&a1)?;let mut list=a0;list.push(a1);list",
            "set" => "let mut list=a0;if let Some(slot)=list.get_mut(a1 as usize){*slot=a2;Some(list)}else{None}",
            "map" => "let mut v=Vec::with_capacity(a0.len());for x in a0 {v.push(a1(x,depth+1)?);}v",
            "filter" => "let mut v=Vec::new();for x in a0 {if a1(x.clone(),depth+1)?{v.push(x)}}v",
            "find" => "let mut v=None;for x in a0 {if a1(x.clone(),depth+1)?{v=Some(x);break}}v",
            "fold" => if self.fits_inside(expr.ty, 0) {
                "let mut acc=a1;for x in a0 {acc=a2(acc,x,depth+1)?;}acc"
            } else {
                "let mut acc=a1;for x in a0 {acc=bounded(a2(acc,x,depth+1)?)?;}acc"
            },
            "reverseList" => "let mut list=a0;list.reverse();list",
            "sliceList" => "let start=a1.max(0) as usize;a0.into_iter().skip(start).take((a2.max(0) as usize).saturating_sub(start)).collect::<Vec<_>>()",
            "concatLists" => "let mut list=a0;list.extend(a1);list",
            "anyMatch" => "let mut found=false;for x in a0{if a1(x,depth+1)?{found=true;break}}found",
            "allMatch" => "let mut all=true;for x in a0{if !a1(x,depth+1)?{all=false;break}}all",
            "countWhere" => "let mut count=0;for x in a0{if a1(x,depth+1)?{count+=1}}count",
            "findIndex" => "let mut found=-1;for (i,x) in a0.into_iter().enumerate(){if a1(x,depth+1)?{found=i as i32;break}}found",
            "sortedInts" => "let mut list=a0;list.sort_unstable();list",
            "join" => "a0.join(a1.as_str())",
            "trim" => r"a0.trim_matches([' ','\t','\r','\n']).to_owned()",
            "split" => "if a1.is_empty(){a0.chars().map(|c|c.to_string()).collect::<Vec<_>>()}else{a0.split(a1.as_str()).map(String::from).collect::<Vec<_>>()}",
            "indexOf" => "string_index(&a0,&a1,false)",
            "lastIndexOf" => "string_index(&a0,&a1,true)",
            "isLeapYear" => "is_leap_year(a0)",
            "daysInMonth" => "days_in_month(a0,a1)",
            "contains" if first == Some(V::String) => "a0.contains(a1.as_str())",
            "startsWith" => "a0.starts_with(a1.as_str())",
            "endsWith" => "a0.ends_with(a1.as_str())",
            "asciiLower" => "let mut s=a0;s.make_ascii_lowercase();s",
            "asciiUpper" => "let mut s=a0;s.make_ascii_uppercase();s",
            "reverseString" => "a0.chars().rev().collect::<String>()",
            "replace" => "a0.replace(a1.as_str(),a2)",
            "slice" => "let start=a1.max(0) as usize;a0.chars().skip(start).take((a2.max(0) as usize).saturating_sub(start)).collect::<String>()",
            "parseFloat" => "parse_float(&a0)",
            "toInt" => "to_int(a0)",
            "parseInt" => "a0.parse::<i32>().ok()",
            "toString" if matches!(first, Some(V::String | V::Int | V::Bool)) => "a0.to_string()",
            "toFloat" => "f64::from(a0)",
            "abs" if first == Some(V::Int) => "a0.checked_abs().ok_or(OVERFLOW)?",
            "min" | "max" if first == Some(V::Int) => return Ok(format!("{out}a0.{name}(a1)")),
            "clamp" if first == Some(V::Int) => r#"if a1>a2{return Err(Fault{code:"UBI-R0003",message:"Clamp lower bound exceeds upper bound"})}a0.clamp(a1,a2)"#,
            "abs" | "sqrt" | "round" | "floor" | "ceil" | "sin" | "cos" | "tan" | "exp" => return Ok(format!("{out}a0.{name}()")),
            "log" => "a0.ln()",
            "pow" => "float_pow(a0,a1)",
            "min" => "float_min(a0,a1)",
            "max" => "float_max(a0,a1)",
            "clamp" => r#"if a1>a2{return Err(Fault{code:"UBI-R0003",message:"Clamp lower bound exceeds upper bound"})}float_min(float_max(a0,a1),a2)"#,
            "consoleLog" => "a0(&a1)",
            "storageGet" | "storageGetAsync" if self.native => {
                r#"a0.read(&a1).map_err(|message| HostError::Failure(message.into()))"#
            }
            "storageSet" | "storageSetAsync" if self.native => {
                r#"a0.create(&a1, &a2).map_err(|message| HostError::Failure(message.into()))"#
            }
            "storageRemove" | "storageRemoveAsync" if self.native => {
                r#"Err::<(), HostError>(HostError::Failure("File removal is not granted".into()))"#
            }
            "httpGet" => r#"a0("httpGet",vec![a1]).await.and_then(|v|v.ok_or_else(||HostError::Decode("Missing response".into())))"#,
            "storageGet" => r#"storage_now(a0,"storageGet",vec![a1])"#,
            "storageSet" => r#"storage_now(a0,"storageSet",vec![a1,a2]).map(|_|())"#,
            "storageRemove" => r#"storage_now(a0,"storageRemove",vec![a1]).map(|_|())"#,
            "storageGetAsync" => r#"a0("storageGetAsync",vec![a1]).await"#,
            "storageSetAsync" => r#"a0("storageSetAsync",vec![a1,a2]).await.map(|_|())"#,
            "storageRemoveAsync" => r#"a0("storageRemoveAsync",vec![a1]).await.map(|_|())"#,
            _ => return Err(unsupported(&expr.span, &format!("builtin {name}"))),
        };
        out.push_str(body);
        Ok(out)
    }
}
