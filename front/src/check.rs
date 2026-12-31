use crate::ast::*;
use crate::diag::*;
use crate::plan::{AggSpec, Plan};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ty {
    U32,
    U64,
    I64,
    F64,
    Str,
    Bool,
    Unknown,
}

const TYPES: &[&str] = &["u32", "u64", "i64", "f64", "str", "bool"];
const STAGES: &[&str] = &["filter", "sort", "limit", "select", "mutate", "group", "agg", "write"];
const AGGS: &[&str] = &["sum", "mean", "min", "max", "count", "corr"];

impl Ty {
    fn name(self) -> &'static str {
        match self {
            Ty::U32 => "u32",
            Ty::U64 => "u64",
            Ty::I64 => "i64",
            Ty::F64 => "f64",
            Ty::Str => "str",
            Ty::Bool => "bool",
            Ty::Unknown => "?",
        }
    }
    fn numeric(self) -> bool {
        matches!(self, Ty::U32 | Ty::U64 | Ty::I64 | Ty::F64)
    }
    fn parse(s: &str) -> Option<Ty> {
        Some(match s {
            "u32" => Ty::U32,
            "u64" => Ty::U64,
            "i64" => Ty::I64,
            "f64" => Ty::F64,
            "str" => Ty::Str,
            "bool" => Ty::Bool,
            _ => return None,
        })
    }
}

type Schema = Vec<(String, Ty)>;

#[derive(Clone)]
enum Val {
    Table { plan: Plan, schema: Schema },
    Grouped { plan: Plan, schema: Schema, keys: Vec<String> },
    Scalar,
    Bad,
}

fn edit(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i];
        for j in 1..=b.len() {
            let c = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            cur.push((prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + c));
        }
        prev = cur;
    }
    prev[b.len()]
}

fn closest<'a>(name: &str, cands: impl Iterator<Item = &'a str>) -> Option<String> {
    let mut best: Option<(usize, String)> = None;
    for c in cands {
        let d = edit(name, c);
        if d <= 2 && d < name.len() && best.as_ref().is_none_or(|b| d < b.0) {
            best = Some((d, c.to_string()));
        }
    }
    best.map(|b| b.1)
}

fn unknown_col(name: &str, span: Span, schema: &Schema) -> Diag {
    let mut d = Diag::new("E0201", format!("unknown column `{}`", name), span);
    let cols: Vec<&str> = schema.iter().map(|c| c.0.as_str()).collect();
    if let Some(s) = closest(name, cols.iter().copied()) {
        d = d.note(format!("a column with a similar name exists: `{}`", s)).fix(span, s, "MaybeIncorrect");
    } else if !cols.is_empty() {
        d = d.note(format!("available columns: {}", cols.join(", ")));
    }
    d
}

