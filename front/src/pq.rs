// Parquet input (feature `parquet`): flat top-level columns only; plain, snappy-compressed or uncompressed pages.
use super::{Col, Table};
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
            Ok((Col::Str(col), None))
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
        "str" => Col::Str(vec![]),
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
