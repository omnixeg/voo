use crate::ast::{Expr, ExprKind};
use crate::plan::{AggSpec, Plan};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::path::Path;

#[derive(Clone, Debug)]
pub enum Col {
    U32(Vec<u32>),
    U64(Vec<u64>),
    I64(Vec<i64>),
    F64(Vec<f64>),
    Str(StrVec),
    Bool(Vec<bool>),
}

#[derive(Clone, Debug)]
pub struct Table {
    pub names: Vec<String>,
    pub cols: Vec<Col>,
    // One entry per column: None means no nulls, Some(mask) has true for valid rows. Null rows hold a default value in `cols`.
    pub valid: Vec<Option<Vec<bool>>>,
}

// A string column stored as one byte buffer plus offsets (offs has len + 1 entries). Bytes only ever come from &str pushes, cut at
// whole-string boundaries, so every slice is valid UTF-8.
#[derive(Clone, Debug, PartialEq)]
pub struct StrVec {
    data: Vec<u8>,
    offs: Vec<usize>,
}

impl Default for StrVec {
    fn default() -> Self {
        StrVec::new()
    }
}

impl StrVec {
    pub fn new() -> StrVec {
        StrVec { data: Vec::new(), offs: vec![0] }
    }
    pub fn from_strings(v: Vec<String>) -> StrVec {
        let mut o = StrVec { data: Vec::with_capacity(v.iter().map(|s| s.len()).sum()), offs: Vec::with_capacity(v.len() + 1) };
        o.offs.push(0);
        for s in &v {
            o.push(s);
        }
        o
    }
    pub fn len(&self) -> usize {
        self.offs.len() - 1
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn par_concat(parts: Vec<StrVec>) -> StrVec {
        let rows: usize = parts.iter().map(|p| p.len()).sum();
        let bytes: usize = parts.iter().map(|p| p.data.len()).sum();
        let mut data = vec![0u8; bytes];
        let mut offs = vec![0usize; rows + 1];
        offs[rows] = bytes;
        {
            let (mut d_rest, mut o_rest): (&mut [u8], &mut [usize]) = (data.as_mut_slice(), &mut offs[..rows]);
            let mut jobs = Vec::with_capacity(parts.len());
            let mut base = 0usize;
            for p in &parts {
                let (d, d2) = d_rest.split_at_mut(p.data.len());
                let (o, o2) = o_rest.split_at_mut(p.len());
                d_rest = d2;
                o_rest = o2;
                jobs.push((d, o, p, base));
                base += p.data.len();
            }
            std::thread::scope(|s| {
                for (d, o, p, base) in jobs {
                    s.spawn(move || {
                        d.copy_from_slice(&p.data);
                        for (dst, &src) in o.iter_mut().zip(&p.offs[..p.len()]) {
                            *dst = base + src;
                        }
                    });
                }
            });
        }
        StrVec { data, offs }
    }
    pub fn push(&mut self, s: &str) {
        self.data.extend_from_slice(s.as_bytes());
        self.offs.push(self.data.len());
    }
    pub fn get(&self, i: usize) -> &str {
        let (a, b) = (self.offs[i], self.offs[i + 1]);
        unsafe { std::str::from_utf8_unchecked(&self.data[a..b]) }
    }
    pub fn iter(&self) -> impl Iterator<Item = &str> + '_ {
        (0..self.len()).map(move |i| self.get(i))
    }
    pub fn extend(&mut self, o: StrVec) {
        let base = self.data.len();
        self.data.extend_from_slice(&o.data);
        self.offs.extend(o.offs[1..].iter().map(|x| x + base));
    }
    pub fn take(&self, idx: &[usize]) -> StrVec {
        let total: usize = idx.iter().map(|&i| self.offs[i + 1] - self.offs[i]).sum();
        let mut out = StrVec { data: Vec::with_capacity(total), offs: Vec::with_capacity(idx.len() + 1) };
        out.offs.push(0);
        for &i in idx {
            out.data.extend_from_slice(&self.data[self.offs[i]..self.offs[i + 1]]);
            out.offs.push(out.data.len());
        }
        out
    }
}

impl std::ops::Index<usize> for StrVec {
    type Output = str;
    fn index(&self, i: usize) -> &str {
        self.get(i)
    }
}

#[derive(Clone, Debug)]
enum V {
    I(i64),
    F(f64),
    S(String),
    B(bool),
    Null,
}

macro_rules! each {
    ($c:expr, $v:ident => $e:expr) => {
        match $c {
            Col::U32($v) => $e,
            Col::U64($v) => $e,
            Col::I64($v) => $e,
            Col::F64($v) => $e,
            Col::Str($v) => $e,
            Col::Bool($v) => $e,
        }
    };
}

impl Col {
    pub fn len(&self) -> usize {
        each!(self, v => v.len())
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    fn take(&self, idx: &[usize]) -> Col {
        match self {
            Col::U32(v) => Col::U32(idx.iter().map(|&i| v[i]).collect()),
            Col::U64(v) => Col::U64(idx.iter().map(|&i| v[i]).collect()),
            Col::I64(v) => Col::I64(idx.iter().map(|&i| v[i]).collect()),
            Col::F64(v) => Col::F64(idx.iter().map(|&i| v[i]).collect()),
            Col::Str(v) => Col::Str(v.take(idx)),
            Col::Bool(v) => Col::Bool(idx.iter().map(|&i| v[i]).collect()),
        }
    }
    fn fmt(&self, i: usize) -> String {
        each!(self, v => v[i].to_string())
    }
    fn cmp_at(&self, a: usize, b: usize) -> Ordering {
        match self {
            Col::U32(v) => v[a].cmp(&v[b]),
            Col::U64(v) => v[a].cmp(&v[b]),
            Col::I64(v) => v[a].cmp(&v[b]),
            Col::F64(v) => v[a].total_cmp(&v[b]),
            Col::Str(v) => v[a].cmp(&v[b]),
            Col::Bool(v) => v[a].cmp(&v[b]),
        }
    }
    fn value(&self, i: usize) -> V {
        match self {
            Col::U32(v) => V::I(v[i] as i64),
            Col::U64(v) => V::I(v[i] as i64),
            Col::I64(v) => V::I(v[i]),
            Col::F64(v) => V::F(v[i]),
            Col::Str(v) => V::S(v[i].to_string()),
            Col::Bool(v) => V::B(v[i]),
        }
    }
    fn as_f64(&self, i: usize) -> f64 {
        match self {
            Col::U32(v) => v[i] as f64,
            Col::U64(v) => v[i] as f64,
            Col::I64(v) => v[i] as f64,
            Col::F64(v) => v[i],
            _ => f64::NAN,
        }
    }
}

impl Table {
    pub fn rows(&self) -> usize {
        self.cols.first().map_or(0, |c| c.len())
    }
    fn idx(&self, n: &str) -> Result<usize, String> {
        self.names.iter().position(|x| x == n).ok_or_else(|| format!("no column `{}`", n))
    }
    fn take(&self, idx: &[usize]) -> Table {
        Table { names: self.names.clone(), cols: self.cols.iter().map(|c| c.take(idx)).collect(), valid: self.valid.iter().map(|v| take_valid(v, idx)).collect() }
    }
}

fn take_valid(v: &Option<Vec<bool>>, idx: &[usize]) -> Option<Vec<bool>> {
    let m = v.as_ref()?;
    let out: Vec<bool> = idx.iter().map(|&i| m[i]).collect();
    if out.iter().all(|&x| x) { None } else { Some(out) }
}

// ---- Vectorised expression evaluation. It only handles cases it can reproduce exactly; on anything else (strings,
// mixed-kind coalesce, any overflow or division by zero) it returns Err and the caller uses the row evaluator. ----
use std::borrow::Cow;
use std::ops::Range;

enum Nv<'a> {
    I(Cow<'a, [i64]>),
    F(Cow<'a, [f64]>),
    B(Cow<'a, [bool]>),
    CI(i64),
    CF(f64),
    CB(bool),
}

struct Vc<'a> {
    v: Nv<'a>,
    valid: Option<Cow<'a, [bool]>>,
}

fn vok(m: &Option<Cow<[bool]>>, i: usize) -> bool {
    m.as_ref().is_none_or(|m| m[i])
}

fn vand<'a>(a: &Option<Cow<'a, [bool]>>, b: &Option<Cow<'a, [bool]>>) -> Option<Cow<'a, [bool]>> {
    match (a, b) {
        (None, None) => None,
        (Some(x), None) | (None, Some(x)) => Some(x.clone()),
        (Some(x), Some(y)) => Some(Cow::Owned(x.iter().zip(y.iter()).map(|(&p, &q)| p && q).collect())),
    }
}

fn at_i(x: &Nv, i: usize) -> i64 {
    match x {
        Nv::I(v) => v[i],
        Nv::CI(c) => *c,
        _ => 0,
    }
}
fn at_f(x: &Nv, i: usize) -> f64 {
    match x {
        Nv::F(v) => v[i],
        Nv::CF(c) => *c,
        Nv::I(v) => v[i] as f64,
        Nv::CI(c) => *c as f64,
        _ => f64::NAN,
    }
}
fn at_b(x: &Nv, i: usize) -> bool {
    match x {
        Nv::B(v) => v[i],
        Nv::CB(c) => *c,
        _ => false,
    }
}
fn k_int(x: &Nv) -> bool {
    matches!(x, Nv::I(_) | Nv::CI(_))
}
fn k_flt(x: &Nv) -> bool {
    matches!(x, Nv::F(_) | Nv::CF(_))
}
fn k_num(x: &Nv) -> bool {
    k_int(x) || k_flt(x)
}
fn k_bool(x: &Nv) -> bool {
    matches!(x, Nv::B(_) | Nv::CB(_))
}

fn cmp_code(op: &str) -> Option<u8> {
    Some(match op {
        "<" => 0,
        "<=" => 1,
        ">" => 2,
        ">=" => 3,
        "==" => 4,
        "!=" => 5,
        _ => return None,
    })
}

fn cmp_ord(code: u8, o: Option<Ordering>) -> bool {
    match (code, o) {
        (0, Some(Ordering::Less)) => true,
        (1, Some(Ordering::Less | Ordering::Equal)) => true,
        (2, Some(Ordering::Greater)) => true,
        (3, Some(Ordering::Greater | Ordering::Equal)) => true,
        (4, Some(Ordering::Equal)) => true,
        (5, o) => o != Some(Ordering::Equal),
        _ => false,
    }
}

fn vx<'a>(e: &Expr, t: &'a Table, r: &Range<usize>) -> Result<Vc<'a>, ()> {
    let n = r.len();
    match &e.kind {
        ExprKind::Int(v) => Ok(Vc { v: Nv::CI(*v), valid: None }),
        ExprKind::Float(v) => Ok(Vc { v: Nv::CF(*v), valid: None }),
        ExprKind::Ident(name) => {
            if name == "true" {
                return Ok(Vc { v: Nv::CB(true), valid: None });
            }
            if name == "false" {
                return Ok(Vc { v: Nv::CB(false), valid: None });
            }
            let c = t.names.iter().position(|x| x == name).ok_or(())?;
            let valid = t.valid[c].as_ref().map(|m| Cow::Borrowed(&m[r.clone()]));
            let v = match &t.cols[c] {
                Col::U32(x) => Nv::I(Cow::Owned(x[r.clone()].iter().map(|&y| y as i64).collect())),
                Col::U64(x) => Nv::I(Cow::Owned(x[r.clone()].iter().map(|&y| y as i64).collect())),
                Col::I64(x) => Nv::I(Cow::Borrowed(&x[r.clone()])),
                Col::F64(x) => Nv::F(Cow::Borrowed(&x[r.clone()])),
                Col::Bool(x) => Nv::B(Cow::Borrowed(&x[r.clone()])),
                Col::Str(_) => return Err(()),
            };
            Ok(Vc { v, valid })
        }
        ExprKind::Unary { op, e: inner } => {
            let a = vx(inner, t, r)?;
            let valid = a.valid.clone();
            match *op {
                "not" if k_bool(&a.v) => {
                    let out: Vec<bool> = (0..n).map(|i| vok(&valid, i) && !at_b(&a.v, i)).collect();
                    Ok(Vc { v: Nv::B(Cow::Owned(out)), valid })
                }
                "-" if k_int(&a.v) => {
                    let mut out = Vec::with_capacity(n);
                    for i in 0..n {
                        out.push(if vok(&valid, i) { at_i(&a.v, i).checked_neg().ok_or(())? } else { 0 });
                    }
                    Ok(Vc { v: Nv::I(Cow::Owned(out)), valid })
                }
                "-" if k_flt(&a.v) => {
                    let out: Vec<f64> = (0..n).map(|i| if vok(&valid, i) { -at_f(&a.v, i) } else { 0.0 }).collect();
                    Ok(Vc { v: Nv::F(Cow::Owned(out)), valid })
                }
                _ => Err(()),
            }
        }
        ExprKind::Bin { op, l, r: rhs } => {
            let a = vx(l, t, r)?;
            let b = vx(rhs, t, r)?;
            if *op == "and" || *op == "or" {
                if !k_bool(&a.v) || !k_bool(&b.v) {
                    return Err(());
                }
                let dec = *op == "or";
                let mut out = Vec::with_capacity(n);
                let mut val = Vec::with_capacity(n);
                let mut allv = true;
                for i in 0..n {
                    let x = if vok(&a.valid, i) { Some(at_b(&a.v, i)) } else { None };
                    let y = if vok(&b.valid, i) { Some(at_b(&b.v, i)) } else { None };
                    let (v, ok) = if x == Some(dec) || y == Some(dec) {
                        (dec, true)
                    } else {
                        match (x, y) {
                            (Some(p), Some(q)) => (if dec { p || q } else { p && q }, true),
                            _ => (false, false),
                        }
                    };
                    allv &= ok;
                    out.push(v);
                    val.push(ok);
                }
                return Ok(Vc { v: Nv::B(Cow::Owned(out)), valid: if allv { None } else { Some(Cow::Owned(val)) } });
            }
            let valid = vand(&a.valid, &b.valid);
            if let Some(code) = cmp_code(op) {
                let out: Vec<bool> = if k_int(&a.v) && k_int(&b.v) {
                    (0..n).map(|i| vok(&valid, i) && cmp_ord(code, Some(at_i(&a.v, i).cmp(&at_i(&b.v, i))))).collect()
                } else if k_num(&a.v) && k_num(&b.v) {
                    (0..n).map(|i| vok(&valid, i) && cmp_ord(code, at_f(&a.v, i).partial_cmp(&at_f(&b.v, i)))).collect()
                } else if k_bool(&a.v) && k_bool(&b.v) {
                    (0..n).map(|i| vok(&valid, i) && cmp_ord(code, Some(at_b(&a.v, i).cmp(&at_b(&b.v, i))))).collect()
                } else {
                    return Err(());
                };
                return Ok(Vc { v: Nv::B(Cow::Owned(out)), valid });
            }
            let aop = match *op {
                "+" => 0u8,
                "-" => 1,
                "*" => 2,
                "/" => 3,
                _ => return Err(()),
            };
            if k_int(&a.v) && k_int(&b.v) {
                let mut out = Vec::with_capacity(n);
                for i in 0..n {
                    if !vok(&valid, i) {
                        out.push(0);
                        continue;
                    }
                    let (x, y) = (at_i(&a.v, i), at_i(&b.v, i));
                    let z = match aop {
                        0 => x.checked_add(y),
                        1 => x.checked_sub(y),
                        2 => x.checked_mul(y),
                        _ => {
                            if y == 0 {
                                None
                            } else {
                                x.checked_div(y)
                            }
                        }
                    };
                    out.push(z.ok_or(())?);
                }
                return Ok(Vc { v: Nv::I(Cow::Owned(out)), valid });
            }
            if k_num(&a.v) && k_num(&b.v) {
                let out: Vec<f64> = (0..n)
                    .map(|i| {
                        if !vok(&valid, i) {
                            return 0.0;
                        }
                        let (x, y) = (at_f(&a.v, i), at_f(&b.v, i));
                        match aop {
                            0 => x + y,
                            1 => x - y,
                            2 => x * y,
                            _ => x / y,
                        }
                    })
                    .collect();
                return Ok(Vc { v: Nv::F(Cow::Owned(out)), valid });
            }
            Err(())
        }
        ExprKind::Call { name, args, .. } => match (name.as_str(), args.len()) {
            ("is_null", 1) if args[0].name.is_none() => {
                let a = vx(&args[0].value, t, r)?;
                let out: Vec<bool> = (0..n).map(|i| !vok(&a.valid, i)).collect();
                Ok(Vc { v: Nv::B(Cow::Owned(out)), valid: None })
            }
            ("coalesce", 2) if args.iter().all(|x| x.name.is_none()) => {
                let a = vx(&args[0].value, t, r)?;
                let b = vx(&args[1].value, t, r)?;
                let v = if k_int(&a.v) && k_int(&b.v) {
                    Nv::I(Cow::Owned((0..n).map(|i| if vok(&a.valid, i) { at_i(&a.v, i) } else if vok(&b.valid, i) { at_i(&b.v, i) } else { 0 }).collect()))
                } else if k_flt(&a.v) && k_flt(&b.v) {
                    Nv::F(Cow::Owned((0..n).map(|i| if vok(&a.valid, i) { at_f(&a.v, i) } else if vok(&b.valid, i) { at_f(&b.v, i) } else { 0.0 }).collect()))
                } else if k_bool(&a.v) && k_bool(&b.v) {
                    Nv::B(Cow::Owned((0..n).map(|i| if vok(&a.valid, i) { at_b(&a.v, i) } else if vok(&b.valid, i) { at_b(&b.v, i) } else { false }).collect()))
                } else {
                    return Err(());
                };
                let valid = if a.valid.is_none() {
                    None
                } else {
                    let m: Vec<bool> = (0..n).map(|i| vok(&a.valid, i) || vok(&b.valid, i)).collect();
                    if m.iter().all(|&x| x) { None } else { Some(Cow::Owned(m)) }
                };
                Ok(Vc { v, valid })
            }
            _ => Err(()),
        },
        _ => Err(()),
    }
}

