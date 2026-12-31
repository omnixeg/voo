use crate::analyze;
use crate::exec::{self, Col};
use std::ffi::{c_char, c_int, c_void, CString};
use std::path::Path;
use std::ptr;

#[repr(C)]
pub struct ArrowSchema {
    format: *const c_char,
    name: *const c_char,
    metadata: *const c_char,
    flags: i64,
    n_children: i64,
    children: *mut *mut ArrowSchema,
    dictionary: *mut ArrowSchema,
    release: Option<unsafe extern "C" fn(*mut ArrowSchema)>,
    private_data: *mut c_void,
}

#[repr(C)]
pub struct ArrowArray {
    length: i64,
    null_count: i64,
    offset: i64,
    n_buffers: i64,
    n_children: i64,
    buffers: *mut *const c_void,
    children: *mut *mut ArrowArray,
    dictionary: *mut ArrowArray,
    release: Option<unsafe extern "C" fn(*mut ArrowArray)>,
    private_data: *mut c_void,
}

#[repr(C)]
pub struct ArrowArrayStream {
    get_schema: Option<unsafe extern "C" fn(*mut ArrowArrayStream, *mut ArrowSchema) -> c_int>,
    get_next: Option<unsafe extern "C" fn(*mut ArrowArrayStream, *mut ArrowArray) -> c_int>,
    get_last_error: Option<unsafe extern "C" fn(*mut ArrowArrayStream) -> *const c_char>,
    release: Option<unsafe extern "C" fn(*mut ArrowArrayStream)>,
    private_data: *mut c_void,
}

struct SchemaPriv {
    _format: CString,
    _name: CString,
    children: Vec<*mut ArrowSchema>,
}

unsafe extern "C" fn release_schema(s: *mut ArrowSchema) {
    if s.is_null() || (*s).release.is_none() {
        return;
    }
    let p = Box::from_raw((*s).private_data as *mut SchemaPriv);
    for &c in &p.children {
        if let Some(r) = (*c).release {
            r(c);
        }
        drop(Box::from_raw(c));
    }
    (*s).release = None;
}

fn make_schema(format: &str, name: &str, flags: i64, children: Vec<*mut ArrowSchema>) -> *mut ArrowSchema {
    let mut p = Box::new(SchemaPriv { _format: CString::new(format).unwrap_or_default(), _name: CString::new(name.replace('\0', "")).unwrap_or_default(), children });
    let (f, n) = (p._format.as_ptr(), p._name.as_ptr());
    let cp = if p.children.is_empty() { ptr::null_mut() } else { p.children.as_mut_ptr() };
    let nc = p.children.len() as i64;
    Box::into_raw(Box::new(ArrowSchema {
        format: f,
        name: n,
        metadata: ptr::null(),
        flags,
        n_children: nc,
        children: cp,
        dictionary: ptr::null_mut(),
        release: Some(release_schema),
        private_data: Box::into_raw(p) as *mut c_void,
    }))
}

// Fields are never read: they only keep the exported buffers alive until the consumer releases the array.
#[allow(dead_code)]
enum Owner {
    None,
    Num(Col),
    Bool(Vec<u8>),
    Str(Vec<i32>, Vec<u8>),
}

struct ArrayPriv {
    _owner: Owner,
    bufs: Vec<*const c_void>,
    children: Vec<*mut ArrowArray>,
    valid_bits: Vec<u8>,
}

unsafe extern "C" fn release_array(a: *mut ArrowArray) {
    if a.is_null() || (*a).release.is_none() {
        return;
    }
    let p = Box::from_raw((*a).private_data as *mut ArrayPriv);
    for &c in &p.children {
        free_array(c);
    }
    (*a).release = None;
}

unsafe fn free_array(a: *mut ArrowArray) {
    if let Some(r) = (*a).release {
        r(a);
    }
    drop(Box::from_raw(a));
}

