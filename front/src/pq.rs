// Parquet input (feature `parquet`): flat top-level columns only; plain, snappy-compressed or uncompressed pages.
use super::{Col, Table};
use crate::ast::{Expr, ExprKind};
use parquet::file::metadata::RowGroupMetaData;
use parquet::file::statistics::Statistics;
use parquet::schema::types::SchemaDescriptor;
use bytes::Bytes;
use parquet::basic::{ConvertedType, LogicalType, Type as PT};
use parquet::column::reader::get_typed_column_reader;
use parquet::data_type::{BoolType, ByteArrayType, DoubleType, FloatType, Int32Type, Int64Type};
use parquet::file::reader::{FileReader, RowGroupReader, SerializedFileReader};
use parquet::schema::types::ColumnDescriptor;
use std::path::Path;

struct Raw<A> {
    vals: Vec<A>,
    valid: Option<Vec<bool>>,
}

macro_rules! read_prim {
    ($ty:ty, $rg:expr, $ci:expr, $rows:expr, $maxdef:expr) => {{
        let cr = $rg.get_column_reader($ci).map_err(|e| e.to_string())?;
        let mut r = get_typed_column_reader::<$ty>(cr);
        let mut vals = Vec::new();
        let mut defs: Vec<i16> = Vec::new();
        let mut got = 0usize;
        while got < $rows {
            let (n, _, _) = r
                .read_records($rows - got, if $maxdef > 0 { Some(&mut defs) } else { None }, None, &mut vals)
                .map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            got += n;
        }
        if got != $rows {
            return Err(format!("parquet column ended after {} of {} rows", got, $rows));
        }
        let valid = if $maxdef > 0 && defs.iter().any(|&d| d < $maxdef) { Some(defs.iter().map(|&d| d == $maxdef).collect::<Vec<bool>>()) } else { None };
        Raw { vals, valid }
    }};
}

fn fill<A, B: Clone>(raw: &Raw<A>, rows: usize, dflt: B, f: impl Fn(&A) -> Result<B, String>) -> Result<Vec<B>, String> {
    match &raw.valid {
        None => {
            if raw.vals.len() != rows {
                return Err(format!("parquet column has {} values for {} rows", raw.vals.len(), rows));
            }
            raw.vals.iter().map(f).collect()
        }
        Some(m) => {
            let mut out = Vec::with_capacity(rows);
            let mut it = raw.vals.iter();
            for &ok in m {
                if ok {
                    out.push(f(it.next().ok_or("parquet column has fewer values than non-null levels")?)?);
                } else {
                    out.push(dflt.clone());
                }
            }
            Ok(out)
        }
    }
}

fn oor(name: &str, shown: String, ty: &str) -> String {
    format!("column `{}`: value {} is out of range for {}", name, shown, ty)
}

fn read_one(rg: &dyn RowGroupReader, cd: &ColumnDescriptor, ci: usize, rows: usize, name: &str, ty: &str) -> Result<(Col, Option<Vec<bool>>), String> {
    let maxdef = cd.max_def_level();
    let conv = cd.converted_type();
    let phys = cd.physical_type();
    let bad = || format!("column `{}` is parquet {:?} (annotation {:?}) and cannot be read as {}", name, phys, conv, ty);
    let int_conv = matches!(
        conv,
        ConvertedType::NONE
            | ConvertedType::INT_8
            | ConvertedType::INT_16
            | ConvertedType::INT_32
            | ConvertedType::INT_64
            | ConvertedType::UINT_8
            | ConvertedType::UINT_16
            | ConvertedType::UINT_32
            | ConvertedType::UINT_64
    );
    match (phys, ty) {
        (PT::INT32 | PT::INT64, "i64" | "u32" | "u64") if int_conv => {
            let u64flag = phys == PT::INT64 && conv == ConvertedType::UINT_64;
            let raw: Raw<i64> = if phys == PT::INT32 {
                let r = read_prim!(Int32Type, rg, ci, rows, maxdef);
                let unsigned = matches!(conv, ConvertedType::UINT_8 | ConvertedType::UINT_16 | ConvertedType::UINT_32);
                Raw { vals: r.vals.iter().map(|&x| if unsigned { x as u32 as i64 } else { x as i64 }).collect(), valid: r.valid }
            } else {
                read_prim!(Int64Type, rg, ci, rows, maxdef)
            };
            let col = match ty {
                "i64" => Col::I64(fill(&raw, rows, 0i64, |&x| if u64flag && x < 0 { Err(oor(name, (x as u64).to_string(), ty)) } else { Ok(x) })?),
                "u32" => Col::U32(fill(&raw, rows, 0u32, |&x| {
                    if u64flag && x < 0 {
                        return Err(oor(name, (x as u64).to_string(), ty));
                    }
                    u32::try_from(x).map_err(|_| oor(name, x.to_string(), ty))
                })?),
                _ => Col::U64(fill(&raw, rows, 0u64, |&x| if u64flag { Ok(x as u64) } else { u64::try_from(x).map_err(|_| oor(name, x.to_string(), ty)) })?),
            };
            Ok((col, raw.valid))
        }
        (PT::DOUBLE, "f64") if conv == ConvertedType::NONE => {
            let raw = read_prim!(DoubleType, rg, ci, rows, maxdef);
            Ok((Col::F64(fill(&raw, rows, 0.0f64, |&x| Ok(x))?), raw.valid))
        }
        (PT::FLOAT, "f64") if conv == ConvertedType::NONE => {
            let raw = read_prim!(FloatType, rg, ci, rows, maxdef);
            Ok((Col::F64(fill(&raw, rows, 0.0f64, |&x| Ok(x as f64))?), raw.valid))
        }
        (PT::BOOLEAN, "bool") => {
            let raw = read_prim!(BoolType, rg, ci, rows, maxdef);
            Ok((Col::Bool(fill(&raw, rows, false, |&x| Ok(x))?), raw.valid))
        }
        (PT::BYTE_ARRAY, "str") if conv == ConvertedType::UTF8 || matches!(cd.logical_type_ref(), Some(LogicalType::String)) => {
            let raw = read_prim!(ByteArrayType, rg, ci, rows, maxdef);
            if raw.valid.is_some() {
                return Err(format!("column `{}` has null values; null strings are not supported", name));
            }
            let col = fill(&raw, rows, String::new(), |b| b.as_utf8().map(str::to_string).map_err(|e| format!("column `{}`: {}", name, e)))?;
            Ok((Col::Str(super::StrVec::from_strings(col)), None))
        }
        _ => Err(bad()),
    }
}