fn filter_keep_vec(expr: &Expr, t: &Table, r: &Range<usize>) -> Option<Vec<usize>> {
    if std::env::var_os("VOO_NO_VEC").is_some() {
        return None;
    }
    let vc = vx(expr, t, r).ok()?;
    match &vc.v {
        Nv::B(b) => Some((0..r.len()).filter(|&i| vok(&vc.valid, i) && b[i]).map(|i| r.start + i).collect()),
        Nv::CB(c) => Some(if *c { (0..r.len()).filter(|&i| vok(&vc.valid, i)).map(|i| r.start + i).collect() } else { vec![] }),
        _ => None,
    }
}

fn vec_chunk() -> usize {
    std::env::var("VOO_VEC_CHUNK").ok().and_then(|s| s.parse::<usize>().ok()).unwrap_or(65536).max(1)
}

fn mutate_col_vec(t: &Table, ty: &str, e: &Expr) -> Option<(Col, Option<Vec<bool>>)> {
    if std::env::var_os("VOO_NO_VEC").is_some() {
        return None;
    }
    let n = t.rows();
    let chunk = vec_chunk();
    let (mut vi, mut vf, mut vb): (Vec<i64>, Vec<f64>, Vec<bool>) = (vec![], vec![], vec![]);
    let mut valid: Vec<bool> = Vec::with_capacity(n);
    let mut any_null = false;
    let mut s = 0;
    while s < n {
        let r = s..(s + chunk).min(n);
        let len = r.len();
        let vc = vx(e, t, &r).ok()?;
        match (ty, &vc.v) {
            ("i64", Nv::I(x)) => vi.extend_from_slice(x),
            ("i64", Nv::CI(c)) => vi.extend(std::iter::repeat_n(*c, len)),
            ("f64", Nv::F(x)) => vf.extend_from_slice(x),
            ("f64", Nv::CF(c)) => vf.extend(std::iter::repeat_n(*c, len)),
            ("f64", Nv::I(x)) => vf.extend(x.iter().map(|&y| y as f64)),
            ("f64", Nv::CI(c)) => vf.extend(std::iter::repeat_n(*c as f64, len)),
            ("bool", Nv::B(x)) => vb.extend_from_slice(x),
            ("bool", Nv::CB(c)) => vb.extend(std::iter::repeat_n(*c, len)),
            _ => return None,
        }
        match &vc.valid {
            Some(m) => {
                any_null |= m.iter().any(|&b| !b);
                valid.extend_from_slice(m);
            }
            None => valid.extend(std::iter::repeat_n(true, len)),
        }
        s = r.end;
    }
    if any_null {
        // Null rows hold a default value, as in the row evaluator.
        for (i, ok) in valid.iter().enumerate() {
            if !ok {
                match ty {
                    "i64" => vi[i] = 0,
                    "f64" => vf[i] = 0.0,
                    _ => vb[i] = false,
                }
            }
        }
    }
    let col = match ty {
        "i64" => Col::I64(vi),
        "f64" => Col::F64(vf),
        "bool" => Col::Bool(vb),
        _ => return None,
    };
    Some((col, if any_null { Some(valid) } else { None }))
}

fn mutate_col(t: &Table, ty: &str, e: &Expr) -> Result<(Col, Option<Vec<bool>>), String> {
    if let Some(r) = mutate_col_vec(t, ty, e) {
        return Ok(r);
    }
    mutate_col_rows(t, ty, e)
}

fn mutate_col_rows(t: &Table, ty: &str, e: &Expr) -> Result<(Col, Option<Vec<bool>>), String> {
    let n = t.rows();
    let mut valid = vec![true; n];
    let mut any_null = false;
    let col = match ty {
        "f64" => {
            let mut v = Vec::with_capacity(n);
            for (i, ok) in valid.iter_mut().enumerate() {
                match eval(e, t, i)? {
                    V::Null => {
                        *ok = false;
                        any_null = true;
                        v.push(0.0);
                    }
                    x => v.push(vf(&x)),
                }
            }
            Col::F64(v)
        }
        "i64" => {
            let mut v = Vec::with_capacity(n);
            for (i, ok) in valid.iter_mut().enumerate() {
                match eval(e, t, i)? {
                    V::Null => {
                        *ok = false;
                        any_null = true;
                        v.push(0);
                    }
                    V::I(x) => v.push(x),
                    _ => return Err("computed column is not an integer".into()),
                }
            }
            Col::I64(v)
        }
        "bool" => {
            let mut v = Vec::with_capacity(n);
            for (i, ok) in valid.iter_mut().enumerate() {
                match eval(e, t, i)? {
                    V::Null => {
                        *ok = false;
                        any_null = true;
                        v.push(false);
                    }
                    V::B(x) => v.push(x),
                    _ => return Err("computed column is not a bool".into()),
                }
            }
            Col::Bool(v)
        }
        "str" => {
            let mut v = Vec::with_capacity(n);
            for (i, ok) in valid.iter_mut().enumerate() {
                match eval(e, t, i)? {
                    V::Null => {
                        *ok = false;
                        any_null = true;
                        v.push(String::new());
                    }
                    V::S(x) => v.push(x),
                    _ => return Err("computed column is not a string".into()),
                }
            }
            Col::Str(StrVec::from_strings(v))
        }
        _ => return Err(format!("unsupported computed column type `{}`", ty)),
    };
    Ok((col, if any_null { Some(valid) } else { None }))
}

fn vf(v: &V) -> f64 {
    match v {
        V::I(x) => *x as f64,
        V::F(x) => *x,
        _ => f64::NAN,
    }
}

fn vcmp(a: &V, b: &V) -> Option<Ordering> {
    match (a, b) {
        (V::I(x), V::I(y)) => Some(x.cmp(y)),
        (V::S(x), V::S(y)) => Some(x.cmp(y)),
        (V::B(x), V::B(y)) => Some(x.cmp(y)),
        _ => vf(a).partial_cmp(&vf(b)),
    }
}

fn eval(e: &Expr, t: &Table, i: usize) -> Result<V, String> {
    match &e.kind {
        ExprKind::Int(v) => Ok(V::I(*v)),
        ExprKind::Float(v) => Ok(V::F(*v)),
        ExprKind::Str(s) => Ok(V::S(s.clone())),
        ExprKind::Ident(n) => {
            if n == "true" {
                return Ok(V::B(true));
            }
            if n == "false" {
                return Ok(V::B(false));
            }
            let c = t.idx(n)?;
            if t.valid[c].as_ref().is_some_and(|m| !m[i]) {
                return Ok(V::Null);
            }
            Ok(t.cols[c].value(i))
        }
        ExprKind::Unary { op, e: inner } => match (*op, eval(inner, t, i)?) {
            (_, V::Null) => Ok(V::Null),
            ("not", V::B(b)) => Ok(V::B(!b)),
            ("-", V::I(x)) => x.checked_neg().map(V::I).ok_or_else(|| "integer overflow".to_string()),
            ("-", V::F(x)) => Ok(V::F(-x)),
            _ => Err("invalid unary operand".into()),
        },
        ExprKind::Bin { op, l, r } => {
            if *op == "and" || *op == "or" {
                // Three-valued logic: false decides `and`, true decides `or`, otherwise null wins over the other operand.
                let a = match eval(l, t, i)? {
                    V::B(a) => Some(a),
                    V::Null => None,
                    _ => return Err("expected bool".into()),
                };
                let decided = Some(*op == "or");
                if a == decided {
                    return Ok(V::B(*op == "or"));
                }
                let b = match eval(r, t, i)? {
                    V::B(b) => Some(b),
                    V::Null => None,
                    _ => return Err("expected bool".into()),
                };
                if b == decided {
                    return Ok(V::B(*op == "or"));
                }
                return Ok(match (a, b) {
                    (Some(x), Some(y)) => V::B(if *op == "and" { x && y } else { x || y }),
                    _ => V::Null,
                });
            }
            let a = eval(l, t, i)?;
            let b = eval(r, t, i)?;
            if matches!(a, V::Null) || matches!(b, V::Null) {
                return Ok(V::Null);
            }
            if matches!(*op, "<" | "<=" | ">" | ">=" | "==" | "!=") {
                let o = vcmp(&a, &b);
                let res = match (*op, o) {
                    ("<", Some(Ordering::Less)) => true,
                    ("<=", Some(Ordering::Less | Ordering::Equal)) => true,
                    (">", Some(Ordering::Greater)) => true,
                    (">=", Some(Ordering::Greater | Ordering::Equal)) => true,
                    ("==", Some(Ordering::Equal)) => true,
                    ("!=", o) => o != Some(Ordering::Equal),
                    _ => false,
                };
                return Ok(V::B(res));
            }
            match (&a, &b) {
                (V::I(x), V::I(y)) => {
                    let r = match *op {
                        "+" => x.checked_add(*y),
                        "-" => x.checked_sub(*y),
                        "*" => x.checked_mul(*y),
                        _ => {
                            if *y == 0 {
                                return Err("division by zero".into());
                            }
                            x.checked_div(*y)
                        }
                    };
                    r.map(V::I).ok_or_else(|| "integer overflow".to_string())
                }
                _ => {
                    let (x, y) = (vf(&a), vf(&b));
                    Ok(V::F(match *op {
                        "+" => x + y,
                        "-" => x - y,
                        "*" => x * y,
                        _ => x / y,
                    }))
                }
            }
        }
        ExprKind::Call { name, args, .. } => match (name.as_str(), args.len()) {
            ("is_null", 1) => Ok(V::B(matches!(eval(&args[0].value, t, i)?, V::Null))),
            ("coalesce", 2) => match eval(&args[0].value, t, i)? {
                V::Null => eval(&args[1].value, t, i),
                v => Ok(v),
            },
            ("len" | "upper" | "lower" | "trim", 1) => match eval(&args[0].value, t, i)? {
                V::Null => Ok(V::Null),
                V::S(s) => Ok(match name.as_str() {
                    "len" => V::I(s.chars().count() as i64),
                    "upper" => V::S(s.to_uppercase()),
                    "lower" => V::S(s.to_lowercase()),
                    _ => V::S(s.trim().to_string()),
                }),
                _ => Err("expected a string argument".into()),
            },
            ("contains" | "starts_with" | "ends_with", 2) => match (eval(&args[0].value, t, i)?, eval(&args[1].value, t, i)?) {
                (V::Null, _) | (_, V::Null) => Ok(V::Null),
                (V::S(x), V::S(y)) => Ok(V::B(match name.as_str() {
                    "contains" => x.contains(y.as_str()),
                    "starts_with" => x.starts_with(y.as_str()),
                    _ => x.ends_with(y.as_str()),
                })),
                _ => Err("expected string arguments".into()),
            },
            _ => Err(format!("function `{}` is not executable in an expression", name)),
        },
        _ => Err("expression kind not executable".into()),
    }
}