fn type_expr(e: &Expr, schema: &Schema, diags: &mut Vec<Diag>) -> Ty {
    match &e.kind {
        ExprKind::Ident(n) => {
            if n == "true" || n == "false" {
                return Ty::Bool;
            }
            match schema.iter().find(|c| &c.0 == n) {
                Some(c) => c.1,
                None => {
                    diags.push(unknown_col(n, e.span, schema));
                    Ty::Unknown
                }
            }
        }
        ExprKind::Int(_) => Ty::I64,
        ExprKind::Float(_) => Ty::F64,
        ExprKind::Str(_) => Ty::Str,
        ExprKind::Call { name, name_span, args } => match name.as_str() {
            "is_null" => {
                if args.len() != 1 || args[0].name.is_some() {
                    diags.push(Diag::new("E0205", format!("`is_null` takes one value, found {} argument(s)", args.len()), e.span));
                } else {
                    type_expr(&args[0].value, schema, diags);
                }
                Ty::Bool
            }
            "coalesce" => {
                if args.len() != 2 || args.iter().any(|a| a.name.is_some()) {
                    diags.push(Diag::new("E0205", format!("`coalesce` takes two values, found {} argument(s)", args.len()), e.span));
                    return Ty::Unknown;
                }
                let lt = type_expr(&args[0].value, schema, diags);
                let rt = type_expr(&args[1].value, schema, diags);
                if lt == Ty::Unknown || rt == Ty::Unknown {
                    return Ty::Unknown;
                }
                if lt.numeric() && rt.numeric() {
                    if lt == Ty::F64 || rt == Ty::F64 {
                        Ty::F64
                    } else if lt == rt {
                        lt
                    } else {
                        Ty::I64
                    }
                } else if lt == rt {
                    lt
                } else {
                    diags.push(Diag::new("E0206", format!("`coalesce` needs matching types, found {} and {}", lt.name(), rt.name()), e.span));
                    Ty::Unknown
                }
            }
            "len" | "upper" | "lower" | "trim" | "contains" | "starts_with" | "ends_with" => {
                let (want, ret) = match name.as_str() {
                    "len" => (1, Ty::I64),
                    "upper" | "lower" | "trim" => (1, Ty::Str),
                    _ => (2, Ty::Bool),
                };
                if args.len() != want || args.iter().any(|a| a.name.is_some()) {
                    diags.push(Diag::new("E0205", format!("`{}` takes {} unnamed string value(s), found {} argument(s)", name, want, args.len()), e.span));
                    return ret;
                }
                for a in args {
                    let t = type_expr(&a.value, schema, diags);
                    if t != Ty::Str && t != Ty::Unknown {
                        diags.push(Diag::new("E0206", format!("`{}` needs str arguments, found {}", name, t.name()), a.value.span));
                    }
                }
                ret
            }
            _ => {
                diags.push(Diag::new("E0204", format!("function `{}` cannot be used inside an expression", name), *name_span).note("functions are pipeline stages; chain them with `|>`; inside expressions only `is_null`, `coalesce`, `len`, `upper`, `lower`, `trim`, `contains`, `starts_with` and `ends_with` exist"));
                Ty::Unknown
            }
        },
        ExprKind::Pipe { .. } => {
            diags.push(Diag::new("E0207", "a pipeline cannot be used inside an expression", e.span));
            Ty::Unknown
        }
        ExprKind::Unary { op, e: inner } => {
            let t = type_expr(inner, schema, diags);
            if t == Ty::Unknown {
                return if *op == "not" { Ty::Bool } else { Ty::Unknown };
            }
            if *op == "not" {
                if t != Ty::Bool {
                    diags.push(Diag::new("E0206", format!("`not` needs a bool operand, found {}", t.name()), e.span));
                }
                Ty::Bool
            } else if !t.numeric() {
                diags.push(Diag::new("E0206", format!("unary `-` needs a numeric operand, found {}", t.name()), e.span));
                Ty::Unknown
            } else {
                t
            }
        }
        ExprKind::Bin { op, l, r } => {
            let lt = type_expr(l, schema, diags);
            let rt = type_expr(r, schema, diags);
            let is_logic = *op == "and" || *op == "or";
            let is_cmp = matches!(*op, "<" | "<=" | ">" | ">=" | "==" | "!=");
            if lt == Ty::Unknown || rt == Ty::Unknown {
                return if is_logic || is_cmp { Ty::Bool } else { Ty::Unknown };
            }
            if is_logic {
                if lt != Ty::Bool || rt != Ty::Bool {
                    diags.push(Diag::new("E0206", format!("`{}` needs bool operands, found {} and {}", op, lt.name(), rt.name()), e.span));
                }
                return Ty::Bool;
            }
            if is_cmp {
                let ok = (lt.numeric() && rt.numeric()) || (lt == rt && (lt == Ty::Str || (lt == Ty::Bool && (*op == "==" || *op == "!="))));
                if !ok {
                    diags.push(Diag::new("E0206", format!("cannot compare {} with {}", lt.name(), rt.name()), e.span));
                }
                return Ty::Bool;
            }
            if !(lt.numeric() && rt.numeric()) {
                diags.push(Diag::new("E0206", format!("`{}` needs numeric operands, found {} and {}", op, lt.name(), rt.name()), e.span));
                return Ty::Unknown;
            }
            if lt == Ty::F64 || rt == Ty::F64 {
                Ty::F64
            } else if lt == rt {
                lt
            } else {
                Ty::I64
            }
        }
    }
}

fn arity(name: &str, expect: &str, args: &[Arg], call: Span, diags: &mut Vec<Diag>) {
    diags.push(Diag::new("E0205", format!("`{}` takes {}, found {} argument(s)", name, expect, args.len()), call));
}