fn empty(ty: &str) -> Result<Col, String> {
    Ok(match ty {
        "u32" => Col::U32(vec![]),
        "u64" => Col::U64(vec![]),
        "i64" => Col::I64(vec![]),
        "f64" => Col::F64(vec![]),
        "bool" => Col::Bool(vec![]),
        "str" => Col::Str(super::StrVec::new()),
        other => return Err(format!("unsupported column type `{}`", other)),
    })
}

fn append(a: &mut Col, b: Col) {
    match (a, b) {
        (Col::U32(x), Col::U32(y)) => x.extend(y),
        (Col::U64(x), Col::U64(y)) => x.extend(y),
        (Col::I64(x), Col::I64(y)) => x.extend(y),
        (Col::F64(x), Col::F64(y)) => x.extend(y),
        (Col::Bool(x), Col::Bool(y)) => x.extend(y),
        (Col::Str(x), Col::Str(y)) => x.extend(y),
        _ => unreachable!("one declared type per column"),
    }
}

pub fn load(full: &Path, cols: &[String]) -> Result<Table, String> {
    load_skip(full, cols, &[])
}

pub fn load_skip(full: &Path, cols: &[String], conds: &[Cmp]) -> Result<Table, String> {
    let data = std::fs::read(full).map_err(|e| format!("cannot read {}: {}", full.display(), e))?;
    let reader = SerializedFileReader::new(Bytes::from(data)).map_err(|e| format!("{}: {}", full.display(), e))?;
    let md = reader.metadata();
    let descr = md.file_metadata().schema_descr();
    let specs: Vec<(String, String)> = cols.iter().filter_map(|c| c.split_once(':').map(|(a, b)| (a.to_string(), b.to_string()))).collect();
    let mut idx = vec![];
    for (n, _) in &specs {
        let i = (0..descr.num_columns())
            .find(|&i| {
                let c = descr.column(i);
                c.name() == n && c.path().parts().len() == 1
            })
            .ok_or_else(|| format!("column `{}` missing in {}", n, full.display()))?;
        if descr.column(i).max_rep_level() > 0 {
            return Err(format!("column `{}` is a repeated (list) column, which is not supported", n));
        }
        idx.push(i);
    }
    let mut out: Vec<Col> = specs.iter().map(|(_, ty)| empty(ty)).collect::<Result<_, _>>()?;
    let mut valid: Vec<Vec<bool>> = vec![vec![]; specs.len()];
    for g in 0..reader.num_row_groups() {
        if conds.iter().any(|c| impossible(md.row_group(g), descr, &specs, &idx, c)) {
            continue;
        }
        let rg = reader.get_row_group(g).map_err(|e| e.to_string())?;
        let rows = rg.metadata().num_rows() as usize;
        for (k, ((n, ty), &ci)) in specs.iter().zip(&idx).enumerate() {
            let cd = descr.column(ci);
            let (col, v) = read_one(&*rg, &cd, ci, rows, n, ty)?;
            append(&mut out[k], col);
            match v {
                Some(m) => valid[k].extend(m),
                None => valid[k].extend(std::iter::repeat_n(true, rows)),
            }
        }
    }
    let valid = valid.into_iter().map(|m| if m.iter().all(|&x| x) { None } else { Some(m) }).collect();
    Ok(Table { names: specs.into_iter().map(|s| s.0).collect(), cols: out, valid })
}