type Chunk = (Vec<Builder>, Vec<Vec<usize>>);

enum Builder {
    U32(Vec<u32>),
    U64(Vec<u64>),
    I64(Vec<i64>),
    F64(Vec<f64>),
    Bool(Vec<bool>),
    Str(StrVec),
}

impl Builder {
    fn new(ty: &str) -> Result<Builder, String> {
        Ok(match ty {
            "u32" => Builder::U32(vec![]),
            "u64" => Builder::U64(vec![]),
            "i64" => Builder::I64(vec![]),
            "f64" => Builder::F64(vec![]),
            "bool" => Builder::Bool(vec![]),
            "str" => Builder::Str(StrVec::new()),
            other => return Err(format!("unsupported column type `{}`", other)),
        })
    }
    fn push(&mut self, s: &str) -> Result<(), String> {
        match self {
            Builder::U32(v) => v.push(s.trim().parse::<u32>().map_err(|e| e.to_string())?),
            Builder::U64(v) => v.push(s.trim().parse::<u64>().map_err(|e| e.to_string())?),
            Builder::I64(v) => v.push(s.trim().parse::<i64>().map_err(|e| e.to_string())?),
            Builder::F64(v) => v.push(s.trim().parse::<f64>().map_err(|e| e.to_string())?),
            Builder::Bool(v) => v.push(s.trim().parse::<bool>().map_err(|e| e.to_string())?),
            Builder::Str(v) => v.push(s),
        }
        Ok(())
    }
    fn len(&self) -> usize {
        match self {
            Builder::U32(v) => v.len(),
            Builder::U64(v) => v.len(),
            Builder::I64(v) => v.len(),
            Builder::F64(v) => v.len(),
            Builder::Bool(v) => v.len(),
            Builder::Str(v) => v.len(),
        }
    }
    fn nullable(&self) -> bool {
        !matches!(self, Builder::Str(_))
    }
    fn push_default(&mut self) {
        match self {
            Builder::U32(v) => v.push(0),
            Builder::U64(v) => v.push(0),
            Builder::I64(v) => v.push(0),
            Builder::F64(v) => v.push(0.0),
            Builder::Bool(v) => v.push(false),
            Builder::Str(v) => v.push(""),
        }
    }
    fn finish(self) -> Col {
        match self {
            Builder::U32(v) => Col::U32(v),
            Builder::U64(v) => Col::U64(v),
            Builder::I64(v) => Col::I64(v),
            Builder::F64(v) => Col::F64(v),
            Builder::Bool(v) => Col::Bool(v),
            Builder::Str(v) => Col::Str(v),
        }
    }
}

fn split_rows(n: usize, k: usize) -> Vec<std::ops::Range<usize>> {
    let k = k.clamp(1, n.max(1));
    let chunk = n.div_ceil(k).max(1);
    let mut v: Vec<_> = (0..n).step_by(chunk).map(|s| s..(s + chunk).min(n)).collect();
    if v.is_empty() {
        v.push(0..0);
    }
    v
}

fn threads_for(len: usize) -> usize {
    if let Some(n) = std::env::var("VOO_THREADS").ok().and_then(|s| s.parse::<usize>().ok()) {
        return n.max(1);
    }
    if cfg!(target_arch = "wasm32") || len < (1 << 20) {
        return 1;
    }
    std::thread::available_parallelism().map_or(1, |n| n.get()).min(16)
}

// Splits at record boundaries, meaning newlines outside quoted fields, so every range starts at the beginning of a
// record. Quote parity (each `"` toggles; a doubled `""` toggles twice) says whether a position is inside a quoted field.
fn split_ranges(body: &str, n: usize) -> Vec<std::ops::Range<usize>> {
    let b = body.as_bytes();
    let has_quote = b.contains(&b'"');
    let mut cuts = vec![0usize];
    let (mut counted, mut quotes) = (0usize, 0usize);
    for i in 1..n {
        let last = *cuts.last().unwrap();
        let start = (b.len() / n * i).max(last);
        if has_quote && start > counted {
            quotes += b[counted..start].iter().filter(|&&c| c == b'"').count();
            counted = start;
        }
        let mut in_q = quotes % 2 == 1;
        for (p, &c) in b[start..].iter().enumerate() {
            if c == b'"' {
                in_q = !in_q;
            } else if c == b'\n' && !in_q {
                let cut = start + p + 1;
                if cut > last && cut < b.len() {
                    cuts.push(cut);
                }
                break;
            }
        }
    }
    cuts.push(b.len());
    cuts.windows(2).map(|w| w[0]..w[1]).collect()
}

// RFC 4180 style: a field starting with `"` is quoted and `""` is a literal quote. A quoted field may contain newlines;
// the loader hands this function whole records (see Recs).
fn split_quoted(line: &str) -> Result<Vec<String>, String> {
    let mut out = vec![];
    let mut cur = String::new();
    let (mut in_q, mut at_start) = (false, true);
    let mut it = line.chars().peekable();
    while let Some(c) = it.next() {
        if in_q {
            if c == '"' {
                if it.peek() == Some(&'"') {
                    cur.push('"');
                    it.next();
                } else {
                    in_q = false;
                    if !matches!(it.peek(), None | Some(',')) {
                        return Err("text after a closing quote".into());
                    }
                }
            } else {
                cur.push(c);
            }
        } else if c == ',' {
            out.push(std::mem::take(&mut cur));
            at_start = true;
            continue;
        } else if c == '"' {
            if !at_start {
                return Err("quote inside an unquoted field".into());
            }
            in_q = true;
        } else {
            cur.push(c);
        }
        at_start = false;
    }
    if in_q {
        return Err("unterminated quoted field".into());
    }
    out.push(cur);
    Ok(out)
}

// Iterates CSV records: a newline ends a record unless it is inside a quoted field. Yields the physical line index where
// each record starts, so error rows match the file's line numbers.
struct Recs<'a> {
    t: &'a str,
    pos: usize,
    line: usize,
}