fn col_arg(a: &Arg, schema: &Schema, diags: &mut Vec<Diag>) -> Option<(String, Ty)> {
    if a.name.is_some() {
        diags.push(Diag::new("E0205", "expected a plain column name, not a named argument", a.value.span));
        return None;
    }
    match &a.value.kind {
        ExprKind::Ident(n) => match schema.iter().find(|c| &c.0 == n) {
            Some(c) => Some((c.0.clone(), c.1)),
            None => {
                diags.push(unknown_col(n, a.value.span, schema));
                None
            }
        },
        _ => {
            diags.push(Diag::new("E0205", "expected a column name", a.value.span));
            None
        }
    }
}

fn agg_type(f: &str, fspan: Span, fargs: &[Arg], whole: Span, schema: &Schema, diags: &mut Vec<Diag>) -> Option<Ty> {
    match f {
        "count" => {
            if !fargs.is_empty() {
                diags.push(Diag::new("E0205", "`count` takes no arguments", whole));
                None
            } else {
                Some(Ty::U64)
            }
        }
        "sum" | "mean" | "min" | "max" => {
            if fargs.len() != 1 || fargs[0].name.is_some() {
                diags.push(Diag::new("E0205", format!("`{}` takes one column", f), whole));
                return None;
            }
            let (_, t) = col_arg(&fargs[0], schema, diags)?;
            if t != Ty::Unknown && !t.numeric() {
                diags.push(Diag::new("E0206", format!("`{}` needs a numeric column, found {}", f, t.name()), fargs[0].value.span));
                return None;
            }
            Some(match (f, t) {
                (_, Ty::Unknown) => Ty::Unknown,
                ("mean", _) => Ty::F64,
                ("sum", Ty::F64) => Ty::F64,
                ("sum", Ty::I64) => Ty::I64,
                ("sum", _) => Ty::U64,
                (_, t) => t,
            })
        }
        "corr" => {
            if fargs.len() != 2 || fargs.iter().any(|a| a.name.is_some()) {
                diags.push(Diag::new("E0205", "`corr` takes two columns", whole));
                return None;
            }
            let mut ok = true;
            for a in fargs {
                match col_arg(a, schema, diags) {
                    Some((_, t)) => {
                        if t != Ty::Unknown && !t.numeric() {
                            diags.push(Diag::new("E0206", format!("`corr` needs numeric columns, found {}", t.name()), a.value.span));
                            ok = false;
                        }
                    }
                    None => ok = false,
                }
            }
            if ok { Some(Ty::F64) } else { None }
        }
        other => {
            let mut d = Diag::new("E0204", format!("unknown aggregate function `{}`", other), fspan);
            if let Some(s) = closest(other, AGGS.iter().copied()) {
                d = d.note(format!("did you mean `{}`?", s)).fix(fspan, s, "MaybeIncorrect");
            } else {
                d = d.note(format!("aggregates: {}", AGGS.join(", ")));
            }
            diags.push(d);
            None
        }
    }
}

