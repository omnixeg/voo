use std::path::PathBuf;
use voo_front::{analyze, exec};

fn dir() -> PathBuf {
    static D: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    D.get_or_init(|| {
        let d = std::env::temp_dir().join(format!("voo-exec-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("orders.csv"), "id,region,amount,qty\n1,EU,10.5,2\n2,US,20.0,1\n3,EU,5.5,4\n4,US,1.0,3\n5,EU,100.0,5\n").unwrap();
        std::fs::write(d.join("xy.csv"), "x,y\n1,2\n2,4\n3,6\n4,8\n").unwrap();
        d
    })
    .clone()
}

const T: &str = "table orders(id: u64, region: str, amount: f64, qty: u32) from \"orders.csv\";\n";

fn run(src: &str) -> Result<String, String> {
    let o = analyze(src);
    assert!(o.diags.is_empty(), "{:?}", o.diags.iter().map(|d| d.message.clone()).collect::<Vec<_>>());
    let d = dir();
    o.plans.iter().map(|p| exec::run(p, &d).map(|t| exec::to_csv(&t))).collect::<Result<Vec<_>, _>>().map(|v| v.join("\n"))
}

#[test]
fn group_aggregate_sorted_by_key() {
    let out = run(&format!("{T}orders |> group(region) |> agg(n: count(), total: sum(amount), hi: max(qty), avg: mean(qty));\n")).unwrap();
    let l: Vec<&str> = out.lines().collect();
    assert_eq!(l[0], "region,n,total,hi,avg");
    assert!(l[1].starts_with("EU,3,116,5,3.66666666666666"), "{}", l[1]);
    assert_eq!(l[2], "US,2,21,3,2");
}

#[test]
fn filter_sort_limit_select() {
    let out = run(&format!("{T}orders |> filter(amount > 5.0 and region == \"EU\") |> sort(amount, desc: true) |> limit(2) |> select(id, amount);\n")).unwrap();
    assert_eq!(out, "id,amount\n5,100\n1,10.5\n");
}

#[test]
fn radix_sort_handles_negatives_floats_ties_and_desc() {
    let d = dir();
    std::fs::write(d.join("neg.csv"), "i,f,k\n3,-1.5,1\n-7,2.5,2\n0,-0.0,3\n-7,0.0,4\n9,-100.25,5\n3,2.5,6\n").unwrap();
    let h = "table n(i: i64, f: f64, k: u32) from \"neg.csv\";\n";
    assert_eq!(run(&format!("{h}n |> sort(i) |> select(i, k);\n")).unwrap(), "i,k\n-7,2\n-7,4\n0,3\n3,1\n3,6\n9,5\n");
    assert_eq!(run(&format!("{h}n |> sort(i, desc: true) |> select(i, k);\n")).unwrap(), "i,k\n9,5\n3,1\n3,6\n0,3\n-7,2\n-7,4\n");
    assert_eq!(run(&format!("{h}n |> sort(f) |> select(f);\n")).unwrap(), "f,\n-100.25\n-1.5\n-0\n0\n2.5\n2.5\n".replace("f,", "f"));
}

#[test]
fn global_aggregate_and_min() {
    let out = run(&format!("{T}orders |> agg(n: count(), lo: min(amount), s: sum(id));\n")).unwrap();
    assert_eq!(out, "n,lo,s\n5,1,15\n");
}

#[test]
fn corr_of_perfect_line_is_one() {
    let out = run("table p(x: f64, y: f64) from \"xy.csv\";\np |> agg(r: corr(x, y));\n").unwrap();
    let v: f64 = out.lines().nth(1).unwrap().parse().unwrap();
    assert!((v - 1.0).abs() < 1e-12, "{}", v);
}

#[test]
fn errors_are_reported_not_panicked() {
    let e = run("table m(a: i64) from \"nope.csv\";\nm |> limit(1);\n").unwrap_err();
    assert!(e.contains("cannot read"), "{}", e);
    let e = run(&format!("{T}orders |> filter(qty / 0 > 1);\n")).unwrap_err();
    assert!(e.contains("division by zero"), "{}", e);
    let e = run("table b(a: u32) from \"orders.csv\";\nb |> limit(1);\n").unwrap_err();
    assert!(e.contains("missing"), "{}", e);
}

#[test]
fn unused_columns_are_not_parsed() {
    let d = dir();
    std::fs::write(d.join("bad.csv"), "a,junk\n1,notanumber\n2,alsobad\n").unwrap();
    let h = "table b(a: u64, junk: f64) from \"bad.csv\";\n";
    assert_eq!(run(&format!("{h}b |> select(a);\n")).unwrap(), "a\n1\n2\n");
    assert_eq!(run(&format!("{h}b |> agg(s: sum(a));\n")).unwrap(), "s\n3\n");
    assert!(run(&format!("{h}b |> limit(1);\n")).unwrap_err().contains("junk"));
}

#[test]
fn quoted_csv_fields_round_trip() {
    let d = dir();
    std::fs::write(d.join("q.csv"), "id,name\n1,\"a,b\"\n2,\"say \"\"hi\"\"\"\n3,plain\n4,\n").unwrap();
    let h = "table q(id: u64, name: str) from \"q.csv\";\n";
    assert_eq!(run(&format!("{h}q |> sort(id);\n")).unwrap(), "id,name\n1,\"a,b\"\n2,\"say \"\"hi\"\"\"\n3,plain\n4,\n");
    std::fs::write(d.join("bad1.csv"), "id,name\n1,ab\"c\n").unwrap();
    std::fs::write(d.join("bad2.csv"), "id,name\n1,\"abc\n").unwrap();
    std::fs::write(d.join("bad3.csv"), "id,name\n1,\"ab\"c\n").unwrap();
    for (f, msg) in [("bad1", "quote inside an unquoted field"), ("bad2", "unterminated quoted field"), ("bad3", "text after a closing quote")] {
        let e = run(&format!("table q(id: u64, name: str) from \"{f}.csv\";\nq |> limit(1);\n")).unwrap_err();
        assert!(e.contains(msg) && e.contains("row 2"), "{f}: {e}");
    }
}