impl<'a> Iterator for Recs<'a> {
    type Item = (usize, &'a str);
    fn next(&mut self) -> Option<Self::Item> {
        let t = self.t;
        let b = t.as_bytes();
        if self.pos >= b.len() {
            return None;
        }
        let start = self.pos;
        let (mut open, mut inner_nl, mut end) = (false, 0usize, b.len());
        for (p, &c) in b[start..].iter().enumerate() {
            if c == b'"' {
                open = !open;
            } else if c == b'\n' {
                if open {
                    inner_nl += 1;
                } else {
                    end = start + p;
                    break;
                }
            }
        }
        let terminated = end < b.len();
        self.pos = if terminated { end + 1 } else { b.len() };
        let ln = self.line;
        self.line += 1 + inner_nl;
        let rec = &t[start..end];
        Some((ln, if terminated { rec.strip_suffix('\r').unwrap_or(rec) } else { rec }))
    }
}

fn parse_chunk(text: &str, slot: &[Vec<usize>], specs: &[(String, String)], ncols: usize, line_base: usize) -> Result<Chunk, String> {
    let mut builders: Vec<Builder> = specs.iter().map(|(_, ty)| Builder::new(ty)).collect::<Result<_, _>>()?;
    let mut nulls: Vec<Vec<usize>> = vec![vec![]; specs.len()];
    let mut one = |ln: usize, line: &str| -> Result<(), String> {
        if line.is_empty() {
            return Ok(());
        }
        let row = line_base + ln + 2;
        let quoted = if line.contains('"') { Some(split_quoted(line).map_err(|e| format!("row {}: {}", row, e))?) } else { None };
        let mut feed = |j: usize, f: &str| -> Result<(), String> {
            if let Some(ks) = slot.get(j) {
                for &k in ks {
                    if f.trim().is_empty() && builders[k].nullable() {
                        nulls[k].push(builders[k].len());
                        builders[k].push_default();
                    } else {
                        builders[k].push(f).map_err(|e| format!("column `{}` row {}: {:?}: {}", specs[k].0, row, f, e))?;
                    }
                }
            }
            Ok(())
        };
        let mut cnt = 0;
        match &quoted {
            Some(v) => {
                for (j, f) in v.iter().enumerate() {
                    cnt += 1;
                    feed(j, f)?;
                }
            }
            None => {
                for (j, f) in line.split(',').enumerate() {
                    cnt += 1;
                    feed(j, f)?;
                }
            }
        }
        if cnt != ncols {
            return Err(format!("row has {} fields, header has {}", cnt, ncols));
        }
        Ok(())
    };
    if text.as_bytes().contains(&b'"') {
        let recs = Recs { t: text, pos: 0, line: 0 };
        for (ln, rec) in recs {
            one(ln, rec)?;
        }
    } else {
        for (ln, line) in text.lines().enumerate() {
            one(ln, line)?;
        }
    }
    Ok((builders, nulls))
}

#[cfg(feature = "parquet")]
#[path = "pq.rs"]
mod pq;

#[cfg(feature = "parquet")]
fn load_parquet(full: &Path, cols: &[String]) -> Result<Table, String> {
    pq::load(full, cols)
}

#[cfg(not(feature = "parquet"))]
fn load_parquet(full: &Path, _cols: &[String]) -> Result<Table, String> {
    Err(format!("{}: Parquet input needs a build with `--features parquet`", full.display()))
}

fn filter_keep(expr: &Expr, t: &Table) -> Result<Vec<usize>, String> {
    let n = t.rows();
    let ranges = split_rows(n, threads_for(n.saturating_mul(16)));
    let eval_range = |r: std::ops::Range<usize>| -> Result<Vec<usize>, String> {
        if let Some(k) = filter_keep_vec(expr, t, &r) {
            return Ok(k);
        }
        let mut keep = vec![];
        for i in r {
            match eval(expr, t, i)? {
                V::B(true) => keep.push(i),
                V::B(false) | V::Null => {}
                _ => return Err("filter predicate is not bool".into()),
            }
        }
        Ok(keep)
    };
    // Chunks are in row order, so the first Err found while concatenating is the one a single-threaded run would hit.
    let parts: Vec<Result<Vec<usize>, String>> = if ranges.len() == 1 {
        vec![eval_range(ranges[0].clone())]
    } else {
        std::thread::scope(|s| {
            let hs: Vec<_> = ranges
                .iter()
                .map(|r| {
                    let r = r.clone();
                    let f = &eval_range;
                    s.spawn(move || f(r))
                })
                .collect();
            hs.into_iter().map(|h| h.join().unwrap_or_else(|_| Err("filter thread panicked".to_string()))).collect()
        })
    };
    let mut keep = Vec::new();
    for p in parts {
        keep.extend(p?);
    }
    Ok(keep)
}

#[cfg(feature = "parquet")]
fn pq_skip_filter(input: &Plan, expr: &Expr, base: &Path) -> Option<Result<Table, String>> {
    if mem_mode() {
        return None;
    }
    std::env::var_os("VOO_PQ_SKIP")?;
    let Plan::Scan { path, cols, .. } = input else { return None };
    if !path.to_ascii_lowercase().ends_with(".parquet") {
        return None;
    }
    let conds = pq::conds(expr)?;
    if conds.is_empty() {
        return None;
    }
    let full = if Path::new(path).is_absolute() { Path::new(path).to_path_buf() } else { base.join(path) };
    Some(pq::load_skip(&full, cols, &conds).and_then(|t| {
        let keep = filter_keep(expr, &t)?;
        Ok(t.take(&keep))
    }))
}

#[cfg(not(feature = "parquet"))]
fn pq_skip_filter(_input: &Plan, _expr: &Expr, _base: &Path) -> Option<Result<Table, String>> {
    None
}

// Opt-in (VOO_LAZY_VALIDATE=1): for a filter directly over a CSV scan, parse only the filter's columns first, evaluate it,
// then parse the remaining columns for the kept rows only. Values in the other columns of rejected rows are never parsed, so a
// malformed value there no longer fails the load. Field counts are still checked for every row. Any error in the second step
// falls back to the strict path, so its message is the strict one.
fn lazy_filter(input: &Plan, expr: &Expr, base: &Path) -> Option<Result<Table, String>> {
    std::env::var_os("VOO_LAZY_VALIDATE")?;
    let Plan::Scan { path, cols, .. } = input else { return None };
    if path.to_ascii_lowercase().ends_with(".parquet") {
        return None;
    }
    let mut ids: HashSet<String> = HashSet::new();
    idents(expr, &mut ids);
    let (fc, rest): (Vec<String>, Vec<String>) = cols.iter().cloned().partition(|c| ids.contains(c.split(':').next().unwrap_or("")));
    if fc.is_empty() || rest.is_empty() {
        return None;
    }
    Some(lazy_filter_run(base, path, cols, &fc, &rest, expr))
}

fn lazy_filter_run(base: &Path, path: &str, cols: &[String], fc: &[String], rest: &[String], expr: &Expr) -> Result<Table, String> {
    let strict = || -> Result<Table, String> {
        let t = load(base, path, cols)?;
        let keep = filter_keep(expr, &t)?;
        Ok(t.take(&keep))
    };
    let full = if Path::new(path).is_absolute() { Path::new(path).to_path_buf() } else { base.join(path) };
    let text = read_text(&full)?;
    let tf = load_text(&text, &full, fc)?;
    let keep = filter_keep(expr, &tf)?;
    let hdr_end = text.find('\n').map_or(text.len(), |i| i + 1);
    let body = &text[hdr_end..];
    let mut sub = String::from(&text[..hdr_end]);
    if !sub.ends_with('\n') {
        sub.push('\n');
    }
    let (mut ord, mut ki) = (0usize, 0usize);
    let mut emit = |rec: &str| -> bool {
        if rec.is_empty() {
            return true;
        }
        if keep[ki] == ord {
            sub.push_str(rec);
            sub.push('\n');
            ki += 1;
        }
        ord += 1;
        ki < keep.len()
    };
    if !keep.is_empty() {
        if body.as_bytes().contains(&b'"') {
            for (_, rec) in (Recs { t: body, pos: 0, line: 0 }) {
                if !emit(rec) {
                    break;
                }
            }
        } else {
            for line in body.lines() {
                if !emit(line) {
                    break;
                }
            }
        }
    }
    let tr = match load_text(&sub, &full, rest) {
        Ok(x) => x,
        Err(_) => return strict(),
    };
    if tr.rows() != keep.len() {
        return strict();
    }
    let (mut names, mut out_cols, mut valid) = (vec![], vec![], vec![]);
    for c in cols {
        let n = c.split(':').next().unwrap_or("");
        if let Some(i) = tf.names.iter().position(|x| x == n) {
            names.push(tf.names[i].clone());
            out_cols.push(tf.cols[i].take(&keep));
            valid.push(take_valid(&tf.valid[i], &keep));
        } else if let Some(i) = tr.names.iter().position(|x| x == n) {
            names.push(tr.names[i].clone());
            out_cols.push(tr.cols[i].clone());
            valid.push(tr.valid[i].clone());
        } else {
            return strict();
        }
    }
    Ok(Table { names, cols: out_cols, valid })
}

// Reads a text file. Large files on Unix are read by several threads (each pread()s its own slice of one buffer) and validated
// as UTF-8 piece by piece at newline boundaries: '\n' never occurs inside a multi-byte sequence, so the pieces are all valid
// exactly when the whole buffer is. Any failure (including invalid UTF-8) falls back to read_to_string, so errors are unchanged.
// In-memory files: while a MemGuard is alive on this thread, every file read is served from the map (keyed by the path as the
// program writes it, joined to an empty base) and the disk is never consulted, so a missing file is an error, not a fallback.
thread_local! {
    static MEM_FILES: std::cell::RefCell<Option<std::rc::Rc<HashMap<String, String>>>> = const { std::cell::RefCell::new(None) };
}

pub struct MemGuard;

impl Drop for MemGuard {
    fn drop(&mut self) {
        MEM_FILES.with(|m| *m.borrow_mut() = None);
    }
}

pub fn use_memory_files(files: std::rc::Rc<HashMap<String, String>>) -> MemGuard {
    MEM_FILES.with(|m| *m.borrow_mut() = Some(files));
    MemGuard
}

fn mem_mode() -> bool {
    MEM_FILES.with(|m| m.borrow().is_some())
}

fn mem_file(full: &Path) -> Option<Result<String, String>> {
    MEM_FILES.with(|m| {
        m.borrow().as_ref().map(|files| files.get(full.to_str().unwrap_or("")).cloned().ok_or_else(|| format!("cannot read {}: not among the provided files", full.display())))
    })
}

fn read_text(full: &Path) -> Result<String, String> {
    if let Some(r) = mem_file(full) {
        return r;
    }
    #[cfg(unix)]
    if let Some(s) = read_text_par(full) {
        return Ok(s);
    }
    std::fs::read_to_string(full).map_err(|e| format!("cannot read {}: {}", full.display(), e))
}

#[cfg(unix)]
fn read_text_par(full: &Path) -> Option<String> {
    use std::os::unix::fs::FileExt;
    let f = std::fs::File::open(full).ok()?;
    let len = f.metadata().ok()?.len() as usize;
    if len < (1 << 20) {
        return None;
    }
    let n = threads_for(len);
    if n <= 1 {
        return None;
    }
    let mut b = vec![0u8; len];
    let step = len.div_ceil(n);
    let read_ok = std::thread::scope(|s| {
        let hs: Vec<_> = b
            .chunks_mut(step)
            .enumerate()
            .map(|(k, ch)| {
                let f = &f;
                s.spawn(move || f.read_exact_at(ch, (k * step) as u64).is_ok())
            })
            .collect();
        hs.into_iter().all(|h| h.join().unwrap_or(false))
    });
    if !read_ok {
        return None;
    }
    let mut cuts = vec![0usize];
    for i in 1..n {
        let start = (len / n * i).max(*cuts.last().unwrap());
        if let Some(q) = b[start..].iter().position(|&c| c == b'\n') {
            let c = start + q + 1;
            if c > *cuts.last().unwrap() && c < len {
                cuts.push(c);
            }
        }
    }
    cuts.push(len);
    let pieces: Vec<&[u8]> = cuts.windows(2).map(|w| &b[w[0]..w[1]]).collect();
    let valid = std::thread::scope(|s| {
        let hs: Vec<_> = pieces.iter().map(|&sl| s.spawn(move || std::str::from_utf8(sl).is_ok())).collect();
        hs.into_iter().all(|h| h.join().unwrap_or(false))
    });
    if !valid {
        return None;
    }
    // SAFETY: every newline-delimited piece was validated, and the pieces cover the whole buffer.
    Some(unsafe { String::from_utf8_unchecked(b) })
}

fn load(base: &Path, path: &str, cols: &[String]) -> Result<Table, String> {
    let full = if Path::new(path).is_absolute() { Path::new(path).to_path_buf() } else { base.join(path) };
    if full.extension().is_some_and(|e| e.eq_ignore_ascii_case("parquet")) {
        if mem_mode() {
            return Err("Parquet input is not available for in-memory files".into());
        }
        return load_parquet(&full, cols);
    }
    let text = read_text(&full)?;
    load_text(&text, &full, cols)
}

fn par_concat<T: Copy + Default + Send + Sync>(parts: Vec<Vec<T>>) -> Vec<T> {
    let total: usize = parts.iter().map(|p| p.len()).sum();
    let mut out = vec![T::default(); total];
    let mut rest = out.as_mut_slice();
    let mut jobs = Vec::with_capacity(parts.len());
    for p in &parts {
        let (dst, r) = rest.split_at_mut(p.len());
        rest = r;
        jobs.push((dst, p));
    }
    std::thread::scope(|s| {
        for (dst, p) in jobs {
            s.spawn(move || dst.copy_from_slice(p));
        }
    });
    out
}

macro_rules! unwrap_b {
    ($bs:expr, $variant:ident) => {
        $bs.into_iter()
            .map(|b| match b {
                Builder::$variant(v) => v,
                _ => unreachable!("builders of one column always have the same type"),
            })
            .collect()
    };
}

fn merge_builders(bs: Vec<Builder>) -> Builder {
    match &bs[0] {
        Builder::U32(_) => Builder::U32(par_concat(unwrap_b!(bs, U32))),
        Builder::U64(_) => Builder::U64(par_concat(unwrap_b!(bs, U64))),
        Builder::I64(_) => Builder::I64(par_concat(unwrap_b!(bs, I64))),
        Builder::F64(_) => Builder::F64(par_concat(unwrap_b!(bs, F64))),
        Builder::Bool(_) => Builder::Bool(par_concat(unwrap_b!(bs, Bool))),
        Builder::Str(_) => Builder::Str(StrVec::par_concat(unwrap_b!(bs, Str))),
    }
}

fn load_text(text: &str, full: &Path, cols: &[String]) -> Result<Table, String> {
    let hdr_end = text.find('\n').map_or(text.len(), |i| i + 1);
    let header = text.lines().next().ok_or_else(|| format!("{} is empty", full.display()))?;
    if header.contains('"') {
        return Err("quoted CSV fields are not supported".into());
    }
    let hnames: Vec<&str> = header.split(',').map(str::trim).collect();
    let specs: Vec<(String, String)> = cols.iter().filter_map(|c| c.split_once(':').map(|(a, b)| (a.to_string(), b.to_string()))).collect();
    let pos: Vec<usize> = specs
        .iter()
        .map(|(n, _)| hnames.iter().position(|h| h == n).ok_or_else(|| format!("column `{}` missing in {}", n, full.display())))
        .collect::<Result<_, _>>()?;
    let mut slot: Vec<Vec<usize>> = vec![vec![]; hnames.len()];
    for (k, &p) in pos.iter().enumerate() {
        slot[p].push(k);
    }
    let body = &text[hdr_end..];
    let ranges = split_ranges(body, threads_for(body.len()));
    let (slot_r, specs_r, nc) = (&slot, &specs, hnames.len());
    let results: Vec<Result<Chunk, String>> = if ranges.len() == 1 {
        vec![parse_chunk(body, slot_r, specs_r, nc, 0)]
    } else {
        std::thread::scope(|s| {
            let hs: Vec<_> = ranges
                .iter()
                .map(|r| {
                    let chunk = &body[r.clone()];
                    s.spawn(move || parse_chunk(chunk, slot_r, specs_r, nc, 0))
                })
                .collect();
            hs.into_iter().map(|h| h.join().unwrap_or_else(|_| Err("loader thread panicked".to_string()))).collect()
        })
    };
    if let Some(bad) = results.iter().position(|r| r.is_err()) {
        // Re-parse only the first failing chunk with its true line offset so the message matches a single-threaded load.
        let r = &ranges[bad];
        let base_ln = body.as_bytes()[..r.start].iter().filter(|&&c| c == b'\n').count();
        return match parse_chunk(&body[r.clone()], slot_r, specs_r, nc, base_ln) {
            Err(e) => Err(e),
            Ok(_) => results.into_iter().nth(bad).unwrap().map(|_| unreachable!()),
        };
    }
    let mut parts: Vec<Chunk> = results.into_iter().collect::<Result<_, _>>()?;
    let (builders, nulls) = if parts.len() == 1 {
        parts.pop().unwrap()
    } else {
        // Each worker copies its own chunk into a disjoint slice of the final column, so the destination pages are first touched in parallel.
        let ncols = parts[0].0.len();
        let mut nulls: Vec<Vec<usize>> = vec![vec![]; ncols];
        let mut cols: Vec<Vec<Builder>> = (0..ncols).map(|_| Vec::with_capacity(parts.len())).collect();
        let mut offs = vec![0usize; ncols];
        for (bs, ns) in parts {
            for (k, b) in bs.into_iter().enumerate() {
                nulls[k].extend(ns[k].iter().map(|p| p + offs[k]));
                offs[k] += b.len();
                cols[k].push(b);
            }
        }
        (cols.into_iter().map(merge_builders).collect::<Vec<_>>(), nulls)
    };
    let total = builders.first().map_or(0, |b| b.len());
    let valid: Vec<Option<Vec<bool>>> = nulls
        .iter()
        .map(|ns| {
            if ns.is_empty() {
                None
            } else {
                let mut m = vec![true; total];
                for &p in ns {
                    m[p] = false;
                }
                Some(m)
            }
        })
        .collect();
    Ok(Table { names: specs.into_iter().map(|s| s.0).collect(), cols: builders.into_iter().map(Builder::finish).collect(), valid })
}

#[derive(Clone, Copy)]
struct CoMoment {
    n: f64,
    mx: f64,
    my: f64,
    m2x: f64,
    m2y: f64,
    cxy: f64,
}

fn merge(a: CoMoment, b: CoMoment) -> CoMoment {
    if a.n == 0.0 {
        return b;
    }
    let n = a.n + b.n;
    let (dx, dy) = (b.mx - a.mx, b.my - a.my);
    let w = a.n * b.n / n;
    CoMoment { n, mx: a.mx + dx * b.n / n, my: a.my + dy * b.n / n, m2x: a.m2x + b.m2x + dx * dx * w, m2y: a.m2y + b.m2y + dy * dy * w, cxy: a.cxy + b.cxy + dx * dy * w }
}

// Same kernel as bench/phase0 co_moment_chunked: first-element shift, 4096-row chunks, Chan merge, means kept as offsets.
fn corr_chunked(x: &[f64], y: &[f64]) -> f64 {
    let mut acc = CoMoment { n: 0.0, mx: 0.0, my: 0.0, m2x: 0.0, m2y: 0.0, cxy: 0.0 };
    let (bx, by) = (x.first().copied().unwrap_or(0.0), y.first().copied().unwrap_or(0.0));
    for (cx, cy) in x.chunks(4096).zip(y.chunks(4096)) {
        let (x0, y0, m) = (cx[0], cy[0], cx.len() as f64);
        let (mut sx, mut sy) = (0.0f64, 0.0f64);
        for i in 0..cx.len() {
            sx += cx[i] - x0;
            sy += cy[i] - y0;
        }
        let (ax, ay) = (sx / m, sy / m);
        let (mut m2x, mut m2y, mut cxy) = (0.0f64, 0.0f64, 0.0f64);
        for i in 0..cx.len() {
            let (dx, dy) = (cx[i] - x0 - ax, cy[i] - y0 - ay);
            m2x += dx * dx;
            m2y += dy * dy;
            cxy += dx * dy;
        }
        acc = merge(acc, CoMoment { n: m, mx: (x0 - bx) + ax, my: (y0 - by) + ay, m2x, m2y, cxy });
    }
    acc.cxy / (acc.m2x * acc.m2y).sqrt()
}

#[derive(Default)]
struct Fx(u64);
impl std::hash::Hasher for Fx {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, b: &[u8]) {
        for &x in b {
            self.write_u64(x as u64);
        }
    }
    fn write_u64(&mut self, x: u64) {
        self.0 = (self.0.rotate_left(5) ^ x).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

// Stable LSD radix sort of (key, row) pairs, 11-bit digits; returns the row permutation.
fn radix_perm(keys: Vec<u64>) -> Vec<usize> {
    let n = keys.len();
    let mut a: Vec<(u64, u32)> = keys.into_iter().enumerate().map(|(i, k)| (k, i as u32)).collect();
    let mut b = vec![(0u64, 0u32); n];
    let mut counts = vec![[0usize; 2048]; 6];
    for &(k, _) in &a {
        for (p, c) in counts.iter_mut().enumerate() {
            c[((k >> (p * 11)) & 0x7FF) as usize] += 1;
        }
    }
    for (p, c) in counts.iter_mut().enumerate() {
        if c.contains(&n) {
            continue;
        }
        let mut sum = 0usize;
        for x in c.iter_mut() {
            let t = *x;
            *x = sum;
            sum += t;
        }
        for &(k, i) in &a {
            let d = ((k >> (p * 11)) & 0x7FF) as usize;
            b[c[d]] = (k, i);
            c[d] += 1;
        }
        std::mem::swap(&mut a, &mut b);
    }
    a.into_iter().map(|(_, i)| i as usize).collect()
}

fn sort_keys(t: &Table, c: usize, desc: bool) -> Option<Vec<u64>> {
    if t.valid[c].is_some() {
        return None;
    }
    let mut keys: Vec<u64> = match &t.cols[c] {
        Col::U32(v) => v.iter().map(|&x| x as u64).collect(),
        Col::U64(v) => v.clone(),
        Col::I64(v) => v.iter().map(|&x| (x as u64) ^ (1 << 63)).collect(),
        Col::F64(v) => v.iter().map(|x| { let b = x.to_bits(); if b >> 63 == 1 { !b } else { b | (1 << 63) } }).collect(),
        _ => return None,
    };
    if desc {
        for k in keys.iter_mut() {
            *k = !*k;
        }
    }
    Some(keys)
}

// Same stable LSD radix sort as radix_perm, but when the keys span less than 2^32 the (key, row) pairs are 8 bytes instead of 16 and
// only as many 11-bit passes as the span needs are run; the permutation is identical. Wider spans use radix_perm.
fn radix_perm_narrow(keys: Vec<u64>) -> Vec<usize> {
    let n = keys.len();
    if n == 0 {
        return vec![];
    }
    let (mut lo, mut hi) = (u64::MAX, 0u64);
    for &k in &keys {
        lo = lo.min(k);
        hi = hi.max(k);
    }
    if hi - lo > u32::MAX as u64 {
        return radix_perm(keys);
    }
    let bits = 32 - ((hi - lo) as u32).leading_zeros() as usize;
    let passes = bits.div_ceil(11).max(1);
    let mut a: Vec<(u32, u32)> = keys.into_iter().enumerate().map(|(i, k)| ((k - lo) as u32, i as u32)).collect();
    let mut b = vec![(0u32, 0u32); n];
    let mut counts = vec![[0usize; 2048]; passes];
    for &(k, _) in &a {
        for (p, c) in counts.iter_mut().enumerate() {
            c[((k >> (p * 11)) & 0x7FF) as usize] += 1;
        }
    }
    for (p, c) in counts.iter_mut().enumerate() {
        if c.contains(&n) {
            continue;
        }
        let mut sum = 0usize;
        for x in c.iter_mut() {
            let t = *x;
            *x = sum;
            sum += t;
        }
        for &(k, i) in &a {
            let d = ((k >> (p * 11)) & 0x7FF) as usize;
            b[c[d]] = (k, i);
            c[d] += 1;
        }
        std::mem::swap(&mut a, &mut b);
    }
    a.into_iter().map(|(_, i)| i as usize).collect()
}

fn radix_sorted(t: &Table, kc: &[(usize, bool)]) -> Option<Vec<usize>> {
    if kc.len() != 1 || t.rows() >= u32::MAX as usize {
        return None;
    }
    let (c, desc) = kc[0];
    Some(radix_perm_narrow(sort_keys(t, c, desc)?))
}

// Aggregates ignore null inputs (a row is skipped if any argument column is null there); a group with no valid input
// gives null. `count()` counts all rows.
fn agg_col(t: &Table, s: &AggSpec, groups: &[&[usize]]) -> Result<(Col, Option<Vec<bool>>), String> {
    let argcols: Vec<usize> = s.cols.iter().map(|n| t.idx(n)).collect::<Result<_, _>>()?;
    let masks: Vec<&Vec<bool>> = argcols.iter().filter_map(|&c| t.valid[c].as_ref()).collect();
    if s.func == "count" || masks.is_empty() {
        return Ok((agg_col_plain(t, s, groups)?, None));
    }
    let filtered: Vec<Vec<usize>> = groups.iter().map(|g| g.iter().copied().filter(|&i| masks.iter().all(|m| m[i])).collect()).collect();
    let valid: Vec<bool> = filtered.iter().map(|g| !g.is_empty()).collect();
    let refs: Vec<&[usize]> = filtered.iter().map(|g| g.as_slice()).collect();
    let col = agg_col_plain(t, s, &refs)?;
    Ok((col, if valid.iter().all(|&v| v) { None } else { Some(valid) }))
}

fn agg_col_plain(t: &Table, s: &AggSpec, groups: &[&[usize]]) -> Result<Col, String> {
    let col = |k: usize| -> Result<&Col, String> { t.cols.get(t.idx(s.cols.get(k).ok_or("missing aggregate column")?)?).ok_or_else(|| "bad column".to_string()) };
    match s.func.as_str() {
        "count" => Ok(Col::U64(groups.iter().map(|g| g.len() as u64).collect())),
        "sum" => match col(0)? {
            Col::U32(v) => {
                let mut o = vec![];
                for g in groups {
                    let mut a = 0u64;
                    for &i in g.iter() {
                        a = a.checked_add(v[i] as u64).ok_or("integer overflow in sum")?;
                    }
                    o.push(a);
                }
                Ok(Col::U64(o))
            }
            Col::U64(v) => {
                let mut o = vec![];
                for g in groups {
                    let mut a = 0u64;
                    for &i in g.iter() {
                        a = a.checked_add(v[i]).ok_or("integer overflow in sum")?;
                    }
                    o.push(a);
                }
                Ok(Col::U64(o))
            }
            Col::I64(v) => {
                let mut o = vec![];
                for g in groups {
                    let mut a = 0i64;
                    for &i in g.iter() {
                        a = a.checked_add(v[i]).ok_or("integer overflow in sum")?;
                    }
                    o.push(a);
                }
                Ok(Col::I64(o))
            }
            Col::F64(v) => Ok(Col::F64(groups.iter().map(|g| g.iter().map(|&i| v[i]).sum::<f64>()).collect())),
            _ => Err("sum needs a numeric column".into()),
        },
        "mean" => {
            let c = col(0)?;
            Ok(Col::F64(groups.iter().map(|g| g.iter().map(|&i| c.as_f64(i)).sum::<f64>() / g.len() as f64).collect()))
        }
        "min" | "max" => {
            let c = col(0)?;
            let want = if s.func == "min" { Ordering::Less } else { Ordering::Greater };
            let idx: Vec<usize> = groups
                .iter()
                .map(|g| {
                    let mut b = g.first().copied().unwrap_or(0);
                    for &i in g.iter().skip(1) {
                        if c.cmp_at(i, b) == want {
                            b = i;
                        }
                    }
                    b
                })
                .collect();
            Ok(c.take(&idx))
        }
        "corr" => {
            let (x, y) = (col(0)?, col(1)?);
            Ok(Col::F64(
                groups
                    .iter()
                    .map(|g| {
                        let xs: Vec<f64> = g.iter().map(|&i| x.as_f64(i)).collect();
                        let ys: Vec<f64> = g.iter().map(|&i| y.as_f64(i)).collect();
                        corr_chunked(&xs, &ys)
                    })
                    .collect(),
            ))
        }
        other => Err(format!("unknown aggregate `{}`", other)),
    }
}

// Fused CSV scan and group-by for one integer key column: every thread parses its byte range and aggregates straight into its own
// hash table; the tables are merged and the groups sorted by key. Used only when the answer is provably the one the general path
// gives: one u32/u64/i64 key, count/sum/min/max over integer columns, no quotes, no `\r`, no empty field, every field a plain
// integer, the right number of fields on every row, and an i64 sum that cannot overflow in any order. Anything else (and a key
// with many distinct values) reuses the text already read and takes the general path, so error messages are unchanged.
#[derive(Clone, Copy, PartialEq)]
enum IntTy {
    U32,
    U64,
    I64,
}

#[derive(Clone, Copy, PartialEq)]
enum AggKind {
    Count,
    Sum,
    Min,
    Max,
}

fn int_ty(t: &str) -> Option<IntTy> {
    match t {
        "u32" => Some(IntTy::U32),
        "u64" => Some(IntTy::U64),
        "i64" => Some(IntTy::I64),
        _ => None,
    }
}

// Same result as `s.trim().parse::<T>()` for a plain integer; None for an empty field (a null), a bad number or anything else.
fn parse_int(b: &[u8], ty: IntTy) -> Option<i128> {
    if !b.is_empty() && b.len() <= 18 && b.iter().all(|c| c.is_ascii_digit()) {
        let mut v: u64 = 0;
        for &c in b {
            v = v * 10 + u64::from(c - b'0');
        }
        if ty == IntTy::U32 && v > u64::from(u32::MAX) {
            return None;
        }
        return Some(i128::from(v));
    }
    let s = std::str::from_utf8(b).ok()?.trim();
    if s.is_empty() {
        return None;
    }
    match ty {
        IntTy::U32 => s.parse::<u32>().ok().map(i128::from),
        IntTy::U64 => s.parse::<u64>().ok().map(i128::from),
        IntTy::I64 => s.parse::<i64>().ok().map(i128::from),
    }
}

struct GTable {
    keys: Vec<i128>,
    cnt: Vec<u64>,
    acc: Vec<i128>,
    slots: Vec<u32>,
    mask: usize,
}

impl GTable {
    fn new() -> GTable {
        GTable { keys: vec![], cnt: vec![], acc: vec![], slots: vec![u32::MAX; 1 << 10], mask: (1 << 10) - 1 }
    }
    fn hash(k: i128) -> usize {
        let x = (k as u64) ^ ((k >> 64) as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        (x.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32) as usize
    }
    fn grow(&mut self) {
        let n = self.slots.len() * 2;
        let m = n - 1;
        let mut s = vec![u32::MAX; n];
        for (i, &k) in self.keys.iter().enumerate() {
            let mut p = Self::hash(k) & m;
            while s[p] != u32::MAX {
                p = (p + 1) & m;
            }
            s[p] = i as u32;
        }
        self.slots = s;
        self.mask = m;
    }
    fn group(&mut self, k: i128, init: &[i128]) -> usize {
        let mut p = Self::hash(k) & self.mask;
        loop {
            let e = self.slots[p];
            if e == u32::MAX {
                let g = self.keys.len();
                self.keys.push(k);
                self.cnt.push(0);
                self.acc.extend_from_slice(init);
                self.slots[p] = g as u32;
                if self.keys.len() * 2 > self.slots.len() {
                    self.grow();
                }
                return g;
            }
            if self.keys[e as usize] == k {
                return e as usize;
            }
            p = (p + 1) & self.mask;
        }
    }
}

struct FusedPlan {
    ncols: usize,
    need: Vec<Option<usize>>,
    slot_ty: Vec<IntTy>,
    kinds: Vec<AggKind>,
    spec_slot: Vec<usize>,
    init: Vec<i128>,
}

fn scan_range(bytes: &[u8], a: usize, b: usize, fp: &FusedPlan, max_rows: usize) -> Option<(GTable, usize, Vec<i128>)> {
    let ns = fp.kinds.len();
    let mut t = GTable::new();
    let mut maxabs = vec![0i128; ns];
    let mut vals = [0i128; 8];
    let mut i = a;
    let mut rows = 0usize;
    while i < b && rows < max_rows {
        if bytes[i] == b'\n' {
            i += 1;
            continue;
        }
        let (mut f, mut fs, mut p) = (0usize, i, i);
        loop {
            let c = if p < b { bytes[p] } else { b'\n' };
            if c == b',' || c == b'\n' {
                if f >= fp.ncols {
                    return None;
                }
                if let Some(slot) = fp.need[f] {
                    vals[slot] = parse_int(&bytes[fs..p], fp.slot_ty[slot])?;
                }
                f += 1;
                if c == b'\n' {
                    break;
                }
                fs = p + 1;
            } else if c == b'"' || c == b'\r' {
                return None;
            }
            p += 1;
        }
        if f != fp.ncols {
            return None;
        }
        i = p + 1;
        let g = t.group(vals[0], &fp.init);
        t.cnt[g] += 1;
        let base = g * ns;
        for j in 0..ns {
            let v = vals[fp.spec_slot[j]];
            match fp.kinds[j] {
                AggKind::Count => {}
                AggKind::Sum => {
                    t.acc[base + j] += v;
                    let m = v.abs();
                    if m > maxabs[j] {
                        maxabs[j] = m;
                    }
                }
                AggKind::Min => {
                    if v < t.acc[base + j] {
                        t.acc[base + j] = v;
                    }
                }
                AggKind::Max => {
                    if v > t.acc[base + j] {
                        t.acc[base + j] = v;
                    }
                }
            }
        }
        rows += 1;
    }
    Some((t, rows, maxabs))
}

fn newline_ranges(bytes: &[u8], start: usize, n: usize) -> Vec<(usize, usize)> {
    let len = bytes.len();
    let mut cuts = vec![start];
    for i in 1..n {
        let mut p = (start + (len - start) / n * i).max(*cuts.last().unwrap());
        while p < len && bytes[p] != b'\n' {
            p += 1;
        }
        cuts.push((p + 1).min(len));
    }
    cuts.push(len);
    (0..n).map(|i| (cuts[i], cuts[i + 1])).collect()
}

type FusedSpec<'a> = (AggKind, Option<(&'a str, IntTy)>, &'a str);

fn fused_group(text: &str, key: (&str, IntTy), sp: &[FusedSpec], key_name: &str, nt: usize) -> Option<Result<Table, String>> {
    let bytes = text.as_bytes();
    if bytes.len() as u64 >= (1u64 << 32) {
        return None;
    }
    let hdr_end = text.find('\n').map_or(text.len(), |i| i + 1);
    let header = text[..hdr_end].trim_end_matches('\n');
    if header.is_empty() || header.contains('"') || header.contains('\r') {
        return None;
    }
    let hnames: Vec<&str> = header.split(',').map(str::trim).collect();
    let mut need: Vec<Option<usize>> = vec![None; hnames.len()];
    let mut slot_ty = vec![key.1];
    need[hnames.iter().position(|h| *h == key.0)?] = Some(0);
    let mut spec_slot = vec![];
    for (kind, col, _) in sp {
        match (kind, col) {
            (AggKind::Count, _) | (_, None) => spec_slot.push(0),
            (_, Some((name, ty))) => {
                let pos = hnames.iter().position(|h| h == name)?;
                let slot = match need[pos] {
                    Some(s) => s,
                    None => {
                        slot_ty.push(*ty);
                        need[pos] = Some(slot_ty.len() - 1);
                        slot_ty.len() - 1
                    }
                };
                spec_slot.push(slot);
            }
        }
    }
    if slot_ty.len() > 8 {
        return None;
    }
    let kinds: Vec<AggKind> = sp.iter().map(|x| x.0).collect();
    let init: Vec<i128> = kinds.iter().map(|k| match k {
        AggKind::Min => i128::MAX,
        AggKind::Max => i128::MIN,
        _ => 0,
    }).collect();
    let fp = FusedPlan { ncols: hnames.len(), need, slot_ty, kinds, spec_slot, init };
    let ns = fp.kinds.len();
    let (st, srows, _) = scan_range(bytes, hdr_end, bytes.len(), &fp, 8192)?;
    if srows >= 64 && st.keys.len() * 4 > srows {
        return None;
    }
    let ranges = newline_ranges(bytes, hdr_end, nt);
    let results: Vec<Option<(GTable, usize, Vec<i128>)>> = std::thread::scope(|s| {
        let hs: Vec<_> = ranges
            .iter()
            .map(|&(a, b)| {
                let fp = &fp;
                s.spawn(move || scan_range(bytes, a, b, fp, usize::MAX))
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap_or(None)).collect()
    });
    let mut parts = vec![];
    for r in results {
        parts.push(r?);
    }
    let rows_total: usize = parts.iter().map(|p| p.1).sum();
    for j in 0..ns {
        if fp.kinds[j] == AggKind::Sum && fp.slot_ty[fp.spec_slot[j]] == IntTy::I64 {
            let m = parts.iter().map(|p| p.2[j]).max().unwrap_or(0);
            if (rows_total as i128) * m >= (1i128 << 63) {
                return None;
            }
        }
    }
    let mut it = parts.into_iter();
    let (mut t0, _, _) = it.next()?;
    for (t, _, _) in it {
        for (i, &k) in t.keys.iter().enumerate() {
            let g = t0.group(k, &fp.init);
            t0.cnt[g] += t.cnt[i];
            for j in 0..ns {
                let (a, b) = (t0.acc[g * ns + j], t.acc[i * ns + j]);
                t0.acc[g * ns + j] = match fp.kinds[j] {
                    AggKind::Count => a,
                    AggKind::Sum => a + b,
                    AggKind::Min => a.min(b),
                    AggKind::Max => a.max(b),
                };
            }
        }
    }
    let mut order: Vec<usize> = (0..t0.keys.len()).collect();
    order.sort_unstable_by_key(|&g| t0.keys[g]);
    let col_of = |ty: IntTy, f: &dyn Fn(usize) -> i128| -> Col {
        match ty {
            IntTy::U32 => Col::U32(order.iter().map(|&g| f(g) as u32).collect()),
            IntTy::U64 => Col::U64(order.iter().map(|&g| f(g) as u64).collect()),
            IntTy::I64 => Col::I64(order.iter().map(|&g| f(g) as i64).collect()),
        }
    };
    let mut names = vec![key_name.to_string()];
    let mut cols = vec![col_of(key.1, &|g| t0.keys[g])];
    for (j, (kind, col, name)) in sp.iter().enumerate() {
        names.push(name.to_string());
        cols.push(match kind {
            AggKind::Count => Col::U64(order.iter().map(|&g| t0.cnt[g]).collect()),
            AggKind::Min | AggKind::Max => col_of(col.map(|c| c.1)?, &|g| t0.acc[g * ns + j]),
            AggKind::Sum => {
                let ty = col.map(|c| c.1)?;
                if ty == IntTy::I64 {
                    let mut v = Vec::with_capacity(order.len());
                    for &g in &order {
                        v.push(i64::try_from(t0.acc[g * ns + j]).ok()?);
                    }
                    Col::I64(v)
                } else {
                    let mut v = Vec::with_capacity(order.len());
                    for &g in &order {
                        match u64::try_from(t0.acc[g * ns + j]) {
                            Ok(x) => v.push(x),
                            Err(_) => return Some(Err("integer overflow in sum".to_string())),
                        }
                    }
                    Col::U64(v)
                }
            }
        });
    }
    let n = cols.len();
    Some(Ok(Table { names, cols, valid: vec![None; n] }))
}

// Fused scan and group-by for one string key column (same rules and fallbacks as the integer path): per-thread hash tables keyed by
// slices of the file text, a parallel merge by hash partition, and a sort of the groups by key bytes (the order `str::cmp` gives).
fn str_key_hash(b: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &c in b {
        h ^= u64::from(c);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h ^ (h >> 29)
}

struct STable<'a> {
    keys: Vec<&'a [u8]>,
    hashes: Vec<u64>,
    cnt: Vec<u64>,
    acc: Vec<i128>,
    slots: Vec<u32>,
    mask: usize,
}

impl<'a> STable<'a> {
    fn new() -> STable<'a> {
        STable { keys: vec![], hashes: vec![], cnt: vec![], acc: vec![], slots: vec![u32::MAX; 1 << 10], mask: (1 << 10) - 1 }
    }
    fn grow(&mut self) {
        let n = self.slots.len() * 2;
        let m = n - 1;
        let mut s = vec![u32::MAX; n];
        for (i, &h) in self.hashes.iter().enumerate() {
            let mut p = (h as usize) & m;
            while s[p] != u32::MAX {
                p = (p + 1) & m;
            }
            s[p] = i as u32;
        }
        self.slots = s;
        self.mask = m;
    }
    fn group(&mut self, key: &'a [u8], h: u64, init: &[i128]) -> usize {
        let mut p = (h as usize) & self.mask;
        loop {
            let e = self.slots[p];
            if e == u32::MAX {
                let g = self.keys.len();
                self.keys.push(key);
                self.hashes.push(h);
                self.cnt.push(0);
                self.acc.extend_from_slice(init);
                self.slots[p] = g as u32;
                if self.keys.len() * 2 > self.slots.len() {
                    self.grow();
                }
                return g;
            }
            let e = e as usize;
            if self.hashes[e] == h && self.keys[e] == key {
                return e;
            }
            p = (p + 1) & self.mask;
        }
    }
}

struct StrPlan {
    ncols: usize,
    key_pos: usize,
    need: Vec<Option<usize>>,
    slot_ty: Vec<IntTy>,
    kinds: Vec<AggKind>,
    spec_slot: Vec<usize>,
    init: Vec<i128>,
}

fn merge_acc(k: AggKind, a: i128, b: i128) -> i128 {
    match k {
        AggKind::Count => a,
        AggKind::Sum => a + b,
        AggKind::Min => a.min(b),
        AggKind::Max => a.max(b),
    }
}

fn int_col_of(ty: IntTy, it: impl Iterator<Item = i128>) -> Col {
    match ty {
        IntTy::U32 => Col::U32(it.map(|x| x as u32).collect()),
        IntTy::U64 => Col::U64(it.map(|x| x as u64).collect()),
        IntTy::I64 => Col::I64(it.map(|x| x as i64).collect()),
    }
}

fn scan_str_range<'a>(bytes: &'a [u8], a: usize, b: usize, fp: &StrPlan) -> Option<(STable<'a>, usize, Vec<i128>)> {
    let ns = fp.kinds.len();
    let mut t = STable::new();
    let mut maxabs = vec![0i128; ns];
    let mut vals = [0i128; 8];
    let mut i = a;
    let mut rows = 0usize;
    while i < b {
        if bytes[i] == b'\n' {
            i += 1;
            continue;
        }
        let (mut f, mut fs, mut p) = (0usize, i, i);
        let mut key: &[u8] = &[];
        loop {
            let c = if p < b { bytes[p] } else { b'\n' };
            if c == b',' || c == b'\n' {
                if f >= fp.ncols {
                    return None;
                }
                if f == fp.key_pos {
                    key = &bytes[fs..p];
                } else if let Some(slot) = fp.need[f] {
                    vals[slot] = parse_int(&bytes[fs..p], fp.slot_ty[slot])?;
                }
                f += 1;
                if c == b'\n' {
                    break;
                }
                fs = p + 1;
            } else if c == b'"' || c == b'\r' {
                return None;
            }
            p += 1;
        }
        if f != fp.ncols {
            return None;
        }
        i = p + 1;
        let g = t.group(key, str_key_hash(key), &fp.init);
        t.cnt[g] += 1;
        let base = g * ns;
        for j in 0..ns {
            let v = vals[fp.spec_slot[j]];
            match fp.kinds[j] {
                AggKind::Count => {}
                AggKind::Sum => {
                    t.acc[base + j] += v;
                    let m = v.abs();
                    if m > maxabs[j] {
                        maxabs[j] = m;
                    }
                }
                AggKind::Min => {
                    if v < t.acc[base + j] {
                        t.acc[base + j] = v;
                    }
                }
                AggKind::Max => {
                    if v > t.acc[base + j] {
                        t.acc[base + j] = v;
                    }
                }
            }
        }
        rows += 1;
    }
    Some((t, rows, maxabs))
}

fn fused_str_group(text: &str, sp: &[FusedSpec], key_name: &str, nt: usize) -> Option<Result<Table, String>> {
    let bytes = text.as_bytes();
    if bytes.len() as u64 >= (1u64 << 32) {
        return None;
    }
    let hdr_end = text.find('\n').map_or(text.len(), |i| i + 1);
    let header = text[..hdr_end].trim_end_matches('\n');
    if header.is_empty() || header.contains('"') || header.contains('\r') {
        return None;
    }
    let hnames: Vec<&str> = header.split(',').map(str::trim).collect();
    let key_pos = hnames.iter().position(|h| *h == key_name)?;
    let mut need: Vec<Option<usize>> = vec![None; hnames.len()];
    let mut slot_ty: Vec<IntTy> = vec![];
    let mut spec_slot = vec![];
    for (kind, col, _) in sp {
        match (kind, col) {
            (AggKind::Count, _) | (_, None) => spec_slot.push(0),
            (_, Some((name, ty))) => {
                let pos = hnames.iter().position(|h| h == name)?;
                if pos == key_pos {
                    return None;
                }
                let slot = match need[pos] {
                    Some(s) => s,
                    None => {
                        slot_ty.push(*ty);
                        need[pos] = Some(slot_ty.len() - 1);
                        slot_ty.len() - 1
                    }
                };
                spec_slot.push(slot);
            }
        }
    }
    if slot_ty.len() > 8 {
        return None;
    }
    let kinds: Vec<AggKind> = sp.iter().map(|x| x.0).collect();
    let init: Vec<i128> = kinds
        .iter()
        .map(|k| match k {
            AggKind::Min => i128::MAX,
            AggKind::Max => i128::MIN,
            _ => 0,
        })
        .collect();
    let fp = StrPlan { ncols: hnames.len(), key_pos, need, slot_ty, kinds, spec_slot, init };
    let ns = fp.kinds.len();
    let ranges = newline_ranges(bytes, hdr_end, nt);
    let results: Vec<Option<(STable, usize, Vec<i128>)>> = std::thread::scope(|s| {
        let hs: Vec<_> = ranges
            .iter()
            .map(|&(a, b)| {
                let fp = &fp;
                s.spawn(move || scan_str_range(bytes, a, b, fp))
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap_or(None)).collect()
    });
    let mut parts = vec![];
    for r in results {
        parts.push(r?);
    }
    let rows_total: usize = parts.iter().map(|p| p.1).sum();
    for j in 0..ns {
        if fp.kinds[j] == AggKind::Sum && fp.slot_ty[fp.spec_slot[j]] == IntTy::I64 {
            let m = parts.iter().map(|p| p.2[j]).max().unwrap_or(0);
            if (rows_total as i128) * m >= (1i128 << 63) {
                return None;
            }
        }
    }
    let tables: Vec<STable> = parts.into_iter().map(|p| p.0).collect();
    let np = nt.max(1);
    let merged: Option<Vec<STable>> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..np)
            .map(|p| {
                let (tables, fp) = (&tables, &fp);
                s.spawn(move || {
                    let mut m = STable::new();
                    for t in tables {
                        for i in 0..t.keys.len() {
                            if ((t.hashes[i] >> 40) as usize) % np == p {
                                let g = m.group(t.keys[i], t.hashes[i], &fp.init);
                                m.cnt[g] += t.cnt[i];
                                for j in 0..ns {
                                    m.acc[g * ns + j] = merge_acc(fp.kinds[j], m.acc[g * ns + j], t.acc[i * ns + j]);
                                }
                            }
                        }
                    }
                    m
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().ok()).collect()
    });
    let merged = merged?;
    let mut rows: Vec<(&[u8], usize, usize)> = Vec::new();
    for (pi, m) in merged.iter().enumerate() {
        for (i, &k) in m.keys.iter().enumerate() {
            rows.push((k, pi, i));
        }
    }
    rows.sort_unstable_by(|a, b| a.0.cmp(b.0));
    let mut keycol = StrVec::new();
    for r in &rows {
        keycol.push(std::str::from_utf8(r.0).ok()?);
    }
    let mut names = vec![key_name.to_string()];
    let mut cols = vec![Col::Str(keycol)];
    for (j, (kind, col, name)) in sp.iter().enumerate() {
        names.push(name.to_string());
        let val = |r: &(&[u8], usize, usize)| merged[r.1].acc[r.2 * ns + j];
        cols.push(match kind {
            AggKind::Count => Col::U64(rows.iter().map(|r| merged[r.1].cnt[r.2]).collect()),
            AggKind::Min | AggKind::Max => int_col_of(col.map(|c| c.1)?, rows.iter().map(&val)),
            AggKind::Sum => {
                let ty = col.map(|c| c.1)?;
                if ty == IntTy::I64 {
                    let mut v = Vec::with_capacity(rows.len());
                    for r in &rows {
                        v.push(i64::try_from(val(r)).ok()?);
                    }
                    Col::I64(v)
                } else {
                    let mut v = Vec::with_capacity(rows.len());
                    for r in &rows {
                        match u64::try_from(val(r)) {
                            Ok(x) => v.push(x),
                            Err(_) => return Some(Err("integer overflow in sum".to_string())),
                        }
                    }
                    Col::U64(v)
                }
            }
        });
    }
    let n = cols.len();
    Some(Ok(Table { names, cols, valid: vec![None; n] }))
}

fn fused_int_group(input: &Plan, keys: &[String], specs: &[AggSpec], base: &Path) -> Option<Result<Table, String>> {
    let Plan::Scan { path, cols, .. } = input else { return None };
    if keys.len() != 1 || specs.is_empty() || cfg!(target_arch = "wasm32") || std::env::var_os("VOO_NO_FUSE").is_some() {
        return None;
    }
    let ty_of = |name: &str| -> Option<IntTy> {
        cols.iter().find_map(|c| c.split_once(':').filter(|(n, _)| *n == name).and_then(|(_, t)| int_ty(t)))
    };
    let key_is_str = cols.iter().any(|c| c.split_once(':').is_some_and(|(n, t)| n == keys[0] && t == "str"));
    let kty = if key_is_str { IntTy::I64 } else { ty_of(&keys[0])? };
    let mut sp: Vec<FusedSpec> = vec![];
    for s in specs {
        match s.func.as_str() {
            "count" if s.cols.is_empty() => sp.push((AggKind::Count, None, s.name.as_str())),
            "sum" | "min" | "max" if s.cols.len() == 1 => {
                let t = ty_of(&s.cols[0])?;
                let k = match s.func.as_str() {
                    "sum" => AggKind::Sum,
                    "min" => AggKind::Min,
                    _ => AggKind::Max,
                };
                sp.push((k, Some((s.cols[0].as_str(), t)), s.name.as_str()));
            }
            _ => return None,
        }
    }
    let full = if Path::new(path).is_absolute() { Path::new(path).to_path_buf() } else { base.join(path) };
    if full.extension().is_some_and(|e| e.eq_ignore_ascii_case("parquet")) {
        return None;
    }
    let text = match read_text(&full) {
        Ok(t) => t,
        Err(e) => return Some(Err(e)),
    };
    let general = |text: &str| load_text(text, &full, cols).and_then(|t| aggregate(&t, keys, specs));
    let nt = threads_for(text.len());
    if nt < 2 {
        return Some(general(&text));
    }
    let fused = if key_is_str { fused_str_group(&text, &sp, keys[0].as_str(), nt) } else { fused_group(&text, (keys[0].as_str(), kty), &sp, keys[0].as_str(), nt) };
    match fused {
        Some(r) => Some(r),
        None => Some(general(&text)),
    }
}

fn aggregate(t: &Table, keys: &[String], specs: &[AggSpec]) -> Result<Table, String> {
    let n = t.rows();
    let kidx: Vec<usize> = keys.iter().map(|k| t.idx(k)).collect::<Result<_, _>>()?;
    let mut codes: Vec<Vec<u64>> = vec![];
    for &k in &kidx {
        codes.push(match &t.cols[k] {
            Col::U32(v) => v.iter().map(|&x| x as u64).collect(),
            Col::U64(v) => v.clone(),
            Col::I64(v) => v.iter().map(|&x| x as u64).collect(),
            Col::F64(v) => v.iter().map(|x| x.to_bits()).collect(),
            Col::Bool(v) => v.iter().map(|&x| x as u64).collect(),
            Col::Str(v) => {
                let mut m: HashMap<&str, u64> = HashMap::new();
                v.iter()
                    .map(|s| {
                        let l = m.len() as u64;
                        *m.entry(s).or_insert(l)
                    })
                    .collect()
            }
        });
    }
    // Key columns with nulls get dense codes and null a code of its own, so null forms one group.
    for (ci, &k) in kidx.iter().enumerate() {
        if let Some(m) = &t.valid[k] {
            let mut dict: HashMap<u64, u64> = HashMap::new();
            for (i, c) in codes[ci].iter_mut().enumerate() {
                *c = if m[i] {
                    let l = dict.len() as u64;
                    *dict.entry(*c).or_insert(l)
                } else {
                    u64::MAX
                };
            }
        }
    }
    if n >= u32::MAX as usize {
        return Err("too many rows to aggregate".into());
    }
    // One group id per row (ids in order of first appearance), then a counting sort into one flat index array.
    // Rows inside a group stay in ascending order, so results (including f64 sums) do not depend on layout.
    let mut gid: Vec<u32> = Vec::with_capacity(n);
    
    let ng: usize = if kidx.is_empty() {
        if n == 0 {
            return Err("aggregate over empty input".into());
        }
        gid.resize(n, 0);
        1
    } else if codes.len() == 1 {
        let mut gmap: HashMap<u64, u32, std::hash::BuildHasherDefault<Fx>> = HashMap::default();
        for &k in &codes[0] {
            let next = gmap.len() as u32;
            gid.push(*gmap.entry(k).or_insert(next));
        }
        gmap.len()
    } else {
        let mut gmap: HashMap<Vec<u64>, u32> = HashMap::new();
        for i in 0..n {
            let key: Vec<u64> = codes.iter().map(|c| c[i]).collect();
            let next = gmap.len() as u32;
            gid.push(*gmap.entry(key).or_insert(next));
        }
        gmap.len()
    };
    let mut start = vec![0usize; ng + 1];
    for &g in &gid {
        start[g as usize + 1] += 1;
    }
    for g in 0..ng {
        start[g + 1] += start[g];
    }
    let mut fill = start.clone();
    let mut flat = vec![0usize; n];
    for (i, &g) in gid.iter().enumerate() {
        flat[fill[g as usize]] = i;
        fill[g as usize] += 1;
    }
    let groups: Vec<&[usize]> = (0..ng).map(|g| &flat[start[g]..start[g + 1]]).collect();
    let firsts: Vec<usize> = groups.iter().map(|g| g[0]).collect();
    let mut names: Vec<String> = keys.to_vec();
    let mut out: Vec<Col> = kidx.iter().map(|&k| t.cols[k].take(&firsts)).collect();
    let mut out_valid: Vec<Option<Vec<bool>>> = kidx.iter().map(|&k| take_valid(&t.valid[k], &firsts)).collect();
    for s in specs {
        names.push(s.name.clone());
        let (c, v) = agg_col(t, s, &groups)?;
        out.push(c);
        out_valid.push(v);
    }
    let nk = kidx.len();
    let mut perm: Vec<usize> = (0..groups.len()).collect();
    if nk > 0 {
        perm.sort_by(|&a, &b| {
            for (c, m) in out[..nk].iter().zip(out_valid[..nk].iter()) {
                let (na, nb) = match m {
                    Some(m) => (!m[a], !m[b]),
                    None => (false, false),
                };
                if na || nb {
                    if na && nb {
                        continue;
                    }
                    return if na { Ordering::Greater } else { Ordering::Less };
                }
                let o = c.cmp_at(a, b);
                if o != Ordering::Equal {
                    return o;
                }
            }
            Ordering::Equal
        });
    }
    Ok(Table { names, cols: out.iter().map(|c| c.take(&perm)).collect(), valid: out_valid.iter().map(|v| take_valid(v, &perm)).collect() })
}

fn csv_rows(t: &Table, r: std::ops::Range<usize>) -> String {
    let q = |s: String| if s.contains([',', '"', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s };
    let mut o = String::new();
    for i in r {
        o.push_str(&t.cols.iter().zip(t.valid.iter()).map(|(c, m)| if m.as_ref().is_some_and(|m| !m[i]) { String::new() } else { q(c.fmt(i)) }).collect::<Vec<_>>().join(","));
        o.push('\n');
    }
    o
}

// Rows are formatted independently, so each thread formats one row range and the parts are joined in order.
pub fn to_csv(t: &Table) -> String {
    let mut o = t.names.join(",");
    o.push('\n');
    let n = t.rows();
    let ranges = split_rows(n, threads_for(n.saturating_mul(16)));
    if ranges.len() <= 1 {
        o.push_str(&csv_rows(t, 0..n));
        return o;
    }
    let parts: Vec<String> = std::thread::scope(|s| {
        let hs: Vec<_> = ranges.iter().map(|r| {
            let r = r.clone();
            s.spawn(move || csv_rows(t, r))
        }).collect();
        hs.into_iter().map(|h| h.join().expect("csv formatting thread panicked")).collect()
    });
    o.reserve(parts.iter().map(|p| p.len()).sum());
    for p in parts {
        o.push_str(&p);
    }
    o
}

use std::collections::HashSet;

fn idents(e: &Expr, out: &mut HashSet<String>) {
    match &e.kind {
        ExprKind::Ident(n) => {
            out.insert(n.clone());
        }
        ExprKind::Bin { l, r, .. } => {
            idents(l, out);
            idents(r, out);
        }
        ExprKind::Unary { e, .. } => idents(e, out),
        ExprKind::Call { args, .. } => {
            for a in args {
                idents(&a.value, out);
            }
        }
        _ => {}
    }
}

// Keep only the scan columns the rest of the plan reads; `need == None` means every column.
fn prune(plan: &Plan, need: Option<HashSet<String>>) -> Plan {
    let with = |mut s: Option<HashSet<String>>, extra: &mut dyn FnMut(&mut HashSet<String>)| {
        if let Some(set) = s.as_mut() {
            extra(set);
        }
        s
    };
    match plan {
        Plan::Scan { table, path, cols } => Plan::Scan {
            table: table.clone(),
            path: path.clone(),
            cols: match &need {
                Some(s) => {
                    let kept: Vec<String> = cols.iter().filter(|c| s.contains(c.split(':').next().unwrap_or(""))).cloned().collect();
                    // Nothing referenced (e.g. a bare count()): keep one column so the row count survives.
                    if kept.is_empty() { cols.iter().take(1).cloned().collect() } else { kept }
                }
                None => cols.clone(),
            },
        },
        Plan::Filter { input, pred, expr } => {
            let need = with(need, &mut |s| idents(expr, s));
            Plan::Filter { input: Box::new(prune(input, need)), pred: pred.clone(), expr: expr.clone() }
        }
        Plan::Sort { input, keys } => {
            let need = with(need, &mut |s| s.extend(keys.iter().map(|k| k.0.clone())));
            Plan::Sort { input: Box::new(prune(input, need)), keys: keys.clone() }
        }
        Plan::Aggregate { input, keys, aggs, specs } => {
            let mut s: HashSet<String> = keys.iter().cloned().collect();
            for sp in specs {
                s.extend(sp.cols.iter().cloned());
            }
            Plan::Aggregate { input: Box::new(prune(input, Some(s))), keys: keys.clone(), aggs: aggs.clone(), specs: specs.clone() }
        }
        Plan::Mutate { input, cols } => {
            let need = with(need, &mut |s| {
                for (n, _, e) in cols {
                    s.remove(n);
                    idents(e, s);
                }
            });
            Plan::Mutate { input: Box::new(prune(input, need)), cols: cols.clone() }
        }
        Plan::Limit { input, n } => Plan::Limit { input: Box::new(prune(input, need)), n: *n },
        Plan::Select { input, cols } => Plan::Select { input: Box::new(prune(input, Some(cols.iter().cloned().collect()))), cols: cols.clone() },
        Plan::Write { input, path } => Plan::Write { input: Box::new(prune(input, need)), path: path.clone() },
    }
}

pub fn run(plan: &Plan, base: &Path) -> Result<Table, String> {
    exec_plan(&prune(plan, None), base)
}

// Total order used by top-k selection: the sort keys (nulls last in both directions), then the row index, which makes
// the first k rows identical to a stable sort followed by `limit(k)`.
fn cmp_rows(t: &Table, kc: &[(usize, bool)], a: usize, b: usize) -> Ordering {
    for &(c, d) in kc {
        let (na, nb) = match &t.valid[c] {
            Some(m) => (!m[a], !m[b]),
            None => (false, false),
        };
        if na || nb {
            if na && nb {
                continue;
            }
            return if na { Ordering::Greater } else { Ordering::Less };
        }
        let o = t.cols[c].cmp_at(a, b);
        let o = if d { o.reverse() } else { o };
        if o != Ordering::Equal {
            return o;
        }
    }
    a.cmp(&b)
}

// Single null-free numeric key: compare precomputed order-preserving u64 keys. Rows arrive in index order, so a row whose
// key is not below the current k-th best can never enter the first k of a stable sort.
fn topk_keys(keys: &[u64], k: usize) -> Vec<usize> {
    let mut cand: Vec<(u64, usize)> = Vec::with_capacity(2 * k);
    let mut worst: Option<u64> = None;
    for (i, &key) in keys.iter().enumerate() {
        if let Some(w) = worst {
            if key >= w {
                continue;
            }
        }
        cand.push((key, i));
        if cand.len() == 2 * k {
            cand.select_nth_unstable(k - 1);
            cand.truncate(k);
            worst = Some(cand[k - 1].0);
        }
    }
    if cand.len() > k {
        cand.select_nth_unstable(k - 1);
        cand.truncate(k);
    }
    cand.sort_unstable();
    cand.into_iter().map(|(_, i)| i).collect()
}

fn topk_rows(t: &Table, kc: &[(usize, bool)], k: usize) -> Vec<usize> {
    if k == 0 {
        return vec![];
    }
    if let [(c, desc)] = kc {
        if let Some(keys) = sort_keys(t, *c, *desc) {
            return topk_keys(&keys, k);
        }
    }
    // Keep up to 2k candidates; when full, keep the k smallest. Rows that cannot beat the current k-th best are skipped
    // with one comparison. Rows arrive in index order, so a tie with the worst row always loses.
    let mut idx: Vec<usize> = Vec::with_capacity(2 * k);
    let mut worst: Option<usize> = None;
    for i in 0..t.rows() {
        if let Some(w) = worst {
            if cmp_rows(t, kc, i, w) != Ordering::Less {
                continue;
            }
        }
        idx.push(i);
        if idx.len() == 2 * k {
            idx.select_nth_unstable_by(k - 1, |&a, &b| cmp_rows(t, kc, a, b));
            idx.truncate(k);
            worst = Some(idx[k - 1]);
        }
    }
    if idx.len() > k {
        idx.select_nth_unstable_by(k - 1, |&a, &b| cmp_rows(t, kc, a, b));
        idx.truncate(k);
    }
    idx.sort_unstable_by(|&a, &b| cmp_rows(t, kc, a, b));
    idx
}

fn sorted_perm(input: &Plan, keys: &[(String, bool)], base: &Path) -> Result<(Table, Vec<usize>), String> {
    sort_table(exec_plan(input, base)?, keys)
}

// Stable sort of a row-index list with a comparator. Large inputs are cut into one sorted chunk per thread and merged pairwise in
// parallel rounds; on equal keys the left run wins, so the result equals the serial stable sort.
fn sort_idx<F: Fn(&usize, &usize) -> Ordering + Sync>(mut idx: Vec<usize>, threads: usize, cmp: F) -> Vec<usize> {
    let n = idx.len();
    if threads <= 1 || n < 65536 || n < 2 * threads {
        idx.sort_by(|a, b| cmp(a, b));
        return idx;
    }
    let step = n.div_ceil(threads);
    std::thread::scope(|s| {
        for ch in idx.chunks_mut(step) {
            let c = &cmp;
            s.spawn(move || ch.sort_by(|a, b| c(a, b)));
        }
    });
    let mut run = step;
    let mut buf = vec![0usize; n];
    while run < n {
        {
            let src = &idx;
            std::thread::scope(|s| {
                for (k, out) in buf.chunks_mut(2 * run).enumerate() {
                    let lo = k * 2 * run;
                    let mid = (lo + run).min(n);
                    let (l, r) = (&src[lo..mid], &src[mid..lo + out.len()]);
                    let c = &cmp;
                    s.spawn(move || {
                        let (mut i, mut j) = (0, 0);
                        for o in out.iter_mut() {
                            if i < l.len() && (j >= r.len() || c(&r[j], &l[i]) != Ordering::Less) {
                                *o = l[i];
                                i += 1;
                            } else {
                                *o = r[j];
                                j += 1;
                            }
                        }
                    });
                }
            });
        }
        std::mem::swap(&mut idx, &mut buf);
        run *= 2;
    }
    idx
}

fn sort_table(t: Table, keys: &[(String, bool)]) -> Result<(Table, Vec<usize>), String> {
            let kc: Vec<(usize, bool)> = keys.iter().map(|(k, d)| t.idx(k).map(|i| (i, *d))).collect::<Result<_, _>>()?;
            let fast = radix_sorted(&t, &kc);
            let done = fast.is_some();
            let mut idx: Vec<usize> = fast.unwrap_or_else(|| (0..t.rows()).collect());
            let th = threads_for(t.rows().saturating_mul(16));
            let strkey = if !done && kc.len() == 1 { match (&t.cols[kc[0].0], &t.valid[kc[0].0]) { (Col::Str(v), None) => Some(v), _ => None } } else { None };
            if let Some(v) = strkey {
                // Single string key without nulls: compare the strings directly. The sort is stable, so ties keep row order in both directions.
                if kc[0].1 { idx = sort_idx(idx, th, |&a, &b| v[b].cmp(&v[a])); } else { idx = sort_idx(idx, th, |&a, &b| v[a].cmp(&v[b])); }
            } else if !done {
            idx = sort_idx(idx, th, |&a, &b| {
                for &(c, d) in &kc {
                    // Nulls sort last in both directions.
                    let (na, nb) = match &t.valid[c] {
                        Some(m) => (!m[a], !m[b]),
                        None => (false, false),
                    };
                    if na || nb {
                        if na && nb {
                            continue;
                        }
                        return if na { Ordering::Greater } else { Ordering::Less };
                    }
                    let o = t.cols[c].cmp_at(a, b);
                    let o = if d { o.reverse() } else { o };
                    if o != Ordering::Equal {
                        return o;
                    }
                }
                Ordering::Equal
            });
            }
    Ok((t, idx))
}

fn exec_plan(plan: &Plan, base: &Path) -> Result<Table, String> {
    match plan {
        Plan::Scan { path, cols, .. } => load(base, path, cols),
        Plan::Filter { input, expr, .. } => {
            if let Some(r) = pq_skip_filter(input, expr, base) {
                return r;
            }
            if let Some(r) = lazy_filter(input, expr, base) {
                return r;
            }
            let t = exec_plan(input, base)?;
            let keep = filter_keep(expr, &t)?;
            Ok(t.take(&keep))
        }
        Plan::Mutate { input, cols } => {
            let mut t = exec_plan(input, base)?;
            let mut added = vec![];
            for (name, ty, e) in cols {
                added.push((name.clone(), mutate_col(&t, ty, e)?));
            }
            for (name, (c, v)) in added {
                t.names.push(name);
                t.cols.push(c);
                t.valid.push(v);
            }
            Ok(t)
        }
        Plan::Sort { input, keys } => {
            let (t, idx) = sorted_perm(input, keys, base)?;
            Ok(t.take(&idx))
        }
        Plan::Aggregate { input, keys, specs, .. } => {
            if let Some(r) = fused_int_group(input, keys, specs, base) {
                return r;
            }
            aggregate(&exec_plan(input, base)?, keys, specs)
        }
        Plan::Limit { input, n } => {
            if let Plan::Sort { input: si, keys } = input.as_ref() {
                let t = exec_plan(si, base)?;
                let k = *n as usize;
                if k.saturating_mul(8) < t.rows() && std::env::var_os("VOO_NO_TOPK").is_none() {
                    let kc: Vec<(usize, bool)> = keys.iter().map(|(c, d)| t.idx(c).map(|i| (i, *d))).collect::<Result<_, _>>()?;
                    let idx = topk_rows(&t, &kc, k);
                    return Ok(t.take(&idx));
                }
                let (t, idx) = sort_table(t, keys)?;
                let m = k.min(idx.len());
                return Ok(t.take(&idx[..m]));
            }
            let t = exec_plan(input, base)?;
            let m = (*n as usize).min(t.rows());
            Ok(t.take(&(0..m).collect::<Vec<_>>()))
        }
        Plan::Select { input, cols } => {
            let mut t = exec_plan(input, base)?;
            let idx: Vec<usize> = cols.iter().map(|c| t.idx(c)).collect::<Result<_, _>>()?;
            // The table is owned here, so a column used once is moved out instead of cloned; only a column selected twice is cloned.
            let mut cs: Vec<Option<Col>> = std::mem::take(&mut t.cols).into_iter().map(Some).collect();
            let mut vs = std::mem::take(&mut t.valid);
            let mut out_c = Vec::with_capacity(idx.len());
            let mut out_v = Vec::with_capacity(idx.len());
            for (p, &i) in idx.iter().enumerate() {
                if idx[p + 1..].contains(&i) {
                    out_c.push(cs[i].clone().ok_or("column already moved")?);
                    out_v.push(vs[i].clone());
                } else {
                    out_c.push(cs[i].take().ok_or("column already moved")?);
                    out_v.push(std::mem::take(&mut vs[i]));
                }
            }
            Ok(Table { names: cols.clone(), cols: out_c, valid: out_v })
        }
        Plan::Write { input, path } => {
            let t = exec_plan(input, base)?;
            let full = if Path::new(path).is_absolute() { Path::new(path).to_path_buf() } else { base.join(path) };
            if mem_mode() {
                return Err("write is not available when running on in-memory files".into());
            }
            std::fs::write(&full, to_csv(&t)).map_err(|e| format!("cannot write {}: {}", full.display(), e))?;
            Ok(t)
        }
    }
}