// ---- Opt-in row-group skipping (VOO_PQ_SKIP=1): a filter that is a conjunction of `column <op> literal` comparisons on
// signed integer or floating-point columns skips row groups whose min/max statistics rule out every row. Skipped groups are
// not decoded, so a malformed value inside one no longer fails the load.
#[derive(Clone, Copy)]
pub enum Lit {
    I(i64),
    F(f64),
}

pub struct Cmp {
    pub col: String,
    pub op: &'static str,
    pub lit: Lit,
}

fn flip(op: &str) -> Option<&'static str> {
    Some(match op {
        "<" => ">",
        "<=" => ">=",
        ">" => "<",
        ">=" => "<=",
        "==" => "==",
        _ => return None,
    })
}

fn lit_of(e: &Expr) -> Option<Lit> {
    match &e.kind {
        ExprKind::Int(v) => Some(Lit::I(*v)),
        ExprKind::Float(v) => Some(Lit::F(*v)),
        ExprKind::Unary { op, e: inner } if *op == "-" => match &inner.kind {
            ExprKind::Int(v) => v.checked_neg().map(Lit::I),
            ExprKind::Float(v) => Some(Lit::F(-*v)),
            _ => None,
        },
        _ => None,
    }
}

fn collect(e: &Expr, out: &mut Vec<Cmp>) -> Option<()> {
    let ExprKind::Bin { op, l, r } = &e.kind else { return None };
    let op = *op;
    if op == "and" {
        collect(l, out)?;
        return collect(r, out);
    }
    if !matches!(op, "<" | "<=" | ">" | ">=" | "==") {
        return None;
    }
    match (&l.kind, &r.kind) {
        (ExprKind::Ident(n), _) if lit_of(r).is_some() => out.push(Cmp { col: n.clone(), op, lit: lit_of(r)? }),
        (_, ExprKind::Ident(n)) if lit_of(l).is_some() => out.push(Cmp { col: n.clone(), op: flip(op)?, lit: lit_of(l)? }),
        _ => return None,
    }
    Some(())
}

pub fn conds(e: &Expr) -> Option<Vec<Cmp>> {
    let mut v = vec![];
    collect(e, &mut v)?;
    Some(v)
}

enum Rng {
    I(i64, i64),
    F(f64, f64),
}

fn frange(a: f64, b: f64) -> Option<Rng> {
    if a.is_nan() || b.is_nan() {
        None
    } else {
        Some(Rng::F(a, b))
    }
}

fn chunk_range(cd: &ColumnDescriptor, st: &Statistics, ty: &str) -> Option<Rng> {
    if st.is_min_max_deprecated() {
        return None;
    }
    let signed = matches!(cd.converted_type(), ConvertedType::NONE | ConvertedType::INT_8 | ConvertedType::INT_16 | ConvertedType::INT_32 | ConvertedType::INT_64);
    match (ty, st) {
        ("i64", Statistics::Int32(v)) if signed => Some(Rng::I(i64::from(*v.min_opt()?), i64::from(*v.max_opt()?))),
        ("i64", Statistics::Int64(v)) if signed => Some(Rng::I(*v.min_opt()?, *v.max_opt()?)),
        ("f64", Statistics::Double(v)) if cd.converted_type() == ConvertedType::NONE => frange(*v.min_opt()?, *v.max_opt()?),
        ("f64", Statistics::Float(v)) if cd.converted_type() == ConvertedType::NONE => frange(f64::from(*v.min_opt()?), f64::from(*v.max_opt()?)),
        _ => None,
    }
}

fn never<T: PartialOrd + Copy>(op: &str, mn: T, mx: T, l: T) -> bool {
    match op {
        "<" => mn >= l,
        "<=" => mn > l,
        ">" => mx <= l,
        ">=" => mx < l,
        "==" => l < mn || l > mx,
        _ => false,
    }
}

fn impossible(md: &RowGroupMetaData, descr: &SchemaDescriptor, specs: &[(String, String)], idx: &[usize], c: &Cmp) -> bool {
    let Some(k) = specs.iter().position(|(n, _)| *n == c.col) else { return false };
    let ci = idx[k];
    let Some(st) = md.column(ci).statistics() else { return false };
    let cd = descr.column(ci);
    let Some(r) = chunk_range(&cd, st, &specs[k].1) else { return false };
    match (r, c.lit) {
        (Rng::I(mn, mx), Lit::I(l)) => never(c.op, mn, mx, l),
        (Rng::F(mn, mx), Lit::F(l)) => never(c.op, mn, mx, l),
        (Rng::F(mn, mx), Lit::I(l)) => never(c.op, mn, mx, l as f64),
        _ => false,
    }
}
