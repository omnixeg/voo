use std::collections::HashMap;
use std::path::PathBuf;

const A: &str = "id,s,n\n1,a,5\n2,b,\n3,\"x,y\",7\n4,\"two\nlines\",-2\n5,a,9\n";
const B: &str = "k,v\n1,0.5\n2,\n1,2.25\n";
const DECL: &str = "table a(id: u64, s: str, n: i64) from \"a.csv\";\ntable b(k: u32, v: f64) from \"b.csv\";\n";

// Some tests change the working directory of the whole process, so every test takes this lock.
static CWD: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn cwd_lock() -> std::sync::MutexGuard<'static, ()> {
    CWD.lock().unwrap_or_else(|e| e.into_inner())
}

fn files() -> HashMap<String, String> {
    HashMap::from([("a.csv".to_string(), A.to_string()), ("b.csv".to_string(), B.to_string())])
}

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("voo-mem-{}-{}", std::process::id(), tag));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn disk_run(source: &str, dir: &std::path::Path) -> Result<String, String> {
    let o = voo_front::analyze(source);
    assert!(o.diags.is_empty());
    let mut out = String::new();
    for (i, p) in o.plans.iter().enumerate() {
        let t = voo_front::exec::run(p, dir).map_err(|e| format!("runtime error: {}", e))?;
        if i > 0 {
            out.push('\n');
        }
        out.push_str(&voo_front::exec::to_csv(&t));
    }
    Ok(out)
}

const QUERIES: &[&str] = &[
    "a |> select(id, s, n);",
    "a |> filter(n > 0) |> select(id, n);",
    "a |> sort(s, desc: true) |> select(s, id);",
    "a |> group(s) |> agg(c: count(), sn: sum(n)) |> sort(s);",
    "b |> group(k) |> agg(c: count(), sv: sum(v)) |> sort(k);",
    "a |> select(id); b |> select(k, v);",
    "a |> sort(n) |> limit(2);",
];

#[test]
fn memory_results_equal_disk_results() {
    let _g = cwd_lock();
    let dir = scratch("eq");
    std::fs::write(dir.join("a.csv"), A).unwrap();
    std::fs::write(dir.join("b.csv"), B).unwrap();
    for q in QUERIES {
        let src = format!("{}{}\n", DECL, q);
        let want = disk_run(&src, &dir).expect("disk run");
        let got = voo_front::run_in_memory(&src, &files()).expect("memory run");
        assert_eq!(got, want, "query {}", q);
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn two_files_are_kept_apart() {
    let _g = cwd_lock();
    let got = voo_front::run_in_memory(&format!("{}a |> select(id); b |> select(k);\n", DECL), &files()).unwrap();
    assert_eq!(got, "id\n1\n2\n3\n4\n5\n\nk\n1\n2\n1\n");
}

#[test]
fn a_file_that_is_not_provided_is_an_error_not_a_disk_read() {
    let _g = cwd_lock();
    let dir = scratch("nofallback");
    std::fs::write(dir.join("a.csv"), A).unwrap();
    std::fs::write(dir.join("b.csv"), B).unwrap();
    let cwd = std::env::current_dir().unwrap();
    std::env::set_current_dir(&dir).unwrap();
    let only_b = HashMap::from([("b.csv".to_string(), B.to_string())]);
    let r = voo_front::run_in_memory(&format!("{}a |> select(id);\n", DECL), &only_b);
    std::env::set_current_dir(cwd).unwrap();
    std::fs::remove_dir_all(&dir).ok();
    let e = r.expect_err("a.csv exists on disk but was not provided");
    assert!(e.contains("not among the provided files"), "{}", e);
}

#[test]
fn write_is_refused_and_creates_nothing() {
    let _g = cwd_lock();
    let dir = scratch("nowrite");
    let cwd = std::env::current_dir().unwrap();
    std::env::set_current_dir(&dir).unwrap();
    let r = voo_front::run_in_memory(&format!("{}a |> select(id) |> write(\"out.csv\");\n", DECL), &files());
    let created = dir.join("out.csv").exists();
    std::env::set_current_dir(cwd).unwrap();
    std::fs::remove_dir_all(&dir).ok();
    assert!(r.is_err());
    assert!(!created, "write must not touch the disk in memory mode");
}

#[test]
fn parquet_is_refused() {
    let _g = cwd_lock();
    let f = HashMap::from([("p.parquet".to_string(), String::new())]);
    let r = voo_front::run_in_memory("table p(x: i64) from \"p.parquet\";\np |> select(x);\n", &f);
    assert!(r.expect_err("parquet").contains("not available for in-memory files"));
}

#[test]
fn diagnostics_are_returned_and_memory_mode_ends_with_the_call() {
    let _g = cwd_lock();
    assert!(voo_front::run_in_memory(&format!("{}a |> select(nope);\n", DECL), &files()).is_err());
    let dir = scratch("after");
    std::fs::write(dir.join("a.csv"), A).unwrap();
    std::fs::write(dir.join("b.csv"), B).unwrap();
    voo_front::run_in_memory(&format!("{}a |> select(id);\n", DECL), &files()).unwrap();
    // after the call the thread reads from disk again
    let src = format!("{}a |> select(id);\n", DECL);
    assert_eq!(disk_run(&src, &dir).unwrap(), "id\n1\n2\n3\n4\n5\n");
    std::fs::remove_dir_all(&dir).ok();
}