fn stage(input: Val, name: &str, name_span: Span, args: &[Arg], call: Span, diags: &mut Vec<Diag>) -> Val {
    let (plan, schema, keys) = match input {
        Val::Bad => return Val::Bad,
        Val::Scalar => {
            diags.push(Diag::new("E0207", "the left side of `|>` is not a table", call).note("start a pipeline with a declared table, or a `let` bound to one"));
            return Val::Bad;
        }
        Val::Table { plan, schema } => (plan, schema, None),
        Val::Grouped { plan, schema, keys } => (plan, schema, Some(keys)),
    };
    if keys.is_some() && name != "agg" {
        diags.push(Diag::new("E0209", format!("`group` must be followed by `agg`, found `{}`", name), name_span));
        return Val::Bad;
    }
    match name {
        "filter" => {
            if args.len() != 1 || args[0].name.is_some() {
                arity("filter", "one predicate", args, call, diags);
                return Val::Table { plan, schema };
            }
            let t = type_expr(&args[0].value, &schema, diags);
            if t != Ty::Bool && t != Ty::Unknown {
                diags.push(Diag::new("E0210", format!("filter predicate must be bool, found {}", t.name()), args[0].value.span));
                return Val::Table { plan, schema };
            }
            Val::Table { plan: Plan::Filter { input: Box::new(plan), pred: args[0].value.show(), expr: args[0].value.clone() }, schema }
        }
        "sort" => {
            // A key written `desc(col)` or `asc(col)` has its own direction; the others follow the `desc:` option.
            let mut ks: Vec<(String, Option<bool>)> = vec![];
            let mut desc = false;
            let mut ok = true;
            for a in args {
                match a.name.as_deref() {
                    Some("desc") => match &a.value.kind {
                        ExprKind::Ident(v) if v == "true" || v == "false" => desc = v == "true",
                        _ => {
                            diags.push(Diag::new("E0205", "`desc` must be `true` or `false`", a.value.span));
                            ok = false;
                        }
                    },
                    Some(o) => {
                        diags.push(Diag::new("E0205", format!("unknown option `{}` for `sort`", o), a.name_span.unwrap_or(a.value.span)));
                        ok = false;
                    }
                    None => match &a.value.kind {
                        ExprKind::Call { name: cname, args: dargs, .. } if matches!(cname.as_str(), "desc" | "asc") => {
                            let d = cname == "desc";
                            if dargs.len() != 1 {
                                arity(cname, "one column", dargs, a.value.span, diags);
                                ok = false;
                            } else {
                                match col_arg(&dargs[0], &schema, diags) {
                                    Some((n, _)) => ks.push((n, Some(d))),
                                    None => ok = false,
                                }
                            }
                        }
                        _ => match col_arg(a, &schema, diags) {
                            Some((n, _)) => ks.push((n, None)),
                            None => ok = false,
                        },
                    },
                }
            }
            if ks.is_empty() && ok {
                diags.push(Diag::new("E0205", "`sort` needs at least one column", call));
                ok = false;
            }
            if !ok {
                return Val::Table { plan, schema };
            }
            let ks: Vec<(String, bool)> = ks.into_iter().map(|(n, d)| (n, d.unwrap_or(desc))).collect();
            Val::Table { plan: Plan::Sort { input: Box::new(plan), keys: ks }, schema }
        }
        "limit" => {
            if args.len() != 1 || args[0].name.is_some() {
                arity("limit", "one row count", args, call, diags);
                return Val::Table { plan, schema };
            }
            match &args[0].value.kind {
                ExprKind::Int(n) if *n >= 0 => Val::Table { plan: Plan::Limit { input: Box::new(plan), n: *n }, schema },
                _ => {
                    diags.push(Diag::new("E0205", "`limit` needs a non-negative integer literal", args[0].value.span));
                    Val::Table { plan, schema }
                }
            }
        }
        "select" | "group" => {
            if args.is_empty() {
                diags.push(Diag::new("E0205", format!("`{}` needs at least one column", name), call));
                return Val::Bad;
            }
            let mut cols: Vec<(String, Ty)> = vec![];
            let mut ok = true;
            for a in args {
                match col_arg(a, &schema, diags) {
                    Some(c) => cols.push(c),
                    None => ok = false,
                }
            }
            if !ok {
                return Val::Bad;
            }
            let names: Vec<String> = cols.iter().map(|c| c.0.clone()).collect();
            if name == "select" {
                Val::Table { plan: Plan::Select { input: Box::new(plan), cols: names }, schema: cols }
            } else {
                Val::Grouped { plan, schema, keys: names }
            }
        }
        "agg" => {
            let keys = keys.unwrap_or_default();
            if args.is_empty() {
                diags.push(Diag::new("E0205", "`agg` needs at least one aggregate", call));
                return Val::Bad;
            }
            let mut out: Schema = keys.iter().map(|k| (k.clone(), schema.iter().find(|c| &c.0 == k).map(|c| c.1).unwrap_or(Ty::Unknown))).collect();
            let mut aggs: Vec<String> = vec![];
            let mut specs: Vec<AggSpec> = vec![];
            // Aggregate arguments that are expressions become hidden computed columns in a Mutate stage before the Aggregate.
            let mut hidden: Vec<(String, String, Expr)> = vec![];
            let mut schema_x = schema.clone();
            let mut ok = true;
            for a in args {
                let out_name = match &a.name {
                    Some(n) => n.clone(),
                    None => {
                        diags.push(Diag::new("E0205", "aggregates must be named, like `total: sum(col)`", a.value.span));
                        ok = false;
                        continue;
                    }
                };
                let (f, fspan, fargs) = match &a.value.kind {
                    ExprKind::Call { name, name_span, args } => (name.as_str(), *name_span, args),
                    _ => {
                        diags.push(Diag::new("E0205", "expected an aggregate call such as `sum(col)`", a.value.span));
                        ok = false;
                        continue;
                    }
                };
                let mut rew: Vec<Arg> = Vec::with_capacity(fargs.len());
                let mut bad = false;
                for fa in fargs.iter() {
                    if fa.name.is_some() || matches!(fa.value.kind, ExprKind::Ident(_)) {
                        rew.push(fa.clone());
                        continue;
                    }
                    let t = type_expr(&fa.value, &schema, diags);
                    let (hty, tn) = match t {
                        Ty::Unknown => {
                            bad = true;
                            continue;
                        }
                        Ty::F64 => (Ty::F64, "f64"),
                        Ty::Bool => (Ty::Bool, "bool"),
                        Ty::Str => (Ty::Str, "str"),
                        _ => (Ty::I64, "i64"),
                    };
                    let mut n = hidden.len();
                    let mut hn = format!("__agg{}", n);
                    while schema_x.iter().any(|c| c.0 == hn) {
                        n += 1;
                        hn = format!("__agg{}", n);
                    }
                    hidden.push((hn.clone(), tn.to_string(), fa.value.clone()));
                    schema_x.push((hn.clone(), hty));
                    rew.push(Arg { name: None, name_span: None, value: Expr { kind: ExprKind::Ident(hn), span: fa.value.span } });
                }
                if bad {
                    ok = false;
                    continue;
                }
                let ty = match agg_type(f, fspan, &rew, a.value.span, &schema_x, diags) {
                    Some(t) => t,
                    None => {
                        ok = false;
                        continue;
                    }
                };
                if out.iter().any(|c| c.0 == out_name) {
                    diags.push(Diag::new("E0208", format!("duplicate output column `{}`", out_name), a.name_span.unwrap_or(a.value.span)));
                    ok = false;
                    continue;
                }
                specs.push(AggSpec {
                    name: out_name.clone(),
                    func: f.to_string(),
                    cols: rew.iter().filter_map(|x| if let ExprKind::Ident(n) = &x.value.kind { Some(n.clone()) } else { None }).collect(),
                });
                aggs.push(format!("{} = {}", out_name, a.value.show()));
                out.push((out_name, ty));
            }
            if !ok {
                return Val::Bad;
            }
            let input = if hidden.is_empty() { plan } else { Plan::Mutate { input: Box::new(plan), cols: hidden } };
            Val::Table { plan: Plan::Aggregate { input: Box::new(input), keys, aggs, specs }, schema: out }
        }
        "mutate" => {
            if args.is_empty() {
                diags.push(Diag::new("E0205", "`mutate` needs at least one named expression", call));
                return Val::Table { plan, schema };
            }
            let mut specs: Vec<(String, String, Expr)> = vec![];
            let mut out = schema.clone();
            let mut ok = true;
            for a in args {
                let nm = match &a.name {
                    Some(n) => n.clone(),
                    None => {
                        diags.push(Diag::new("E0205", "expressions in `mutate` must be named, like `total: price * qty`", a.value.span));
                        ok = false;
                        continue;
                    }
                };
                let t = type_expr(&a.value, &schema, diags);
                if out.iter().any(|c| c.0 == nm) {
                    diags.push(Diag::new("E0208", format!("duplicate column `{}`", nm), a.name_span.unwrap_or(a.value.span)));
                    ok = false;
                    continue;
                }
                let (ty, tn) = match t {
                    Ty::F64 => (Ty::F64, "f64"),
                    Ty::Bool => (Ty::Bool, "bool"),
                    Ty::Str => (Ty::Str, "str"),
                    Ty::Unknown => {
                        ok = false;
                        continue;
                    }
                    _ => (Ty::I64, "i64"),
                };
                specs.push((nm.clone(), tn.to_string(), a.value.clone()));
                out.push((nm, ty));
            }
            if !ok {
                return Val::Table { plan, schema };
            }
            Val::Table { plan: Plan::Mutate { input: Box::new(plan), cols: specs }, schema: out }
        }
        "write" => {
            if args.len() != 1 || args[0].name.is_some() {
                arity("write", "one file path", args, call, diags);
                return Val::Table { plan, schema };
            }
            match &args[0].value.kind {
                ExprKind::Str(p) => Val::Table { plan: Plan::Write { input: Box::new(plan), path: p.clone() }, schema },
                _ => {
                    diags.push(Diag::new("E0205", "`write` needs a file path string", args[0].value.span));
                    Val::Table { plan, schema }
                }
            }
        }
        other => {
            let mut d = Diag::new("E0204", format!("unknown pipeline stage `{}`", other), name_span);
            if let Some(s) = closest(other, STAGES.iter().copied()) {
                d = d.note(format!("did you mean `{}`?", s)).fix(name_span, s, "MaybeIncorrect");
            } else {
                d = d.note(format!("stages: {}", STAGES.join(", ")));
            }
            diags.push(d);
            Val::Bad
        }
    }
}