fn make_array(length: usize, owner: Owner, bufs: Vec<*const c_void>, children: Vec<*mut ArrowArray>) -> *mut ArrowArray {
    let mut p = Box::new(ArrayPriv { _owner: owner, bufs, children, valid_bits: vec![] });
    let bp = p.bufs.as_mut_ptr();
    let cp = if p.children.is_empty() { ptr::null_mut() } else { p.children.as_mut_ptr() };
    let (nb, nc) = (p.bufs.len() as i64, p.children.len() as i64);
    Box::into_raw(Box::new(ArrowArray {
        length: length as i64,
        null_count: 0,
        offset: 0,
        n_buffers: nb,
        n_children: nc,
        buffers: bp,
        children: cp,
        dictionary: ptr::null_mut(),
        release: Some(release_array),
        private_data: Box::into_raw(p) as *mut c_void,
    }))
}

fn num_view(c: &Col) -> Option<(usize, *const c_void)> {
    Some(match c {
        Col::U32(v) => (v.len(), v.as_ptr() as *const c_void),
        Col::U64(v) => (v.len(), v.as_ptr() as *const c_void),
        Col::I64(v) => (v.len(), v.as_ptr() as *const c_void),
        Col::F64(v) => (v.len(), v.as_ptr() as *const c_void),
        _ => return None,
    })
}

fn fmt_of(c: &Col) -> &'static str {
    match c {
        Col::U32(_) => "I",
        Col::U64(_) => "L",
        Col::I64(_) => "l",
        Col::F64(_) => "g",
        Col::Bool(_) => "b",
        Col::Str(_) => "u",
    }
}

fn col_array(col: Col, valid: Option<Vec<bool>>) -> Result<*mut ArrowArray, String> {
    let a = col_array_plain(col)?;
    if let Some(m) = valid {
        let mut bits = vec![0u8; m.len().div_ceil(8)];
        for (i, &v) in m.iter().enumerate() {
            if v {
                bits[i / 8] |= 1 << (i % 8);
            }
        }
        // SAFETY: `a` was just created by make_array, so its private_data is a live ArrayPriv that nothing else references.
        unsafe {
            let p = &mut *((*a).private_data as *mut ArrayPriv);
            p.valid_bits = bits;
            p.bufs[0] = p.valid_bits.as_ptr() as *const c_void;
            (*a).null_count = m.iter().filter(|&&v| !v).count() as i64;
        }
    }
    Ok(a)
}

fn col_array_plain(col: Col) -> Result<*mut ArrowArray, String> {
    let null: *const c_void = ptr::null();
    if let Some((n, d)) = num_view(&col) {
        return Ok(make_array(n, Owner::Num(col), vec![null, d], vec![]));
    }
    match col {
        Col::Bool(v) => {
            let mut bytes = vec![0u8; v.len().div_ceil(8)];
            for (i, &b) in v.iter().enumerate() {
                if b {
                    bytes[i / 8] |= 1 << (i % 8);
                }
            }
            let d = bytes.as_ptr() as *const c_void;
            Ok(make_array(v.len(), Owner::Bool(bytes), vec![null, d], vec![]))
        }
        Col::Str(v) => {
            let mut offsets: Vec<i32> = Vec::with_capacity(v.len() + 1);
            let mut data: Vec<u8> = vec![];
            offsets.push(0);
            for s in v.iter() {
                data.extend_from_slice(s.as_bytes());
                if data.len() > i32::MAX as usize {
                    return Err("string column larger than 2 GiB is not supported".into());
                }
                offsets.push(data.len() as i32);
            }
            let (o, d) = (offsets.as_ptr() as *const c_void, data.as_ptr() as *const c_void);
            Ok(make_array(v.len(), Owner::Str(offsets, data), vec![null, o, d], vec![]))
        }
        _ => Err("unsupported column".into()),
    }
}