fn eval(e: &Expr, env: &HashMap<String, Val>, diags: &mut Vec<Diag>) -> Val {
    match &e.kind {
        ExprKind::Ident(n) => match env.get(n) {
            Some(v) => v.clone(),
            None => {
                let mut d = Diag::new("E0200", format!("undefined name `{}`", n), e.span);
                if let Some(s) = closest(n, env.keys().map(|k| k.as_str())) {
                    d = d.note(format!("a name that is defined and similar: `{}`", s)).fix(e.span, s, "MaybeIncorrect");
                }
                diags.push(d);
                Val::Bad
            }
        },
        ExprKind::Pipe { lhs, rhs } => {
            let l = eval(lhs, env, diags);
            match &rhs.kind {
                ExprKind::Call { name, name_span, args } => stage(l, name, *name_span, args, rhs.span, diags),
                _ => Val::Bad,
            }
        }
        ExprKind::Call { name, .. } => {
            diags.push(Diag::new("E0207", format!("a pipeline must start with a table, found a call to `{}`", name), e.span));
            Val::Bad
        }
        _ => {
            type_expr(e, &Vec::new(), diags);
            Val::Scalar
        }
    }
}

pub fn check(prog: &Program) -> (Vec<Plan>, Vec<Diag>) {
    let mut env: HashMap<String, Val> = HashMap::new();
    let mut diags: Vec<Diag> = vec![];
    let mut plans: Vec<Plan> = vec![];
    for s in &prog.stmts {
        match s {
            Stmt::Table { name, name_span, cols, path } => {
                let mut schema: Schema = vec![];
                for c in cols {
                    let ty = match Ty::parse(&c.ty) {
                        Some(t) => t,
                        None => {
                            let mut d = Diag::new("E0203", format!("unknown type `{}`", c.ty), c.ty_span).note("types: u32 u64 i64 f64 str bool");
                            if let Some(s) = closest(&c.ty, TYPES.iter().copied()) {
                                d = d.fix(c.ty_span, s, "MaybeIncorrect");
                            }
                            diags.push(d);
                            Ty::Unknown
                        }
                    };
                    if schema.iter().any(|x| x.0 == c.name) {
                        diags.push(Diag::new("E0208", format!("duplicate column `{}`", c.name), c.span));
                        continue;
                    }
                    schema.push((c.name.clone(), ty));
                }
                if env.contains_key(name) {
                    diags.push(Diag::new("E0202", format!("`{}` is already defined", name), *name_span));
                } else {
                    let plan = Plan::Scan { table: name.clone(), path: path.clone(), cols: schema.iter().map(|c| format!("{}:{}", c.0, c.1.name())).collect() };
                    env.insert(name.clone(), Val::Table { plan, schema });
                }
            }
            Stmt::Let { name, name_span, value } => {
                let v = eval(value, &env, &mut diags);
                if env.contains_key(name) {
                    diags.push(Diag::new("E0202", format!("`{}` is already defined", name), *name_span));
                } else {
                    env.insert(name.clone(), v);
                }
            }
            Stmt::Expr(e) => match eval(e, &env, &mut diags) {
                Val::Table { plan, .. } => plans.push(plan),
                Val::Grouped { .. } => diags.push(Diag::new("E0209", "a grouped table must be followed by `agg`", e.span)),
                _ => {}
            },
        }
    }
    (plans, diags)
}