struct StreamPriv {
    table: Option<exec::Table>,
    fields: Vec<(String, &'static str)>,
    rows: usize,
    err: CString,
}

unsafe extern "C" fn st_schema(st: *mut ArrowArrayStream, out: *mut ArrowSchema) -> c_int {
    let p = &*((*st).private_data as *const StreamPriv);
    let kids = p.fields.iter().map(|(n, f)| make_schema(f, n, 2, vec![])).collect();
    let top = make_schema("+s", "", 0, kids);
    ptr::write(out, ptr::read(top));
    drop(Box::from_raw(top));
    0
}

unsafe extern "C" fn st_next(st: *mut ArrowArrayStream, out: *mut ArrowArray) -> c_int {
    let p = &mut *((*st).private_data as *mut StreamPriv);
    match p.table.take() {
        None => {
            ptr::write(out, ArrowArray { length: 0, null_count: 0, offset: 0, n_buffers: 0, n_children: 0, buffers: ptr::null_mut(), children: ptr::null_mut(), dictionary: ptr::null_mut(), release: None, private_data: ptr::null_mut() });
            0
        }
        Some(t) => {
            let mut kids: Vec<*mut ArrowArray> = vec![];
            for (c, v) in t.cols.into_iter().zip(t.valid) {
                match col_array(c, v) {
                    Ok(a) => kids.push(a),
                    Err(e) => {
                        for k in kids {
                            free_array(k);
                        }
                        p.err = CString::new(e).unwrap_or_default();
                        return 5;
                    }
                }
            }
            let top = make_array(p.rows, Owner::None, vec![ptr::null()], kids);
            ptr::write(out, ptr::read(top));
            drop(Box::from_raw(top));
            0
        }
    }
}

unsafe extern "C" fn st_error(st: *mut ArrowArrayStream) -> *const c_char {
    (*((*st).private_data as *const StreamPriv)).err.as_ptr()
}

unsafe extern "C" fn st_release(st: *mut ArrowArrayStream) {
    if st.is_null() || (*st).release.is_none() {
        return;
    }
    drop(Box::from_raw((*st).private_data as *mut StreamPriv));
    (*st).release = None;
}

unsafe fn write_err(err: *mut u8, cap: usize, msg: &str) {
    if err.is_null() || cap == 0 {
        return;
    }
    let b = msg.as_bytes();
    let n = b.len().min(cap - 1);
    ptr::copy_nonoverlapping(b.as_ptr(), err, n);
    *err.add(n) = 0;
}

/// Runs a single-query Voo program and exports the result as an Arrow C stream (one struct batch).
/// Returns 0 on success, 22 for invalid input or compile errors, 5 for runtime errors.
///
/// # Safety
/// `src` and `base` must point to `src_len` and `base_len` readable bytes. `out` must point to writable
/// memory for an `ArrowArrayStream`. `first_ptr` and `err` may be null, otherwise `first_ptr` must be
/// writable for one u64 and `err` for `err_cap` bytes. The caller owns the stream and must release it.
#[no_mangle]
pub unsafe extern "C" fn voo_run_stream(src: *const u8, src_len: usize, base: *const u8, base_len: usize, out: *mut ArrowArrayStream, first_ptr: *mut u64, err: *mut u8, err_cap: usize) -> c_int {
    let (src, base) = match (std::str::from_utf8(std::slice::from_raw_parts(src, src_len)), std::str::from_utf8(std::slice::from_raw_parts(base, base_len))) {
        (Ok(a), Ok(b)) => (a, b),
        _ => {
            write_err(err, err_cap, "input is not valid UTF-8");
            return 22;
        }
    };
    let o = analyze(src);
    if let Some(d) = o.diags.first() {
        write_err(err, err_cap, &format!("{}: {} ({} diagnostic(s))", d.code, d.message, o.diags.len()));
        return 22;
    }
    if o.plans.len() != 1 {
        write_err(err, err_cap, &format!("expected exactly one query, found {}", o.plans.len()));
        return 22;
    }
    let t = match exec::run(&o.plans[0], Path::new(base)) {
        Ok(t) => t,
        Err(e) => {
            write_err(err, err_cap, &e);
            return 5;
        }
    };
    if !first_ptr.is_null() {
        *first_ptr = t.cols.first().and_then(num_view).map_or(0, |(_, d)| d as u64);
    }
    let fields = t.names.iter().zip(t.cols.iter()).map(|(n, c)| (n.clone(), fmt_of(c))).collect();
    let rows = t.rows();
    let p = Box::new(StreamPriv { table: Some(t), fields, rows, err: CString::default() });
    ptr::write(out, ArrowArrayStream { get_schema: Some(st_schema), get_next: Some(st_next), get_last_error: Some(st_error), release: Some(st_release), private_data: Box::into_raw(p) as *mut c_void });
    0
}
